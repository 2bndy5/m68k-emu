use crate::{
    M68k, M68kBus, M68kError,
    exception::ExceptionVector,
    instruction::{AddressMode, DivMulEaOpcode, Size},
};

use super::{ExecutorFlow, address_error_size_base, is_unaligned_word_long};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    const DIVU_CYCLES_68000: u8 = 140;
    const DIVS_CYCLES_68000: u8 = 158;
    const MULU_CYCLES_68000: u8 = 38;
    const MULS_CYCLES_68000: u8 = 38;

    pub(crate) fn execute_divu(&mut self, opcode: DivMulEaOpcode) -> Result<u8, M68kError> {
        let destination = opcode.data_reg() as usize;
        let (source, extension_words) = match self.read_div_mul_source_word(opcode)? {
            ExecutorFlow::Completed(result) => result,
            ExecutorFlow::AddressError(cycles) => return Ok(cycles),
        };

        if source == 0 {
            let stacked_pc = self.extension_base_pc(extension_words);
            return self.raise_group2_exception(ExceptionVector::IntegerDivideByZero, stacked_pc);
        }

        let source_u32 = source as u32;
        let dividend = self.registers.data[destination];
        let quotient = dividend / source_u32;

        if quotient > u16::MAX as u32 {
            self.set_div_mul_flags(true, false, true, false);
            self.advance_pc_by_words(extension_words);
            return Ok(Self::DIVU_CYCLES_68000);
        }

        let remainder = dividend % source_u32;
        self.registers.data[destination] = Self::pack_division_result(quotient, remainder);

        self.set_div_mul_flags(
            (quotient & 0x8000) != 0,
            (quotient & 0xFFFF) == 0,
            false,
            false,
        );

        self.advance_pc_by_words(extension_words);
        Ok(Self::DIVU_CYCLES_68000)
    }

    pub(crate) fn execute_divs(&mut self, opcode: DivMulEaOpcode) -> Result<u8, M68kError> {
        let destination = opcode.data_reg() as usize;
        let (source, extension_words) = match self.read_div_mul_source_word(opcode)? {
            ExecutorFlow::Completed(result) => result,
            ExecutorFlow::AddressError(cycles) => return Ok(cycles),
        };

        let divisor = source as i16 as i32;
        if divisor == 0 {
            let stacked_pc = self.extension_base_pc(extension_words);
            return self.raise_group2_exception(ExceptionVector::IntegerDivideByZero, stacked_pc);
        }

        let dividend = self.registers.data[destination] as i32;

        // Mirrors Musashi/68000 behavior for the INT32_MIN / -1 overflow corner case.
        if dividend == i32::MIN && divisor == -1 {
            self.registers.data[destination] = 0;
            self.set_div_mul_flags(false, false, false, false);
            self.advance_pc_by_words(extension_words);
            return Ok(Self::DIVS_CYCLES_68000);
        }

        let quotient = dividend / divisor;
        let remainder = dividend % divisor;

        if quotient < i16::MIN as i32 || quotient > i16::MAX as i32 {
            self.set_div_mul_flags(true, false, true, false);
            self.advance_pc_by_words(extension_words);
            return Ok(Self::DIVS_CYCLES_68000);
        }

        self.registers.data[destination] =
            Self::pack_division_result(quotient as u32, remainder as u32);

        self.set_div_mul_flags(
            (quotient as u16 & 0x8000) != 0,
            (quotient as u16) == 0,
            false,
            false,
        );

        self.advance_pc_by_words(extension_words);
        Ok(Self::DIVS_CYCLES_68000)
    }

    pub(crate) fn execute_mulu(&mut self, opcode: DivMulEaOpcode) -> Result<u8, M68kError> {
        self.execute_mul_word(opcode, false)
    }

    pub(crate) fn execute_muls(&mut self, opcode: DivMulEaOpcode) -> Result<u8, M68kError> {
        self.execute_mul_word(opcode, true)
    }

    fn execute_mul_word(&mut self, opcode: DivMulEaOpcode, signed: bool) -> Result<u8, M68kError> {
        let destination = opcode.data_reg() as usize;
        let (source, extension_words) = match self.read_div_mul_source_word(opcode)? {
            ExecutorFlow::Completed(result) => result,
            ExecutorFlow::AddressError(cycles) => return Ok(cycles),
        };

        let result = if signed {
            let lhs = source as i16 as i32;
            let rhs = self.registers.data[destination] as u16 as i16 as i32;
            lhs.wrapping_mul(rhs) as u32
        } else {
            let lhs = source as u32;
            let rhs = self.registers.data[destination] as u16 as u32;
            lhs.wrapping_mul(rhs)
        };
        self.registers.data[destination] = result;

        self.set_div_mul_flags((result & 0x8000_0000) != 0, result == 0, false, false);

        self.advance_pc_by_words(extension_words);
        Ok(if signed {
            Self::MULS_CYCLES_68000
        } else {
            Self::MULU_CYCLES_68000
        })
    }

    fn pack_division_result(quotient: u32, remainder: u32) -> u32 {
        ((remainder & 0xFFFF) << 16) | (quotient & 0xFFFF)
    }

    fn set_div_mul_flags(&mut self, negate: bool, zero: bool, overflow: bool, carry: bool) {
        self.registers.status = self.registers.status.with_ccr(
            self.registers
                .status
                .ccr()
                .with_negate(negate)
                .with_zero(zero)
                .with_overflow(overflow)
                .with_carry(carry),
        );
    }

    fn read_div_mul_source_word(
        &mut self,
        opcode: DivMulEaOpcode,
    ) -> Result<ExecutorFlow<(u16, u32)>, M68kError> {
        let opcode_bits = opcode.into_bits();
        let address_mode = opcode
            .ea()
            .address_mode()
            .ok_or(M68kError::UnsupportedOpCode(opcode_bits))?;

        match address_mode {
            AddressMode::DataRegister(reg) => Ok(ExecutorFlow::Completed((
                self.registers.data[reg as usize] as u16,
                0,
            ))),
            AddressMode::AddressRegister(_) => Err(M68kError::UnsupportedOpCode(opcode_bits)),
            AddressMode::Immediate => Ok(ExecutorFlow::Completed((
                self.bus.read_16(self.registers.pc.wrapping_add(2))?,
                1,
            ))),
            _ => {
                let resolved =
                    self.resolve_memory_ea(address_mode, opcode_bits, 2, &Size::Word, true, true)?;
                let stacked_pc = self.stacked_pc_for_mode(address_mode, &Size::Word);
                if let Some(cycles) = self.raise_div_mul_address_error_if_unaligned(
                    resolved.address,
                    opcode_bits,
                    address_mode,
                    stacked_pc,
                )? {
                    return Ok(ExecutorFlow::AddressError(cycles));
                }

                Ok(ExecutorFlow::Completed((
                    self.read_sized_value(resolved.address, &Size::Word)? as u16,
                    resolved.extension_words,
                )))
            }
        }
    }

    fn raise_div_mul_address_error_if_unaligned(
        &mut self,
        address: u32,
        opcode_bits: u16,
        address_mode: AddressMode,
        stacked_pc: u32,
    ) -> Result<Option<u8>, M68kError> {
        if !is_unaligned_word_long(address, &Size::Word) {
            return Ok(None);
        }

        let program_space = matches!(
            address_mode,
            AddressMode::PCWithDisplacement | AddressMode::PCWithIndex
        );
        let mut ssw_low =
            address_error_size_base(&Size::Word) | self.address_error_function_code(program_space);
        ssw_low |= 0x80;
        if !matches!(
            address_mode,
            AddressMode::Address(_) | AddressMode::AddressWithPostIncrement(_)
        ) {
            ssw_low |= 0x20;
        }

        self.raise_address_error_with_custom_ssw(address, opcode_bits, ssw_low, stacked_pc)?;
        Ok(Some(Self::ADDRESS_ERROR_CYCLES))
    }
}
