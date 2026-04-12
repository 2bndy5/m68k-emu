use crate::{
    ControlCodeRegister, M68k, M68kBus, M68kDebugger, M68kError,
    instruction::{AddressMode, EffectiveAddress, MoveOpcode, Size},
};

use super::common::{
    MoveAddressErrorProfile, MoveExecFlow, MoveWriteContext, source_mode_reads_memory,
};

fn long_move_ae_hnz(previous: ControlCodeRegister, source: u32) -> ControlCodeRegister {
    let high_word = (source >> 16) as u16 as i16;

    if high_word < 0 {
        previous.with_negate(true).with_zero(false)
    } else if high_word != 0 {
        previous.with_negate(false).with_zero(false)
    } else {
        previous.with_negate(false)
    }
}

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: M68kDebugger,
{
    pub(crate) fn execute_move(&mut self, opcode: MoveOpcode) -> Result<u8, M68kError> {
        let opcode_bits = opcode.into_bits();
        let size = opcode.size();
        let src_ea = opcode.ea();
        let source_mode = src_ea.address_mode()?;
        let dst_ea = EffectiveAddress::new()
            .with_mode(opcode.dst_mode())
            .with_reg(opcode.dst_reg());
        let destination_mode = dst_ea.address_mode()?;

        let (source, src_extension_words) = match self.read_move_source(
            src_ea,
            &size,
            opcode_bits,
            0,
            MoveAddressErrorProfile::Move,
        )? {
            MoveExecFlow::Completed(v) => v,
            MoveExecFlow::AddressError(cycles) => return Ok(cycles),
        };
        let (target, dst_extension_words) =
            self.resolve_move_destination(dst_ea, &size, opcode_bits, src_extension_words)?;

        let pre_write_ccr = if matches!(size, Size::Long) {
            let source_reads_memory = source_mode_reads_memory(Some(source_mode));
            let destination_uses_low_word = matches!(
                destination_mode,
                AddressMode::Address(_) | AddressMode::AddressWithPostIncrement(_)
            );
            let destination_is_predecrement =
                matches!(destination_mode, AddressMode::AddressWithPreDecrement(_));
            let destination_is_absolute_long =
                matches!(destination_mode, AddressMode::AbsoluteLong);
            let destination_uses_hnz = matches!(
                destination_mode,
                AddressMode::AddressWithDisplacement(_) | AddressMode::AddressWithIndex(_)
            );

            let current_ccr = self.registers.status.ccr();
            if (destination_uses_low_word || destination_is_absolute_long) && source_reads_memory {
                Some(ControlCodeRegister::for_logic(
                    current_ccr,
                    source & 0xFFFF,
                    &Size::Word,
                ))
            } else if destination_uses_low_word {
                None
            } else if destination_is_predecrement || source_reads_memory {
                Some(ControlCodeRegister::for_logic(current_ccr, source, &size))
            } else if destination_uses_hnz {
                Some(long_move_ae_hnz(current_ccr, source))
            } else {
                Some(ControlCodeRegister::for_logic(current_ccr, source, &size))
            }
        } else {
            Some(ControlCodeRegister::for_logic(
                self.registers.status.ccr(),
                source,
                &size,
            ))
        };
        if let Some(ccr) = pre_write_ccr {
            self.registers.status = self.registers.status.with_ccr(ccr);
        }

        if let MoveExecFlow::AddressError(cycles) = self.write_move_destination(
            target,
            source,
            MoveWriteContext {
                size: &size,
                opcode_bits,
                source_mode: Some(source_mode),
                consumed_words: src_extension_words,
            },
        )? {
            return Ok(cycles);
        }
        if matches!(size, crate::instruction::Size::Long) {
            self.registers.status = self
                .registers
                .status
                .with_ccr(ControlCodeRegister::for_logic(
                    self.registers.status.ccr(),
                    source,
                    &size,
                ));
        }
        self.advance_pc_by_words(src_extension_words + dst_extension_words);

        let s_idx = ea_table_index(source_mode);
        let d_idx = ea_table_index(destination_mode);

        let cycles = match size {
            Size::Byte | Size::Word => {
                let row = MOVE_BW_ROWS[MOVE_BW_SRC_TO_ROW[s_idx as usize] as usize];
                row[d_idx as usize]
            }
            Size::Long => {
                let row = MOVE_L_ROWS[MOVE_L_SRC_TO_ROW[s_idx as usize] as usize];
                row[d_idx as usize]
            }
        };
        // Account for extension words consumed: each extension word adds 4 cycles (approx).
        let ext_cycles = ((src_extension_words + dst_extension_words) as u8).saturating_mul(4);

        Ok(cycles.saturating_add(ext_cycles))
    }
}

// Map our AddressMode to a table index used by the timing tables.
fn ea_table_index(mode: AddressMode) -> u8 {
    use AddressMode::*;
    match mode {
        DataRegister(_) => 0,             // Dn
        AddressRegister(_) => 1,          // An
        Address(_) => 2,                  // (An)
        AddressWithPostIncrement(_) => 3, // (An)+
        AddressWithPreDecrement(_) => 4,  // -(An)
        AddressWithDisplacement(_) => 5,  // (d16, An)
        AddressWithIndex(_) => 6,         // (d8, An, Xn)
        AbsoluteShort => 7,               // (xxx).W
        AbsoluteLong => 8,                // (xxx).L
        PCWithDisplacement => 9,          // (d16, PC)
        PCWithIndex => 10,                // (d8, PC, Xn)
        Immediate => 11,                  // #<data>
    }
}

// Timing tables taken from the M68000 Programmer's Reference Manual (Tables 9-2 and 9-4).
// Rows = source EA, Columns = destination EA, indices per `ea_table_index()` above.
// MOVE.B/W table (byte/word) — values in clock cycles.
const MOVE_BW_ROWS: [[u8; 12]; 9] = [
    /* u0: Dn */ [4, 4, 8, 8, 8, 12, 14, 12, 16, 12, 16, 4],
    /* u1: An */ [4, 4, 12, 12, 12, 16, 18, 12, 16, 12, 16, 4],
    /* u2: (An) */ [8, 8, 12, 12, 12, 16, 18, 12, 16, 16, 20, 12],
    /* u3: (An)+ */ [8, 8, 12, 12, 12, 16, 18, 12, 16, 16, 20, 14],
    /* u4: -(An) */ [10, 10, 14, 14, 14, 18, 20, 14, 20, 16, 24, 16],
    /* u5: (d16,An) */ [12, 12, 16, 16, 16, 20, 20, 16, 20, 20, 24, 12],
    /* u6: (d8,An,Xn) */ [14, 14, 18, 18, 18, 22, 22, 18, 22, 22, 26, 14],
    /* u7: (xxx).L */ [16, 16, 20, 20, 20, 24, 24, 20, 24, 24, 28, 16],
    /* u8: #<data> */ [8, 8, 12, 12, 12, 16, 16, 12, 16, 12, 16, 8],
];

// Map source EA index (0..11) to MOVE_BW_ROWS index (to deduplicate identical rows)
const MOVE_BW_SRC_TO_ROW: [usize; 12] = [0, 1, 2, 3, 4, 5, 6, 5, 7, 5, 7, 8];

// MOVE.L table (long) — values in clock cycles.
const MOVE_L_ROWS: [[u8; 12]; 8] = [
    /* v0: Dn/An */ [4, 4, 12, 12, 14, 16, 18, 16, 20, 16, 20, 12],
    /* v1: (An) */ [12, 12, 20, 20, 22, 24, 26, 24, 28, 24, 28, 20],
    /* v2: (An)+ */ [16, 28, 28, 24, 26, 26, 30, 24, 32, 28, 32, 24],
    /* v3: -(An) */ [14, 14, 22, 22, 24, 26, 28, 26, 30, 28, 32, 22],
    /* v4: (d16,An) */ [16, 16, 24, 24, 26, 28, 30, 28, 32, 28, 32, 24],
    /* v5: (d8,An,Xn) */ [18, 18, 26, 26, 28, 30, 32, 30, 34, 30, 34, 26],
    /* v6: (xxx).L / (d8,PC,Xn) */ [20, 20, 28, 28, 30, 32, 34, 32, 36, 32, 36, 28],
    /* v7: #<data> */ [12, 12, 20, 20, 22, 24, 24, 20, 24, 20, 24, 20],
];

// Map source EA index (0..11) to MOVE_L_ROWS index (to deduplicate identical rows)
const MOVE_L_SRC_TO_ROW: [u8; 12] = [0, 0, 1, 2, 3, 4, 5, 4, 6, 4, 6, 7];

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use crate::{
        M68k,
        instruction::{MoveOpcode, tests::TestBus},
    };

    #[test]
    fn move_w_post_inc_to_pre_dec_address_error_matches_fixture_371f() {
        let mut bus = TestBus::default();
        bus.write_u16_be(0x00BB2F2, 0x371F);
        bus.write_u16_be(0x00BB2F4, 0x5767);
        bus.write_u16_be(0x009966B6, 0x5BEE);
        bus.write_u32_be(12, 0x2A28A6AE);

        let mut cpu = M68k::new(bus);
        cpu.registers.pc = 0x00BB2F2;
        cpu.registers.ssp = 0x009966B6;
        cpu.registers.addr[3] = 0x66A3D55F;
        cpu.registers.status = cpu
            .registers
            .status
            .with_sys(cpu.registers.status.sys().with_supervisor_state(true));

        let cycles = cpu.execute_move(MoveOpcode::from_bits(0x371F)).unwrap();
        assert_eq!(cycles, M68k::<TestBus>::ADDRESS_ERROR_CYCLES);
        let frame_base = 0x009966B6u32.wrapping_sub(12);
        assert_eq!(cpu.bus.read_u8(frame_base), 0x57);
        assert_eq!(cpu.bus.read_u8(frame_base.wrapping_add(1)), 0x65);
    }

    #[test]
    fn move_l_post_inc_to_abs_short_address_error_matches_fixture_21d8() {
        let mut bus = TestBus::default();
        bus.write_u16_be(0x00C5D88, 0x21D8);
        bus.write_u16_be(0x00C5D8A, 0xB9B5);
        bus.write_u32_be(0x80F1FC, 0x99EE7FFA);
        bus.write_u32_be(12, 0x6BAC19FE);

        let mut cpu = M68k::new(bus);
        cpu.registers.pc = 0x00C5D88;
        cpu.registers.ssp = 0x00EA3640;
        cpu.registers.addr[0] = 0x0080F1FC;
        cpu.registers.status = cpu
            .registers
            .status
            .with_sys(cpu.registers.status.sys().with_supervisor_state(false));

        let cycles = cpu.execute_move(MoveOpcode::from_bits(0x21D8)).unwrap();
        assert_eq!(cycles, M68k::<TestBus>::ADDRESS_ERROR_CYCLES);
        let frame_base = 0x00EA3640u32.wrapping_sub(14);
        assert_eq!(cpu.bus.read_u8(frame_base), 0x21);
        assert_eq!(cpu.bus.read_u8(frame_base.wrapping_add(1)), 0xC1);
    }

    #[test]
    fn move_w_data_to_an_address_error_matches_fixture_3a83() {
        let mut bus = TestBus::default();
        bus.write_u16_be(0x001C173A, 0x3A83);
        bus.write_u32_be(12, 0x23882016);

        let mut cpu = M68k::new(bus);
        cpu.registers.pc = 0x001C173A;
        cpu.registers.ssp = 0x00B8707E;
        cpu.registers.data[3] = 0xB5EE17FB;
        cpu.registers.addr[5] = 0xB8707161;
        cpu.registers.status = cpu
            .registers
            .status
            .with_sys(cpu.registers.status.sys().with_supervisor_state(true));

        let cycles = cpu.execute_move(MoveOpcode::from_bits(0x3A83)).unwrap();
        assert_eq!(cycles, M68k::<TestBus>::ADDRESS_ERROR_CYCLES);
        let frame_base = 0x00B8707Eu32.wrapping_sub(14);
        assert_eq!(cpu.bus.read_u8(frame_base), 0x3A);
        assert_eq!(cpu.bus.read_u8(frame_base.wrapping_add(1)), 0x85);
    }

    #[test]
    fn move_l_an_to_post_inc_source_address_error_matches_fixture_24d6() {
        let mut bus = TestBus::default();
        bus.write_u16_be(0x00A8AF38, 0x24D6);
        bus.write_u32_be(12, 0xA1D89468);

        let mut cpu = M68k::new(bus);
        cpu.registers.pc = 0x00A8AF38;
        cpu.registers.ssp = 0x0082AC20;
        cpu.registers.addr[2] = 0x880FEF82;
        cpu.registers.addr[6] = 0xD7FDABFB;
        cpu.registers.status = cpu
            .registers
            .status
            .with_sys(cpu.registers.status.sys().with_supervisor_state(false));

        let cycles = cpu.execute_move(MoveOpcode::from_bits(0x24D6)).unwrap();
        assert_eq!(cycles, M68k::<TestBus>::ADDRESS_ERROR_CYCLES);
        let frame_base = 0x0082AC20u32.wrapping_sub(14);
        assert_eq!(cpu.bus.read_u8(frame_base), 0x24);
        assert_eq!(cpu.bus.read_u8(frame_base.wrapping_add(1)), 0xD1);
    }

    #[test]
    fn move_w_disp_to_an_address_error_matches_fixture_3aae() {
        let mut bus = TestBus::default();
        bus.write_u16_be(0x00AB2D0A, 0x3AAE);
        bus.write_u16_be(0x00AB2D0C, 0xA072);
        bus.write_u16_be(0x00CAA79C, 0xE76A);
        bus.write_u32_be(12, 0xE14A5DE4);

        let mut cpu = M68k::new(bus);
        cpu.registers.pc = 0x00AB2D0A;
        cpu.registers.ssp = 0x0046AA76;
        cpu.registers.addr[5] = 0x5C50A4AD;
        cpu.registers.addr[6] = 0xD8C817AA;
        cpu.registers.status = cpu
            .registers
            .status
            .with_sys(cpu.registers.status.sys().with_supervisor_state(true));

        let cycles = cpu.execute_move(MoveOpcode::from_bits(0x3AAE)).unwrap();
        assert_eq!(cycles, M68k::<TestBus>::ADDRESS_ERROR_CYCLES);
        let frame_base = 0x0046AA76u32.wrapping_sub(14);
        assert_eq!(cpu.bus.read_u8(frame_base), 0x3A);
        assert_eq!(cpu.bus.read_u8(frame_base.wrapping_add(1)), 0xA5);
    }

    #[test]
    fn move_l_post_inc_to_pre_dec_source_address_error_matches_fixture_2f1c() {
        let mut bus = TestBus::default();
        bus.write_u16_be(0x004AD48C, 0x2F1C);
        bus.write_u32_be(12, 0xEDC2831C);

        let mut cpu = M68k::new(bus);
        cpu.registers.pc = 0x004AD48C;
        cpu.registers.ssp = 0x0085D072;
        cpu.registers.addr[4] = 0xF8560995;
        cpu.registers.status = cpu
            .registers
            .status
            .with_sys(cpu.registers.status.sys().with_supervisor_state(true));

        let cycles = cpu.execute_move(MoveOpcode::from_bits(0x2F1C)).unwrap();
        assert_eq!(cycles, M68k::<TestBus>::ADDRESS_ERROR_CYCLES);
        let frame_base = 0x0085D072u32.wrapping_sub(14);
        assert_eq!(cpu.bus.read_u8(frame_base), 0x2F);
        assert_eq!(cpu.bus.read_u8(frame_base.wrapping_add(1)), 0x15);
    }

    #[test]
    fn move_w_an_to_index_address_error_matches_fixture_3d96() {
        let mut bus = TestBus::default();
        bus.write_u16_be(0x00D49B1C, 0x3D96);
        bus.write_u16_be(0x00D49B1E, 0x49D0);
        bus.write_u16_be(0x0030AE84, 0x4CEF);
        bus.write_u32_be(12, 0xDC464CE2);

        let mut cpu = M68k::new(bus);
        cpu.registers.pc = 0x00D49B1C;
        cpu.registers.ssp = 0x003D6E5A;
        cpu.registers.addr[6] = 0xEE2BE824;
        cpu.registers.data[4] = 1932625819;
        cpu.registers.status = cpu
            .registers
            .status
            .with_sys(cpu.registers.status.sys().with_supervisor_state(true));

        let cycles = cpu.execute_move(MoveOpcode::from_bits(0x3D96)).unwrap();
        assert_eq!(cycles, M68k::<TestBus>::ADDRESS_ERROR_CYCLES);
        let frame_base = 0x003D6E5Au32.wrapping_sub(14);
        assert_eq!(cpu.bus.read_u8(frame_base), 0x3D);
        assert_eq!(cpu.bus.read_u8(frame_base.wrapping_add(1)), 0x85);
    }

    #[test]
    fn move_l_index_to_pre_dec_fault_does_not_commit_a4_matches_fixture_2936() {
        let mut bus = TestBus::default();
        bus.write_u16_be(0x00732D88, 0x2936);
        bus.write_u16_be(0x00732D8A, 0x163D);
        bus.write_u32_be(0x005649E6, 0x0EC43B0C);
        bus.write_u32_be(12, 0xADCCAC16);

        let mut cpu = M68k::new(bus);
        cpu.registers.pc = 0x00732D88;
        cpu.registers.ssp = 0x00EF8ADE;
        cpu.registers.addr[4] = 0x3EAA705B;
        cpu.registers.addr[6] = 0x005649F7;
        cpu.registers.data[1] = 333247282;
        cpu.registers.status = cpu
            .registers
            .status
            .with_sys(cpu.registers.status.sys().with_supervisor_state(true));

        let cycles = cpu.execute_move(MoveOpcode::from_bits(0x2936)).unwrap();
        assert_eq!(cycles, M68k::<TestBus>::ADDRESS_ERROR_CYCLES);
        assert_eq!(cpu.registers.addr[4], 0x3EAA705B);
        let frame_base = 0x00EF8ADEu32.wrapping_sub(14);
        assert_eq!(cpu.bus.read_u8(frame_base), 0x29);
        assert_eq!(cpu.bus.read_u8(frame_base.wrapping_add(1)), 0x25);
    }

    #[test]
    fn move_l_post_inc_to_an_success_sets_negative_flag_matches_fixture_2298() {
        let mut bus = TestBus::default();
        bus.write_u16_be(0x00CE7F0C, 0x2298);
        bus.write_u32_be(0x0017B0AE, 0xC5B98837);

        let mut cpu = M68k::new(bus);
        cpu.registers.pc = 0x00CE7F0C;
        cpu.registers.ssp = 0x00F798A4;
        cpu.registers.addr[0] = 0x0017B0AE;
        cpu.registers.addr[1] = 0x6541ED92;
        cpu.registers.status = cpu
            .registers
            .status
            .with_sys(cpu.registers.status.sys().with_supervisor_state(true))
            .with_ccr(
                cpu.registers
                    .status
                    .ccr()
                    .with_extend(true)
                    .with_overflow(true)
                    .with_carry(true),
            );

        let cycles = cpu.execute_move(MoveOpcode::from_bits(0x2298)).unwrap();
        assert_eq!(cycles, 28);
        assert_eq!(cpu.registers.addr[0], 0x0017B0B2);
        assert_eq!(cpu.registers.status.ccr().into_bits(), 0x18);
    }
}
