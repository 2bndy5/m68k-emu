use crate::{
    ControlCodeRegister, M68k, M68kBus, M68kError,
    instruction::{AddressMode, SingleEaSizeOpcode, Size},
};

#[derive(Copy, Clone)]
enum UnaryEaOp {
    Negx,
    Clr,
    Neg,
    Not,
    Tst,
}

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_negx(&mut self, opcode: SingleEaSizeOpcode) -> Result<u8, M68kError> {
        self.execute_single_ea_size(opcode, UnaryEaOp::Negx)
    }

    pub(crate) fn execute_clr(&mut self, opcode: SingleEaSizeOpcode) -> Result<u8, M68kError> {
        self.execute_single_ea_size(opcode, UnaryEaOp::Clr)
    }

    pub(crate) fn execute_neg(&mut self, opcode: SingleEaSizeOpcode) -> Result<u8, M68kError> {
        self.execute_single_ea_size(opcode, UnaryEaOp::Neg)
    }

    pub(crate) fn execute_not(&mut self, opcode: SingleEaSizeOpcode) -> Result<u8, M68kError> {
        self.execute_single_ea_size(opcode, UnaryEaOp::Not)
    }

    pub(crate) fn execute_tst(&mut self, opcode: SingleEaSizeOpcode) -> Result<u8, M68kError> {
        self.execute_single_ea_size(opcode, UnaryEaOp::Tst)
    }

    fn execute_single_ea_size(
        &mut self,
        opcode: SingleEaSizeOpcode,
        op: UnaryEaOp,
    ) -> Result<u8, M68kError> {
        let address_mode = opcode
            .ea()
            .address_mode()
            .ok_or(M68kError::UnsupportedOpCode(op.opcode_bits(opcode)))?;
        let size = opcode.size();

        match address_mode {
            AddressMode::DataRegister(reg) => {
                let index = reg as usize;
                let source = size.mask_value(self.registers.data[index]);
                let previous = self.registers.status.ccr();
                let outcome = op.apply(source, &size, previous);

                if op.writes_result() {
                    self.registers.data[index] =
                        size.merge_value(self.registers.data[index], outcome.value);
                }

                self.registers.status = self.registers.status.with_ccr(outcome.ccr);
                self.registers.pc = self.registers.pc.wrapping_add(2);
                Ok(op.cycles_data_register(&size))
            }
            AddressMode::Address(_)
            | AddressMode::AddressWithPostIncrement(_)
            | AddressMode::AddressWithPreDecrement(_)
            | AddressMode::AddressWithDisplacement(_)
            | AddressMode::AddressWithIndex(_)
            | AddressMode::AbsoluteShort
            | AddressMode::AbsoluteLong => {
                let resolved = self.resolve_memory_ea(
                    address_mode,
                    op.opcode_bits(opcode),
                    2,
                    &size,
                    false,
                    matches!(size, Size::Word),
                )?;

                if let Some(cycles) = self.raise_single_ea_address_error_if_unaligned(
                    resolved.address,
                    &size,
                    op.opcode_bits(opcode),
                    address_mode,
                    self.stacked_pc_for_mode(address_mode, &size),
                )? {
                    return Ok(cycles);
                }

                let previous = self.registers.status.ccr();
                let source = if matches!(op, UnaryEaOp::Clr) {
                    0
                } else {
                    self.read_sized_value(resolved.address, &size)?
                };
                let outcome = op.apply(source, &size, previous);

                if op.writes_result() {
                    self.write_sized_value(resolved.address, outcome.value, &size)?;
                }

                if let Some((register, step)) = resolved.post_increment {
                    self.write_address_register(
                        register,
                        self.read_address_register(register).wrapping_add(step),
                    );
                }

                self.registers.status = self.registers.status.with_ccr(outcome.ccr);
                self.advance_pc_by_words(resolved.extension_words);
                Ok(op.cycles_memory(&size))
            }
            AddressMode::AddressRegister(_)
            | AddressMode::PCWithDisplacement
            | AddressMode::PCWithIndex
            | AddressMode::Immediate => Err(M68kError::UnsupportedOpCode(op.opcode_bits(opcode))),
        }
    }

    fn raise_single_ea_address_error_if_unaligned(
        &mut self,
        address: u32,
        size: &Size,
        opcode_bits: u16,
        address_mode: AddressMode,
        stacked_pc: u32,
    ) -> Result<Option<u8>, M68kError> {
        self.raise_data_address_error_if_unaligned(
            address,
            size,
            opcode_bits,
            address_mode,
            stacked_pc,
            false,
        )
    }
}

struct UnaryOutcome {
    value: u32,
    ccr: ControlCodeRegister,
}

impl UnaryEaOp {
    fn opcode_bits(self, opcode: SingleEaSizeOpcode) -> u16 {
        let low = opcode.into_bits() as u16;
        match self {
            Self::Negx => 0x4000 | low,
            Self::Clr => 0x4200 | low,
            Self::Neg => 0x4400 | low,
            Self::Not => 0x4600 | low,
            Self::Tst => 0x4A00 | low,
        }
    }

    fn writes_result(self) -> bool {
        !matches!(self, Self::Tst)
    }

    fn apply(self, source: u32, size: &Size, previous: ControlCodeRegister) -> UnaryOutcome {
        match self {
            Self::Clr => UnaryOutcome {
                value: 0,
                ccr: ControlCodeRegister::for_logic(previous, 0, size),
            },
            Self::Not => {
                let result = size.mask_value(!source);
                UnaryOutcome {
                    value: result,
                    ccr: ControlCodeRegister::for_logic(previous, result, size),
                }
            }
            Self::Tst => UnaryOutcome {
                value: source,
                ccr: ControlCodeRegister::for_logic(previous, source, size),
            },
            Self::Neg => {
                let result = 0u32.wrapping_sub(source) & size.mask();
                UnaryOutcome {
                    value: result,
                    ccr: ControlCodeRegister::for_sub(0, source, result, size),
                }
            }
            Self::Negx => {
                let mask = size.mask();
                let sign = size.sign_bit_mask();
                let source = source & mask;
                let extend = previous.extend() as u64;
                let rhs = (source as u64).wrapping_add(extend);
                let result = (0u64.wrapping_sub(rhs) as u32) & mask;
                let borrow = rhs != 0;
                let overflow = ((source & result) & sign) != 0;
                let zero = if result == 0 { previous.zero() } else { false };

                UnaryOutcome {
                    value: result,
                    ccr: ControlCodeRegister::new()
                        .with_negate((result & sign) != 0)
                        .with_zero(zero)
                        .with_overflow(overflow)
                        .with_carry(borrow)
                        .with_extend(borrow),
                }
            }
        }
    }

    fn cycles_data_register(self, size: &Size) -> u8 {
        match self {
            Self::Tst => 4,
            Self::Negx | Self::Clr | Self::Neg | Self::Not => match size {
                Size::Long => 6,
                Size::Byte | Size::Word => 4,
            },
        }
    }

    fn cycles_memory(self, size: &Size) -> u8 {
        match self {
            Self::Tst => 4,
            Self::Negx | Self::Clr | Self::Neg | Self::Not => match size {
                Size::Long => 12,
                Size::Byte | Size::Word => 8,
            },
        }
    }
}
