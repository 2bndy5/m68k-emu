use crate::{
    ControlCodeRegister, M68k, M68kBus, M68kError,
    instruction::{AddaSubaCmpaOpcode, AddressMode, Size},
};

use super::{ExecutorFlow, cycles_by_size_memory, is_unaligned_word_long};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_suba(&mut self, opcode: AddaSubaCmpaOpcode) -> Result<u8, M68kError> {
        self.execute_adda_suba(opcode, AddressArithmetic::Sub)
    }

    pub(crate) fn execute_cmpa(&mut self, opcode: AddaSubaCmpaOpcode) -> Result<u8, M68kError> {
        let opcode_bits = opcode.into_bits();
        let size = opcode.size();
        let (source_raw, extension_words, memory_source) = match self.read_address_op_source(
            opcode.ea().address_mode(),
            &size,
            opcode_bits,
            AddressErrorProfile::Cmpa,
        )? {
            ExecutorFlow::Completed(result) => result,
            ExecutorFlow::AddressError(cycles) => return Ok(cycles),
        };
        let source = sign_extend_source(source_raw, &size);
        let destination = self.read_address_register(opcode.addr_reg() as usize);
        let result = destination.wrapping_sub(source);

        self.registers.status = self
            .registers
            .status
            .with_ccr(ControlCodeRegister::for_compare(
                self.registers.status.ccr(),
                destination,
                source,
                result,
                &Size::Long,
            ));
        self.advance_pc_by_words(extension_words);

        Ok(cycles_by_size_memory(&size, memory_source, 8, 10, 8, 12))
    }

    pub(crate) fn execute_adda(&mut self, opcode: AddaSubaCmpaOpcode) -> Result<u8, M68kError> {
        self.execute_adda_suba(opcode, AddressArithmetic::Add)
    }

    fn execute_adda_suba(
        &mut self,
        opcode: AddaSubaCmpaOpcode,
        arithmetic: AddressArithmetic,
    ) -> Result<u8, M68kError> {
        let opcode_bits = opcode.into_bits();
        let size = opcode.size();
        let (source_raw, extension_words, memory_source) = match self.read_address_op_source(
            opcode.ea().address_mode(),
            &size,
            opcode_bits,
            AddressErrorProfile::AddaSuba,
        )? {
            ExecutorFlow::Completed(result) => result,
            ExecutorFlow::AddressError(cycles) => return Ok(cycles),
        };
        let source = sign_extend_source(source_raw, &size);

        let addr_reg_index = opcode.addr_reg() as usize;
        let destination = self.read_address_register(addr_reg_index);

        self.write_address_register(addr_reg_index, arithmetic.apply(destination, source));
        self.advance_pc_by_words(extension_words);

        Ok(cycles_by_size_memory(&size, memory_source, 8, 10, 8, 12))
    }

    fn read_address_op_source(
        &mut self,
        address_mode: Option<AddressMode>,
        size: &Size,
        opcode_bits: u16,
        address_error_profile: AddressErrorProfile,
    ) -> Result<ExecutorFlow<(u32, u32, bool)>, M68kError> {
        let address_mode = address_mode.ok_or(M68kError::UnsupportedOpCode(opcode_bits))?;

        match address_mode {
            AddressMode::DataRegister(reg) => Ok(ExecutorFlow::Completed((
                read_register_sized(self.registers.data[reg as usize], size),
                0,
                false,
            ))),
            AddressMode::AddressRegister(reg) => Ok(ExecutorFlow::Completed((
                read_register_sized(self.read_address_register(reg as usize), size),
                0,
                false,
            ))),
            AddressMode::Address(_)
            | AddressMode::AddressWithPostIncrement(_)
            | AddressMode::AddressWithPreDecrement(_)
            | AddressMode::AddressWithDisplacement(_)
            | AddressMode::AddressWithIndex(_)
            | AddressMode::PCWithDisplacement
            | AddressMode::PCWithIndex
            | AddressMode::AbsoluteShort
            | AddressMode::AbsoluteLong => {
                let resolved =
                    self.resolve_memory_ea(address_mode, opcode_bits, 2, size, true, false)?;

                if let Some(cycles) = self.raise_address_error_if_unaligned_address_op(
                    resolved.address,
                    size,
                    opcode_bits,
                    address_mode,
                    address_error_profile,
                )? {
                    if let Some((register, step)) = resolved.post_increment
                        && matches!(size, Size::Word)
                    {
                        self.write_address_register(
                            register,
                            self.read_address_register(register).wrapping_add(step),
                        );
                    }
                    return Ok(ExecutorFlow::AddressError(cycles));
                }

                let value = self.read_sized_value(resolved.address, size)?;
                if let Some((register, step)) = resolved.post_increment {
                    self.write_address_register(
                        register,
                        self.read_address_register(register).wrapping_add(step),
                    );
                }

                Ok(ExecutorFlow::Completed((
                    value,
                    resolved.extension_words,
                    true,
                )))
            }
            AddressMode::Immediate => {
                let value = match size {
                    Size::Byte => {
                        self.bus.read_16(self.registers.pc.wrapping_add(2))? as u32 & 0xFF
                    }
                    Size::Word => self.bus.read_16(self.registers.pc.wrapping_add(2))? as u32,
                    Size::Long => self.bus.read_32(self.registers.pc.wrapping_add(2))?,
                };
                let extension_words = if matches!(size, Size::Long) { 2 } else { 1 };
                Ok(ExecutorFlow::Completed((value, extension_words, false)))
            }
        }
    }

    fn raise_address_error_if_unaligned_address_op(
        &mut self,
        address: u32,
        size: &Size,
        opcode_bits: u16,
        address_mode: AddressMode,
        profile: AddressErrorProfile,
    ) -> Result<Option<u8>, M68kError> {
        if !is_unaligned_word_long(address, size) {
            return Ok(None);
        }

        match profile {
            AddressErrorProfile::AddaSuba | AddressErrorProfile::Cmpa => {
                let program_space = matches!(
                    address_mode,
                    AddressMode::PCWithDisplacement | AddressMode::PCWithIndex
                );
                let function_code = self.address_error_function_code(program_space);
                let mode_base = if matches!(
                    address_mode,
                    AddressMode::Address(_) | AddressMode::AddressWithPostIncrement(_)
                ) {
                    0xD0
                } else {
                    0xF0
                };
                let stacked_fault_address = address;
                let stacked_pc = self.stacked_pc_for_mode(address_mode, size);
                self.raise_address_error_with_custom_ssw(
                    stacked_fault_address,
                    opcode_bits,
                    mode_base | function_code,
                    stacked_pc,
                )?;
            }
        }

        Ok(Some(Self::ADDRESS_ERROR_CYCLES))
    }
}

#[derive(Copy, Clone)]
enum AddressErrorProfile {
    AddaSuba,
    Cmpa,
}

#[derive(Copy, Clone)]
enum AddressArithmetic {
    Add,
    Sub,
}

impl AddressArithmetic {
    fn apply(self, destination: u32, source: u32) -> u32 {
        match self {
            Self::Add => destination.wrapping_add(source),
            Self::Sub => destination.wrapping_sub(source),
        }
    }
}

fn sign_extend_source(source: u32, size: &Size) -> u32 {
    match size {
        Size::Word => source as i16 as u32,
        Size::Long | Size::Byte => source,
    }
}

fn read_register_sized(value: u32, size: &Size) -> u32 {
    match size {
        Size::Word => value & 0xFFFF,
        Size::Long | Size::Byte => value,
    }
}
