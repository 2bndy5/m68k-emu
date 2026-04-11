use crate::{M68k, M68kBus, M68kError, instruction::LeaChkOpcode};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_lea(&mut self, opcode: LeaChkOpcode) -> Result<u8, M68kError> {
        let reg = opcode.reg() as usize;
        let ea = opcode.ea();
        let opcode_bits = opcode.into_bits();

        let (address, extension_words) = self.try_resolve_lea_address(ea, opcode_bits)?;

        self.write_address_register(reg, address);
        self.advance_pc_by_words(extension_words);
        Ok(4)
    }

    pub(crate) fn execute_chk(&mut self, opcode: LeaChkOpcode) -> Result<u8, M68kError> {
        let reg = opcode.reg() as usize;
        let ea = opcode.ea();
        let size = opcode.size();
        let opcode_bits = opcode.into_bits();

        // Read the bounds value from the effective address
        let (bounds, extension_words) = match self.read_move_source(
            ea,
            &size,
            opcode_bits,
            0,
            super::common::MoveAddressErrorProfile::Chk,
        )? {
            super::common::MoveExecFlow::Completed(v) => v,
            super::common::MoveExecFlow::AddressError(cycles) => return Ok(cycles),
        };

        let value = self.registers.data[reg];
        let bounds_signed = (bounds as u16 as i16) as i32;
        let value_signed = (value as u16 as i16) as i32;

        // CHK clears Z/V/C in fixture behavior, preserves X, and sets N for negative-range trap.
        let out_of_range = value_signed < 0 || value_signed > bounds_signed;
        self.registers.status = self.registers.status.with_ccr(
            self.registers
                .status
                .ccr()
                .with_negate(out_of_range && value_signed < 0)
                .with_zero(false)
                .with_overflow(false)
                .with_carry(false),
        );

        if out_of_range {
            let stacked_pc = self
                .registers
                .pc
                .wrapping_add(2)
                .wrapping_add(extension_words.wrapping_mul(2));
            self.raise_chk_exception(stacked_pc)
        } else {
            self.advance_pc_by_words(extension_words);
            Ok(10)
        }
    }

    fn try_resolve_lea_address(
        &mut self,
        ea: crate::instruction::EffectiveAddress,
        opcode_bits: u16,
    ) -> Result<(u32, u32), M68kError> {
        let mode = ea
            .address_mode()
            .ok_or(M68kError::UnsupportedOpCode(opcode_bits))?;

        self.resolve_address_mode_at(mode, self.extension_base_pc(0), opcode_bits, true)
    }
}
