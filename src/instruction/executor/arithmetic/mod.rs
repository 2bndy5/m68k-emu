use crate::{
    M68k, M68kBus, M68kDebugger, M68kError,
    instruction::{AddressMode, BriefExtensionWord, Size},
};

mod abcd_sbcd;
mod add_sub_and_or_eor_cmp;
mod add_sub_quick;
mod adda_suba_cmpa;
mod addx_subx;
mod bitwise;
mod cmp_m;
mod div_mul_ea;
mod immediate_ea;
mod immediate_sr_ccr;
mod nbcd;

enum ExecutorFlow<T> {
    Completed(T),
    AddressError(u8),
}

struct ResolvedMemoryEa {
    address: u32,
    extension_words: u32,
    post_increment: Option<(usize, u32)>,
}

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: M68kDebugger,
{
    fn index_value(&self, extension: &BriefExtensionWord) -> u32 {
        extension.index_value_with(&self.registers.data, |register| {
            self.read_address_register(register)
        })
    }

    fn write_data_register_sized(&mut self, register: usize, size: &Size, value: u32) {
        let original = self.registers.data[register];
        self.registers.data[register] = size.merge_value(original, value);
    }

    fn address_error_data_function_code(&self) -> u8 {
        if self.registers.status.sys().supervisor_state() {
            0x05
        } else {
            0x01
        }
    }

    fn address_error_function_code(&self, program_space: bool) -> u8 {
        if self.registers.status.sys().supervisor_state() {
            if program_space { 0x06 } else { 0x05 }
        } else if program_space {
            0x02
        } else {
            0x01
        }
    }

    fn raise_data_address_error_if_unaligned(
        &mut self,
        address: u32,
        size: &Size,
        opcode_bits: u16,
        address_mode: AddressMode,
        stacked_pc: u32,
        write_cycle: bool,
    ) -> Result<Option<u8>, M68kError> {
        if !is_unaligned_word_long(address, size) {
            return Ok(None);
        }

        let mut ssw_low = address_error_size_base(size) | self.address_error_function_code(false);
        if write_cycle {
            ssw_low |= 0x80;
        }
        if !matches!(
            address_mode,
            AddressMode::Address(_) | AddressMode::AddressWithPostIncrement(_)
        ) {
            ssw_low |= 0x20;
        }

        self.raise_address_error_with_custom_ssw(address, opcode_bits, ssw_low, stacked_pc)?;

        Ok(Some(Self::ADDRESS_ERROR_CYCLES))
    }

    fn stacked_pc_for_mode(&self, address_mode: AddressMode, size: &Size) -> u32 {
        match address_mode {
            AddressMode::AddressWithPreDecrement(_) if matches!(size, Size::Word) => {
                self.registers.pc.wrapping_add(4)
            }
            AddressMode::AbsoluteShort => self.registers.pc.wrapping_add(4),
            AddressMode::AbsoluteLong => self.registers.pc.wrapping_add(6),
            _ => self.registers.pc.wrapping_add(2),
        }
    }

    fn resolve_memory_ea(
        &mut self,
        address_mode: AddressMode,
        opcode_bits: u16,
        extension_offset: u32,
        size: &Size,
        allow_pc_relative: bool,
        eager_postincrement: bool,
    ) -> Result<ResolvedMemoryEa, M68kError> {
        match address_mode {
            AddressMode::Address(reg) => Ok(ResolvedMemoryEa {
                address: self.read_address_register(reg as usize),
                extension_words: 0,
                post_increment: None,
            }),
            AddressMode::AddressWithPostIncrement(reg) => {
                let index = reg as usize;
                let address = self.read_address_register(index);
                let step = size.address_offset(reg);

                if eager_postincrement {
                    self.write_address_register(index, address.wrapping_add(step));
                }

                Ok(ResolvedMemoryEa {
                    address,
                    extension_words: 0,
                    post_increment: if eager_postincrement {
                        None
                    } else {
                        Some((index, step))
                    },
                })
            }
            AddressMode::AddressWithPreDecrement(reg) => {
                let index = reg as usize;
                let step = size.address_offset(reg);
                let address = self.read_address_register(index).wrapping_sub(step);
                self.write_address_register(index, address);
                Ok(ResolvedMemoryEa {
                    address,
                    extension_words: 0,
                    post_increment: None,
                })
            }
            AddressMode::AddressWithDisplacement(reg) => {
                let extension = self
                    .bus
                    .read_16(self.registers.pc.wrapping_add(extension_offset))?;
                let displacement = sign_extend_word(extension);
                let address = self
                    .read_address_register(reg as usize)
                    .wrapping_add(displacement);
                Ok(ResolvedMemoryEa {
                    address,
                    extension_words: 1,
                    post_increment: None,
                })
            }
            AddressMode::AddressWithIndex(reg) => {
                let extension = BriefExtensionWord::from_bits(
                    self.bus
                        .read_16(self.registers.pc.wrapping_add(extension_offset))?,
                );
                let displacement = extension.displacement_u32();
                let address = self
                    .read_address_register(reg as usize)
                    .wrapping_add(self.index_value(&extension))
                    .wrapping_add(displacement);
                Ok(ResolvedMemoryEa {
                    address,
                    extension_words: 1,
                    post_increment: None,
                })
            }
            AddressMode::AbsoluteShort => {
                let extension = self
                    .bus
                    .read_16(self.registers.pc.wrapping_add(extension_offset))?;
                Ok(ResolvedMemoryEa {
                    address: sign_extend_word(extension),
                    extension_words: 1,
                    post_increment: None,
                })
            }
            AddressMode::AbsoluteLong => Ok(ResolvedMemoryEa {
                address: self
                    .bus
                    .read_32(self.registers.pc.wrapping_add(extension_offset))?,
                extension_words: 2,
                post_increment: None,
            }),
            AddressMode::PCWithDisplacement if allow_pc_relative => {
                let extension = self
                    .bus
                    .read_16(self.registers.pc.wrapping_add(extension_offset))?;
                let displacement = sign_extend_word(extension);
                Ok(ResolvedMemoryEa {
                    address: self
                        .registers
                        .pc
                        .wrapping_add(extension_offset)
                        .wrapping_add(displacement),
                    extension_words: 1,
                    post_increment: None,
                })
            }
            AddressMode::PCWithIndex if allow_pc_relative => {
                let extension = BriefExtensionWord::from_bits(
                    self.bus
                        .read_16(self.registers.pc.wrapping_add(extension_offset))?,
                );
                let displacement = extension.displacement_u32();
                let base = self.registers.pc.wrapping_add(extension_offset);
                Ok(ResolvedMemoryEa {
                    address: base
                        .wrapping_add(self.index_value(&extension))
                        .wrapping_add(displacement),
                    extension_words: 1,
                    post_increment: None,
                })
            }
            _ => Err(M68kError::UnsupportedOpCode(opcode_bits)),
        }
    }

    fn read_memory_operand_with_address_error<F>(
        &mut self,
        address: u32,
        size: &Size,
        raise_if_unaligned: F,
    ) -> Result<ExecutorFlow<u32>, M68kError>
    where
        F: FnOnce(&mut Self) -> Result<Option<u8>, M68kError>,
    {
        if let Some(cycles) = raise_if_unaligned(self)? {
            return Ok(ExecutorFlow::AddressError(cycles));
        }

        Ok(ExecutorFlow::Completed(
            self.read_sized_value(address, size)?,
        ))
    }
}

fn sign_extend_word(value: u16) -> u32 {
    value as i16 as u32
}

fn cycles_by_size_memory(
    size: &Size,
    memory_access: bool,
    reg_byte_word: u8,
    mem_byte_word: u8,
    reg_long: u8,
    mem_long: u8,
) -> u8 {
    match (size, memory_access) {
        (Size::Long, false) => reg_long,
        (Size::Long, true) => mem_long,
        (Size::Byte | Size::Word, false) => reg_byte_word,
        (Size::Byte | Size::Word, true) => mem_byte_word,
    }
}

fn is_unaligned_word_long(address: u32, size: &Size) -> bool {
    matches!(size, Size::Word | Size::Long) && (address & 1) != 0
}

fn address_error_size_base(size: &Size) -> u8 {
    match size {
        Size::Word => 0x50,
        Size::Long => 0x90,
        Size::Byte => 0x00,
    }
}
