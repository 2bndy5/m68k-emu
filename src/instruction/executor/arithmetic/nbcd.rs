use crate::{
    ControlCodeRegister, M68k, M68kBus, M68kError,
    instruction::{AddressMode, EffectiveAddress, Size},
};

enum NbcdTarget {
    DataRegister(usize),
    Memory {
        address: u32,
        post_increment: Option<(usize, u32)>,
    },
}

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    const NBCD_OPCODE_BASE: u16 = 0x4800;

    pub(crate) fn execute_nbcd(
        &mut self,
        effective_address: EffectiveAddress,
    ) -> Result<u8, M68kError> {
        let opcode_bits = Self::NBCD_OPCODE_BASE | (effective_address.into_bits() as u16);
        let (target, extension_words, mode) =
            self.resolve_nbcd_target(effective_address, opcode_bits)?;

        let source = match target {
            NbcdTarget::DataRegister(index) => self.registers.data[index] & 0xFF,
            NbcdTarget::Memory { address, .. } => self.read_sized_value(address, &Size::Byte)?,
        };

        let nbcd = nbcd_outcome(source as u8, self.registers.status.ccr().extend());

        match target {
            NbcdTarget::DataRegister(index) => {
                if nbcd.write_back {
                    self.write_data_register_sized(index, &Size::Byte, nbcd.result as u32);
                }
            }
            NbcdTarget::Memory {
                address,
                post_increment,
            } => {
                if nbcd.write_back {
                    self.write_sized_value(address, nbcd.result as u32, &Size::Byte)?;
                }
                if let Some((register, step)) = post_increment {
                    self.write_address_register(
                        register,
                        self.read_address_register(register).wrapping_add(step),
                    );
                }
            }
        }

        self.registers.status = self
            .registers
            .status
            .with_ccr(ControlCodeRegister::for_nbcd(
                self.registers.status.ccr(),
                nbcd.result,
                nbcd.carry,
                nbcd.overflow,
            ));
        self.advance_pc_by_words(extension_words);
        Ok(nbcd_cycles(mode))
    }

    fn resolve_nbcd_target(
        &mut self,
        effective_address: EffectiveAddress,
        opcode_bits: u16,
    ) -> Result<(NbcdTarget, u32, AddressMode), M68kError> {
        let Some(mode) = effective_address.address_mode() else {
            return Err(M68kError::UnsupportedOpCode(opcode_bits));
        };

        match mode {
            AddressMode::DataRegister(reg) => Ok((NbcdTarget::DataRegister(reg as usize), 0, mode)),
            AddressMode::Address(_)
            | AddressMode::AddressWithPostIncrement(_)
            | AddressMode::AddressWithPreDecrement(_)
            | AddressMode::AddressWithDisplacement(_)
            | AddressMode::AddressWithIndex(_)
            | AddressMode::AbsoluteShort
            | AddressMode::AbsoluteLong => {
                let resolved =
                    self.resolve_memory_ea(mode, opcode_bits, 2, &Size::Byte, false, false)?;
                Ok((
                    NbcdTarget::Memory {
                        address: resolved.address,
                        post_increment: resolved.post_increment,
                    },
                    resolved.extension_words,
                    mode,
                ))
            }
            AddressMode::AddressRegister(_)
            | AddressMode::PCWithDisplacement
            | AddressMode::PCWithIndex
            | AddressMode::Immediate => Err(M68kError::UnsupportedOpCode(opcode_bits)),
        }
    }
}

struct NbcdOutcome {
    result: u8,
    write_back: bool,
    carry: bool,
    overflow: bool,
}

fn nbcd_outcome(source: u8, extend_in: bool) -> NbcdOutcome {
    const LOW_NIBBLE_MASK: u8 = 0x0F;
    const HIGH_NIBBLE_MASK: u8 = 0xF0;
    const DECIMAL_CARRY_MASK: u16 = 0x01F0;
    const DECIMAL_CARRY_THRESHOLD: u16 = 0x0090;
    const DECIMAL_ADJUST_LOW: u16 = 6;
    const DECIMAL_ADJUST_HIGH: u16 = 0x0060;
    const SIGN_BIT_8: u8 = 0x80;

    let x = if extend_in { 1u16 } else { 0u16 };
    let mut newv_lo = (0u16)
        .wrapping_sub((source & LOW_NIBBLE_MASK) as u16)
        .wrapping_sub(x);
    let newv_hi = (0u16).wrapping_sub((source & HIGH_NIBBLE_MASK) as u16);
    let tmp_newv = newv_hi.wrapping_add(newv_lo);
    if newv_lo > 9 {
        newv_lo = newv_lo.wrapping_sub(DECIMAL_ADJUST_LOW);
    }
    let mut newv = newv_hi.wrapping_add(newv_lo);
    let carry = (newv & DECIMAL_CARRY_MASK) > DECIMAL_CARRY_THRESHOLD;
    if carry {
        newv = newv.wrapping_sub(DECIMAL_ADJUST_HIGH);
    }
    let result = (newv & 0x00FF) as u8;

    // Matches the legacy core behavior this project uses for undefined NBCD V.
    let overflow = ((tmp_newv & (SIGN_BIT_8 as u16)) != 0) && ((result & SIGN_BIT_8) == 0);

    NbcdOutcome {
        result,
        write_back: true,
        carry,
        overflow,
    }
}

fn nbcd_cycles(address_mode: AddressMode) -> u8 {
    match address_mode {
        AddressMode::DataRegister(_) => 6,
        AddressMode::Address(_) | AddressMode::AddressWithPostIncrement(_) => 12,
        AddressMode::AddressWithPreDecrement(_) => 14,
        AddressMode::AddressWithDisplacement(_) | AddressMode::AbsoluteShort => 16,
        AddressMode::AddressWithIndex(_) | AddressMode::AbsoluteLong => 18,
        _ => 6,
    }
}
