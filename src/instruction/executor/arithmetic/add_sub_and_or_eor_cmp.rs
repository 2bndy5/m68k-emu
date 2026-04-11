use crate::{
    ControlCodeRegister, M68k, M68kBus, M68kError,
    instruction::{AddSubAndOrEorCmpOpcode, AddressMode, OperationOrder, Size},
};

use super::{ExecutorFlow, address_error_size_base, cycles_by_size_memory, is_unaligned_word_long};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_or(&mut self, opcode: AddSubAndOrEorCmpOpcode) -> Result<u8, M68kError> {
        self.execute_logical(opcode, LogicalOp::Or)
    }

    pub(crate) fn execute_sub(&mut self, opcode: AddSubAndOrEorCmpOpcode) -> Result<u8, M68kError> {
        self.execute_add_sub(opcode, ArithmeticOp::Sub)
    }

    pub(crate) fn execute_eor(&mut self, opcode: AddSubAndOrEorCmpOpcode) -> Result<u8, M68kError> {
        self.execute_logical(opcode, LogicalOp::Eor)
    }

    pub(crate) fn execute_cmp(&mut self, opcode: AddSubAndOrEorCmpOpcode) -> Result<u8, M68kError> {
        self.execute_cmp_data(opcode)
    }

    pub(crate) fn execute_and(&mut self, opcode: AddSubAndOrEorCmpOpcode) -> Result<u8, M68kError> {
        self.execute_logical(opcode, LogicalOp::And)
    }

    pub(crate) fn execute_add(&mut self, opcode: AddSubAndOrEorCmpOpcode) -> Result<u8, M68kError> {
        self.execute_add_sub(opcode, ArithmeticOp::Add)
    }

    fn execute_add_sub(
        &mut self,
        opcode: AddSubAndOrEorCmpOpcode,
        arithmetic: ArithmeticOp,
    ) -> Result<u8, M68kError> {
        let size = opcode.size();
        let opcode_bits = opcode.into_bits();
        let data_reg = opcode.data_reg() as usize;

        match opcode.direction() {
            OperationOrder::EaToDn => {
                let (source, extension_words) =
                    match self.read_ea_value(opcode.ea().address_mode(), &size, opcode_bits)? {
                        ExecutorFlow::Completed(result) => result,
                        ExecutorFlow::AddressError(cycles) => return Ok(cycles),
                    };
                let destination_raw = self.registers.data[data_reg];
                let destination = size.mask_value(destination_raw);
                let result = arithmetic.apply(destination, source, &size);

                self.write_data_register_sized(data_reg, &size, result);
                self.registers.status =
                    self.registers
                        .status
                        .with_ccr(ControlCodeRegister::for_add_sub(
                            matches!(arithmetic, ArithmeticOp::Sub),
                            destination,
                            source,
                            result,
                            &size,
                        ));
                self.advance_pc_by_words(extension_words);

                Ok(cycles_by_size_memory(
                    &size,
                    opcode
                        .ea()
                        .address_mode()
                        .is_some_and(|mode| !matches!(mode, AddressMode::DataRegister(_))),
                    4,
                    8,
                    8,
                    14,
                ))
            }
            OperationOrder::DnToEa => {
                let source = size.mask_value(self.registers.data[data_reg]);
                let (destination, target, extension_words) =
                    match self.read_write_target(opcode.ea().address_mode(), &size, opcode_bits)? {
                        ExecutorFlow::Completed(result) => result,
                        ExecutorFlow::AddressError(cycles) => return Ok(cycles),
                    };
                let result = arithmetic.apply(destination, source, &size);
                if let ExecutorFlow::AddressError(cycles) =
                    self.write_target(target, result, &size, opcode_bits)?
                {
                    return Ok(cycles);
                }
                self.registers.status =
                    self.registers
                        .status
                        .with_ccr(ControlCodeRegister::for_add_sub(
                            matches!(arithmetic, ArithmeticOp::Sub),
                            destination,
                            source,
                            result,
                            &size,
                        ));
                self.advance_pc_by_words(extension_words);

                Ok(cycles_by_size_memory(
                    &size,
                    target.is_memory(),
                    4,
                    8,
                    8,
                    12,
                ))
            }
        }
    }

    fn execute_logical(
        &mut self,
        opcode: AddSubAndOrEorCmpOpcode,
        logical: LogicalOp,
    ) -> Result<u8, M68kError> {
        let size = opcode.size();
        let opcode_bits = opcode.into_bits();
        let data_reg = opcode.data_reg() as usize;

        match opcode.direction() {
            OperationOrder::EaToDn if logical == LogicalOp::Eor => {
                Err(M68kError::UnsupportedOpCode(opcode_bits))
            }
            OperationOrder::EaToDn => {
                let (source, extension_words) =
                    match self.read_ea_value(opcode.ea().address_mode(), &size, opcode_bits)? {
                        ExecutorFlow::Completed(result) => result,
                        ExecutorFlow::AddressError(cycles) => return Ok(cycles),
                    };
                let destination_raw = self.registers.data[data_reg];
                let destination = size.mask_value(destination_raw);
                let result = logical.apply(destination, source, &size);

                self.write_data_register_sized(data_reg, &size, result);
                self.registers.status =
                    self.registers
                        .status
                        .with_ccr(ControlCodeRegister::for_logic(
                            self.registers.status.ccr(),
                            result,
                            &size,
                        ));
                self.advance_pc_by_words(extension_words);

                Ok(cycles_by_size_memory(
                    &size,
                    opcode
                        .ea()
                        .address_mode()
                        .is_some_and(|mode| !matches!(mode, AddressMode::DataRegister(_))),
                    4,
                    8,
                    8,
                    14,
                ))
            }
            OperationOrder::DnToEa => {
                let source = size.mask_value(self.registers.data[data_reg]);
                let (destination, target, extension_words) =
                    match self.read_write_target(opcode.ea().address_mode(), &size, opcode_bits)? {
                        ExecutorFlow::Completed(result) => result,
                        ExecutorFlow::AddressError(cycles) => return Ok(cycles),
                    };
                let result = logical.apply(destination, source, &size);
                if let ExecutorFlow::AddressError(cycles) =
                    self.write_target(target, result, &size, opcode_bits)?
                {
                    return Ok(cycles);
                }

                self.registers.status =
                    self.registers
                        .status
                        .with_ccr(ControlCodeRegister::for_logic(
                            self.registers.status.ccr(),
                            result,
                            &size,
                        ));
                self.advance_pc_by_words(extension_words);

                Ok(cycles_by_size_memory(
                    &size,
                    target.is_memory(),
                    4,
                    8,
                    8,
                    12,
                ))
            }
        }
    }

    fn execute_cmp_data(&mut self, opcode: AddSubAndOrEorCmpOpcode) -> Result<u8, M68kError> {
        let size = opcode.size();
        let opcode_bits = opcode.into_bits();
        let data_reg = opcode.data_reg() as usize;

        if matches!(opcode.direction(), OperationOrder::DnToEa) {
            return Err(M68kError::UnsupportedOpCode(opcode_bits));
        }

        let (source, extension_words) =
            match self.read_ea_value(opcode.ea().address_mode(), &size, opcode_bits)? {
                ExecutorFlow::Completed(result) => result,
                ExecutorFlow::AddressError(cycles) => return Ok(cycles),
            };
        let destination = size.mask_value(self.registers.data[data_reg]);
        let result = destination.wrapping_sub(source) & size.mask();

        self.registers.status = self
            .registers
            .status
            .with_ccr(ControlCodeRegister::for_compare(
                self.registers.status.ccr(),
                destination,
                source,
                result,
                &size,
            ));
        self.advance_pc_by_words(extension_words);

        Ok(cycles_by_size_memory(
            &size,
            opcode
                .ea()
                .address_mode()
                .is_some_and(|mode| !matches!(mode, AddressMode::DataRegister(_))),
            4,
            8,
            8,
            14,
        ))
    }

    fn read_ea_value(
        &mut self,
        address_mode: Option<AddressMode>,
        size: &Size,
        opcode_bits: u16,
    ) -> Result<ExecutorFlow<(u32, u32)>, M68kError> {
        let address_mode = address_mode.ok_or(M68kError::UnsupportedOpCode(opcode_bits))?;

        match address_mode {
            AddressMode::DataRegister(reg) => Ok(ExecutorFlow::Completed((
                size.mask_value(self.registers.data[reg as usize]),
                0,
            ))),
            AddressMode::AddressRegister(reg) => {
                if matches!(size, Size::Byte) {
                    return Err(M68kError::UnsupportedOpCode(opcode_bits));
                }

                Ok(ExecutorFlow::Completed((
                    size.mask_value(self.read_address_register(reg as usize)),
                    0,
                )))
            }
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
                let destination_cycle = !matches!(
                    address_mode,
                    AddressMode::Address(_) | AddressMode::AddressWithPostIncrement(_)
                );

                let value = match self.read_memory_operand(
                    resolved.address,
                    size,
                    opcode_bits,
                    destination_cycle,
                    address_mode,
                )? {
                    ExecutorFlow::Completed(value) => value,
                    ExecutorFlow::AddressError(cycles) => {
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
                };

                if let Some((register, step)) = resolved.post_increment {
                    self.write_address_register(
                        register,
                        self.read_address_register(register).wrapping_add(step),
                    );
                }

                Ok(ExecutorFlow::Completed((value, resolved.extension_words)))
            }
            AddressMode::Immediate => {
                let value = match size {
                    Size::Byte => {
                        self.bus.read_16(self.registers.pc.wrapping_add(2))? as u32 & 0xFF
                    }
                    Size::Word => self.bus.read_16(self.registers.pc.wrapping_add(2))? as u32,
                    Size::Long => self.bus.read_32(self.registers.pc.wrapping_add(2))?,
                };
                let extension_words = size.immediate_extension_words();
                Ok(ExecutorFlow::Completed((value, extension_words)))
            }
        }
    }

    fn read_write_target(
        &mut self,
        address_mode: Option<AddressMode>,
        size: &Size,
        opcode_bits: u16,
    ) -> Result<ExecutorFlow<(u32, WriteTarget, u32)>, M68kError> {
        let address_mode = address_mode.ok_or(M68kError::UnsupportedOpCode(opcode_bits))?;

        match address_mode {
            AddressMode::DataRegister(reg) => {
                let index = reg as usize;
                Ok(ExecutorFlow::Completed((
                    size.mask_value(self.registers.data[index]),
                    WriteTarget::DataRegister(index),
                    0,
                )))
            }
            AddressMode::Address(_)
            | AddressMode::AddressWithPostIncrement(_)
            | AddressMode::AddressWithPreDecrement(_)
            | AddressMode::AddressWithDisplacement(_)
            | AddressMode::AddressWithIndex(_)
            | AddressMode::AbsoluteShort
            | AddressMode::AbsoluteLong => {
                let resolved =
                    self.resolve_memory_ea(address_mode, opcode_bits, 2, size, false, false)?;
                let destination_cycle = !matches!(
                    address_mode,
                    AddressMode::Address(_) | AddressMode::AddressWithPostIncrement(_)
                );

                let value = match self.read_memory_operand(
                    resolved.address,
                    size,
                    opcode_bits,
                    destination_cycle,
                    address_mode,
                )? {
                    ExecutorFlow::Completed(value) => value,
                    ExecutorFlow::AddressError(cycles) => {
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
                };

                if let Some((register, step)) = resolved.post_increment {
                    self.write_address_register(
                        register,
                        self.read_address_register(register).wrapping_add(step),
                    );
                }

                Ok(ExecutorFlow::Completed((
                    value,
                    WriteTarget::Memory {
                        address: resolved.address,
                        stacked_pc: self.stacked_pc_for_mode(address_mode, size),
                        address_mode,
                    },
                    resolved.extension_words,
                )))
            }
            AddressMode::AddressRegister(_)
            | AddressMode::PCWithDisplacement
            | AddressMode::PCWithIndex
            | AddressMode::Immediate => Err(M68kError::UnsupportedOpCode(opcode_bits)),
        }
    }

    fn write_target(
        &mut self,
        target: WriteTarget,
        value: u32,
        size: &Size,
        opcode_bits: u16,
    ) -> Result<ExecutorFlow<()>, M68kError> {
        match target {
            WriteTarget::DataRegister(index) => {
                self.write_data_register_sized(index, size, value);
                Ok(ExecutorFlow::Completed(()))
            }
            WriteTarget::Memory {
                address,
                stacked_pc,
                address_mode,
            } => {
                if let Some(cycles) = self.raise_add_sub_address_error_if_unaligned(
                    address,
                    size,
                    opcode_bits,
                    true,
                    address_mode,
                    stacked_pc,
                )? {
                    return Ok(ExecutorFlow::AddressError(cycles));
                }
                self.write_sized_value(address, value, size)?;
                Ok(ExecutorFlow::Completed(()))
            }
        }
    }

    fn read_memory_operand(
        &mut self,
        address: u32,
        size: &Size,
        opcode_bits: u16,
        destination_cycle: bool,
        address_mode: AddressMode,
    ) -> Result<ExecutorFlow<u32>, M68kError> {
        self.read_memory_operand_with_address_error(address, size, |cpu| {
            cpu.raise_add_sub_address_error_if_unaligned(
                address,
                size,
                opcode_bits,
                destination_cycle,
                address_mode,
                cpu.stacked_pc_for_mode(address_mode, size),
            )
        })
    }

    fn raise_add_sub_address_error_if_unaligned(
        &mut self,
        address: u32,
        size: &Size,
        opcode_bits: u16,
        destination_cycle: bool,
        address_mode: AddressMode,
        stacked_pc: u32,
    ) -> Result<Option<u8>, M68kError> {
        if !is_unaligned_word_long(address, size) {
            return Ok(None);
        }

        let program_space = matches!(
            address_mode,
            AddressMode::PCWithDisplacement | AddressMode::PCWithIndex
        );
        let function_code = self.address_error_function_code(program_space);
        let mut ssw_low = address_error_size_base(size) | function_code;
        if destination_cycle {
            ssw_low |= 0x20;
        }

        self.raise_address_error_with_custom_ssw(address, opcode_bits, ssw_low, stacked_pc)?;

        Ok(Some(Self::ADDRESS_ERROR_CYCLES))
    }
}

#[derive(Copy, Clone)]
enum ArithmeticOp {
    Add,
    Sub,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum LogicalOp {
    And,
    Or,
    Eor,
}

impl ArithmeticOp {
    fn apply(self, destination: u32, source: u32, size: &Size) -> u32 {
        match self {
            Self::Add => destination.wrapping_add(source) & size.mask(),
            Self::Sub => destination.wrapping_sub(source) & size.mask(),
        }
    }
}

impl LogicalOp {
    fn apply(self, destination: u32, source: u32, size: &Size) -> u32 {
        match self {
            Self::And => (destination & source) & size.mask(),
            Self::Or => (destination | source) & size.mask(),
            Self::Eor => (destination ^ source) & size.mask(),
        }
    }
}

#[derive(Copy, Clone)]
enum WriteTarget {
    DataRegister(usize),
    Memory {
        address: u32,
        stacked_pc: u32,
        address_mode: AddressMode,
    },
}

impl WriteTarget {
    fn is_memory(&self) -> bool {
        matches!(self, Self::Memory { .. })
    }
}
