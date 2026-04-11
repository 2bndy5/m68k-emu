use super::alterable_memory_cycles;
use crate::{
    M68k, M68kBus, M68kError,
    instruction::{AddressMode, SccDbccOpcode, Size},
};

enum SccTarget {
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
    pub(crate) fn execute_scc(&mut self, opcode: SccDbccOpcode) -> Result<u8, M68kError> {
        let (target, extension_words, mode) = self.resolve_scc_target(opcode)?;
        let value = if self.condition_is_true(opcode.condition()) {
            0xFFu8
        } else {
            0x00u8
        };

        match target {
            SccTarget::DataRegister(index) => {
                self.registers.data[index] =
                    (self.registers.data[index] & !0xFFu32) | (value as u32);
            }
            SccTarget::Memory {
                address,
                post_increment,
            } => {
                self.write_sized_value(address, value as u32, &Size::Byte)?;
                if let Some((register, step)) = post_increment {
                    let updated = self.read_address_register(register).wrapping_add(step);
                    self.write_address_register(register, updated);
                }
            }
        }

        self.advance_pc_by_words(extension_words);
        Ok(scc_cycles(mode))
    }

    pub(crate) fn execute_dbcc(&mut self, opcode: SccDbccOpcode) -> Result<u8, M68kError> {
        let opcode_bits = opcode.into_bits();
        let Some(AddressMode::AddressRegister(data_reg)) = opcode.ea().address_mode() else {
            return Err(M68kError::UnsupportedOpCode(opcode_bits));
        };

        let displacement = self.bus.read_16(self.registers.pc.wrapping_add(2))? as i16 as i32;
        let old_pc = self.registers.pc;
        let base = old_pc.wrapping_add(2);
        let next_pc = old_pc.wrapping_add(4);

        if self.condition_is_true(opcode.condition()) {
            self.registers.pc = next_pc;
            return Ok(14);
        }

        if (displacement & 1) != 0 {
            let target = base.wrapping_add(displacement as u32);
            self.raise_address_error_with_custom_ssw(
                target,
                opcode_bits,
                self.prefetch_address_error_ssw_low(opcode_bits),
                old_pc.wrapping_add(4),
            )?;
            return Ok(Self::ADDRESS_ERROR_CYCLES);
        }

        let index = data_reg as usize;
        let counter = (self.registers.data[index] & 0xFFFF) as u16;
        let decremented = counter.wrapping_sub(1);

        let target = base.wrapping_add(displacement as u32);
        self.registers.pc = target;
        self.registers.data[index] =
            (self.registers.data[index] & !0xFFFFu32) | (decremented as u32);

        if decremented != 0xFFFF {
            Ok(10)
        } else {
            self.registers.pc = next_pc;
            Ok(20)
        }
    }

    fn resolve_scc_target(
        &mut self,
        opcode: SccDbccOpcode,
    ) -> Result<(SccTarget, u32, AddressMode), M68kError> {
        let opcode_bits = opcode.into_bits();
        let Some(mode) = opcode.ea().address_mode() else {
            return Err(M68kError::UnsupportedOpCode(opcode_bits));
        };

        let base_pc = self.registers.pc.wrapping_add(2);

        match mode {
            AddressMode::DataRegister(reg) => Ok((SccTarget::DataRegister(reg as usize), 0, mode)),
            AddressMode::Address(reg) => Ok((
                SccTarget::Memory {
                    address: self.read_address_register(reg as usize),
                    post_increment: None,
                },
                0,
                mode,
            )),
            AddressMode::AddressWithPostIncrement(reg) => {
                let index = reg as usize;
                let address = self.read_address_register(index);
                Ok((
                    SccTarget::Memory {
                        address,
                        post_increment: Some((index, Size::Byte.address_offset(reg))),
                    },
                    0,
                    mode,
                ))
            }
            AddressMode::AddressWithPreDecrement(reg) => {
                let index = reg as usize;
                let address = self
                    .read_address_register(index)
                    .wrapping_sub(Size::Byte.address_offset(reg));
                self.write_address_register(index, address);
                Ok((
                    SccTarget::Memory {
                        address,
                        post_increment: None,
                    },
                    0,
                    mode,
                ))
            }
            AddressMode::AddressWithDisplacement(_)
            | AddressMode::AddressWithIndex(_)
            | AddressMode::AbsoluteShort
            | AddressMode::AbsoluteLong => {
                let (address, extension_words) =
                    self.resolve_branch_address_mode(&mode, base_pc, opcode_bits, false)?;
                Ok((
                    SccTarget::Memory {
                        address,
                        post_increment: None,
                    },
                    extension_words,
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

fn scc_cycles(address_mode: AddressMode) -> u8 {
    match address_mode {
        AddressMode::DataRegister(_) => 4,
        _ => alterable_memory_cycles(address_mode, 8, 10, 12, 14),
    }
}
