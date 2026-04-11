use super::alterable_memory_cycles;
use crate::{
    ControlCodeRegister, M68k, M68kBus, M68kError,
    instruction::{AddressMode, BriefExtensionWord, EffectiveAddress, Size},
};

struct TasMemoryTarget {
    address: u32,
    extension_words: u32,
    post_increment: Option<(usize, u32)>,
    mode: AddressMode,
}

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    const PEA_OPCODE_BASE: u16 = 0x4840;
    const TAS_OPCODE_BASE: u16 = 0x4AC0;
    const JSR_OPCODE_BASE: u16 = 0x4E80;
    const JMP_OPCODE_BASE: u16 = 0x4EC0;
    const CONTROL_WORD_BYTES: u32 = 2;
    const SSW_JSR_BASE_DIRECT: u8 = 0x90;
    const SSW_JSR_BASE_EXTENDED: u8 = 0xB0;
    const SSW_JMP_BASE_DIRECT: u8 = 0xD0;
    const SSW_JMP_BASE_EXTENDED: u8 = 0xF0;
    const CONTROL_FUNCTION_CODE_SUPERVISOR_PROGRAM: u8 = 0x06;
    const CONTROL_FUNCTION_CODE_USER_PROGRAM: u8 = 0x02;

    pub(crate) fn execute_pea(
        &mut self,
        effective_address: EffectiveAddress,
    ) -> Result<u8, M68kError> {
        let opcode_bits = Self::PEA_OPCODE_BASE | effective_address.into_bits() as u16;
        let (address, extension_words, mode) =
            self.resolve_control_address(effective_address, opcode_bits)?;

        let stack_pointer = self.read_address_register(7).wrapping_sub(4);
        self.write_address_register(7, stack_pointer);
        self.bus
            .write_32(Self::mask_address(stack_pointer), address)?;

        self.advance_pc_by_words(extension_words);
        Ok(pea_cycles(mode))
    }

    pub(crate) fn execute_tas(
        &mut self,
        effective_address: EffectiveAddress,
    ) -> Result<u8, M68kError> {
        let opcode_bits = Self::TAS_OPCODE_BASE | effective_address.into_bits() as u16;
        let Some(mode) = effective_address.address_mode() else {
            return Err(M68kError::UnsupportedOpCode(opcode_bits));
        };

        match mode {
            AddressMode::DataRegister(reg) => {
                let index = reg as usize;
                let value = self.registers.data[index] as u8;
                self.update_tas_ccr(value);
                self.registers.data[index] =
                    (self.registers.data[index] & !0xFFu32) | ((value | 0x80) as u32);
                self.registers.pc = self.registers.pc.wrapping_add(2);
                Ok(4)
            }
            AddressMode::Address(_)
            | AddressMode::AddressWithPostIncrement(_)
            | AddressMode::AddressWithPreDecrement(_)
            | AddressMode::AddressWithDisplacement(_)
            | AddressMode::AddressWithIndex(_)
            | AddressMode::AbsoluteShort
            | AddressMode::AbsoluteLong => {
                let target = self.resolve_tas_memory_target(mode, opcode_bits)?;
                let value = self.read_sized_value(target.address, &Size::Byte)? as u8;
                self.update_tas_ccr(value);
                self.write_sized_value(target.address, (value | 0x80) as u32, &Size::Byte)?;

                if let Some((register, step)) = target.post_increment {
                    self.write_address_register(
                        register,
                        self.read_address_register(register).wrapping_add(step),
                    );
                }

                self.advance_pc_by_words(target.extension_words);
                Ok(tas_cycles(target.mode))
            }
            AddressMode::AddressRegister(_)
            | AddressMode::PCWithDisplacement
            | AddressMode::PCWithIndex
            | AddressMode::Immediate => Err(M68kError::UnsupportedOpCode(opcode_bits)),
        }
    }

    pub(crate) fn execute_jsr(
        &mut self,
        effective_address: EffectiveAddress,
    ) -> Result<u8, M68kError> {
        let opcode_bits = Self::JSR_OPCODE_BASE | effective_address.into_bits() as u16;
        let (target, extension_words, mode) =
            self.resolve_control_address(effective_address, opcode_bits)?;

        if (target & 1) != 0 {
            let ssw_base =
                control_ssw_base(mode, Self::SSW_JSR_BASE_DIRECT, Self::SSW_JSR_BASE_EXTENDED);
            let stacked_pc = self.extension_base_pc(extension_words);
            self.raise_address_error_with_custom_ssw(
                target,
                opcode_bits,
                ssw_base | self.program_space_function_code(),
                stacked_pc,
            )?;
            return Ok(Self::ADDRESS_ERROR_CYCLES);
        }

        let return_pc = self.extension_base_pc(extension_words);
        let stack_pointer = self.read_address_register(7).wrapping_sub(4);
        self.write_address_register(7, stack_pointer);
        self.bus
            .write_32(Self::mask_address(stack_pointer), return_pc)?;

        self.registers.pc = target;
        Ok(jsr_cycles(mode))
    }

    pub(crate) fn execute_jmp(
        &mut self,
        effective_address: EffectiveAddress,
    ) -> Result<u8, M68kError> {
        let opcode_bits = Self::JMP_OPCODE_BASE | effective_address.into_bits() as u16;
        let (target, extension_words, mode) =
            self.resolve_control_address(effective_address, opcode_bits)?;

        if (target & 1) != 0 {
            let ssw_base =
                control_ssw_base(mode, Self::SSW_JMP_BASE_DIRECT, Self::SSW_JMP_BASE_EXTENDED);
            return self.raise_control_address_error(
                target,
                opcode_bits,
                ssw_base,
                extension_words,
            );
        }

        self.registers.pc = target;
        Ok(jmp_cycles(mode))
    }

    fn resolve_control_address(
        &mut self,
        effective_address: EffectiveAddress,
        opcode_bits: u16,
    ) -> Result<(u32, u32, AddressMode), M68kError> {
        let Some(mode) = effective_address.address_mode() else {
            return Err(M68kError::UnsupportedOpCode(opcode_bits));
        };

        let base_pc = self.registers.pc.wrapping_add(Self::CONTROL_WORD_BYTES);

        match mode {
            AddressMode::Address(_)
            | AddressMode::AddressWithDisplacement(_)
            | AddressMode::AddressWithIndex(_)
            | AddressMode::AbsoluteShort
            | AddressMode::AbsoluteLong
            | AddressMode::PCWithDisplacement
            | AddressMode::PCWithIndex => {
                let (address, extension_words) =
                    self.resolve_branch_address_mode(&mode, base_pc, opcode_bits, true)?;
                Ok((address, extension_words, mode))
            }
            AddressMode::DataRegister(_)
            | AddressMode::AddressRegister(_)
            | AddressMode::AddressWithPostIncrement(_)
            | AddressMode::AddressWithPreDecrement(_)
            | AddressMode::Immediate => Err(M68kError::UnsupportedOpCode(opcode_bits)),
        }
    }

    fn resolve_tas_memory_target(
        &mut self,
        mode: AddressMode,
        opcode_bits: u16,
    ) -> Result<TasMemoryTarget, M68kError> {
        let base_pc = self.registers.pc.wrapping_add(Self::CONTROL_WORD_BYTES);

        match mode {
            AddressMode::Address(reg) => Ok(TasMemoryTarget {
                address: self.read_address_register(reg as usize),
                extension_words: 0,
                post_increment: None,
                mode,
            }),
            AddressMode::AddressWithPostIncrement(reg) => {
                let index = reg as usize;
                let address = self.read_address_register(index);
                let step = Size::Byte.address_offset(reg);
                Ok(TasMemoryTarget {
                    address,
                    extension_words: 0,
                    post_increment: Some((index, step)),
                    mode,
                })
            }
            AddressMode::AddressWithPreDecrement(reg) => {
                let index = reg as usize;
                let step = Size::Byte.address_offset(reg);
                let address = self.read_address_register(index).wrapping_sub(step);
                self.write_address_register(index, address);
                Ok(TasMemoryTarget {
                    address,
                    extension_words: 0,
                    post_increment: None,
                    mode,
                })
            }
            AddressMode::AddressWithDisplacement(_)
            | AddressMode::AddressWithIndex(_)
            | AddressMode::AbsoluteShort
            | AddressMode::AbsoluteLong => {
                let (address, extension_words) =
                    self.resolve_branch_address_mode(&mode, base_pc, opcode_bits, false)?;
                Ok(TasMemoryTarget {
                    address,
                    extension_words,
                    post_increment: None,
                    mode,
                })
            }
            _ => Err(M68kError::UnsupportedOpCode(opcode_bits)),
        }
    }

    pub(super) fn resolve_branch_address_mode(
        &mut self,
        mode: &AddressMode,
        base_pc: u32,
        opcode_bits: u16,
        allow_pc_relative: bool,
    ) -> Result<(u32, u32), M68kError> {
        match mode {
            AddressMode::Address(reg) => Ok((self.read_address_register(*reg as usize), 0)),
            AddressMode::AddressWithDisplacement(reg) => {
                let displacement = self.bus.read_16(base_pc)? as i16 as u32;
                Ok((
                    self.read_address_register(*reg as usize)
                        .wrapping_add(displacement),
                    1,
                ))
            }
            AddressMode::AddressWithIndex(reg) => {
                let extension = BriefExtensionWord::from_bits(self.bus.read_16(base_pc)?);
                let base = self.read_address_register(*reg as usize);
                let address =
                    extension.indexed_address_with(base, &self.registers.data, |register| {
                        self.read_address_register(register)
                    });
                Ok((address, 1))
            }
            AddressMode::AbsoluteShort => Ok((self.bus.read_16(base_pc)? as i16 as u32, 1)),
            AddressMode::AbsoluteLong => Ok((self.bus.read_32(base_pc)?, 2)),
            AddressMode::PCWithDisplacement if allow_pc_relative => {
                let displacement = self.bus.read_16(base_pc)? as i16 as u32;
                Ok((base_pc.wrapping_add(displacement), 1))
            }
            AddressMode::PCWithIndex if allow_pc_relative => {
                let extension = BriefExtensionWord::from_bits(self.bus.read_16(base_pc)?);
                let address =
                    extension.indexed_address_with(base_pc, &self.registers.data, |register| {
                        self.read_address_register(register)
                    });
                Ok((address, 1))
            }
            _ => Err(M68kError::UnsupportedOpCode(opcode_bits)),
        }
    }

    fn raise_control_address_error(
        &mut self,
        fault_address: u32,
        instruction: u16,
        ssw_base: u8,
        _extension_words: u32,
    ) -> Result<u8, M68kError> {
        let stacked_pc = self.registers.pc.wrapping_add(2);

        self.raise_address_error_with_custom_ssw(
            fault_address,
            instruction,
            ssw_base | self.program_space_function_code(),
            stacked_pc,
        )?;

        Ok(Self::ADDRESS_ERROR_CYCLES)
    }

    fn update_tas_ccr(&mut self, value: u8) {
        let ccr =
            ControlCodeRegister::for_logic(self.registers.status.ccr(), value as u32, &Size::Byte);
        self.registers.status = self.registers.status.with_ccr(ccr);
    }

    fn program_space_function_code(&self) -> u8 {
        if self.registers.status.sys().supervisor_state() {
            Self::CONTROL_FUNCTION_CODE_SUPERVISOR_PROGRAM
        } else {
            Self::CONTROL_FUNCTION_CODE_USER_PROGRAM
        }
    }
}

fn control_mode_has_extension(address_mode: AddressMode) -> bool {
    matches!(
        address_mode,
        AddressMode::AddressWithDisplacement(_)
            | AddressMode::AddressWithIndex(_)
            | AddressMode::AbsoluteShort
            | AddressMode::AbsoluteLong
            | AddressMode::PCWithDisplacement
            | AddressMode::PCWithIndex
    )
}

fn control_ssw_base(address_mode: AddressMode, direct_base: u8, extended_base: u8) -> u8 {
    if control_mode_has_extension(address_mode) {
        extended_base
    } else {
        direct_base
    }
}

fn pea_cycles(address_mode: AddressMode) -> u8 {
    control_mode_cycles(address_mode, 12, 16, 20, 20)
}

fn tas_cycles(address_mode: AddressMode) -> u8 {
    alterable_memory_cycles(address_mode, 14, 14, 18, 20)
}

fn jmp_cycles(address_mode: AddressMode) -> u8 {
    control_mode_cycles(address_mode, 8, 10, 14, 12)
}

fn jsr_cycles(address_mode: AddressMode) -> u8 {
    control_mode_cycles(address_mode, 16, 18, 22, 20)
}

fn control_mode_cycles(
    address_mode: AddressMode,
    direct: u8,
    displacement_short_pc_disp: u8,
    index_pc_index: u8,
    absolute_long: u8,
) -> u8 {
    match address_mode {
        AddressMode::Address(_) => direct,
        AddressMode::AddressWithDisplacement(_)
        | AddressMode::AbsoluteShort
        | AddressMode::PCWithDisplacement => displacement_short_pc_disp,
        AddressMode::AddressWithIndex(_) | AddressMode::PCWithIndex => index_pc_index,
        AddressMode::AbsoluteLong => absolute_long,
        _ => direct,
    }
}
