//! Multiplication, division and `CHK`.
//!
//! The chip works bit by bit, so the time depends on the operands.

use crate::{
    ConditionCodeRegister, M68kDebugger,
    cpu::{ExceptionVector, Exec, M68k, M68kBus},
    instruction::{DivMulEaOpcode, LeaChkOpcode, Size},
};

impl<B: M68kBus, D: M68kDebugger> M68k<B, D> {
    pub(super) fn mulu(&mut self, opcode: DivMulEaOpcode) -> Exec<()> {
        let source = self.read_source(opcode.ea(), Size::Word)?;
        let factor = self.data_register(opcode.data_reg()) & 0xFFFF;
        self.finish_multiplication(opcode, factor * source, source.count_ones())
    }

    pub(super) fn muls(&mut self, opcode: DivMulEaOpcode) -> Exec<()> {
        let source = self.read_source(opcode.ea(), Size::Word)? as u16;
        let factor = self.data_register(opcode.data_reg()) as i16;
        let product = i32::from(factor) * i32::from(source as i16);
        // Each run of equal bits takes one addition or subtraction.
        let changes = (source ^ source << 1).count_ones();
        self.finish_multiplication(opcode, product as u32, changes)
    }

    fn finish_multiplication(
        &mut self,
        opcode: DivMulEaOpcode,
        product: u32,
        additions: u32,
    ) -> Exec<()> {
        self.set_data_register(opcode.data_reg(), product, Size::Long);
        self.set_logic_flags(product, Size::Long);
        self.prefetch()?;
        self.idle(34 + 2 * additions);
        Ok(())
    }

    pub(super) fn divu(&mut self, opcode: DivMulEaOpcode) -> Exec<()> {
        let divisor = self.read_source(opcode.ea(), Size::Word)?;
        let dividend = self.data_register(opcode.data_reg());
        let Some(quotient) = dividend.checked_div(divisor) else {
            return self.divide_by_zero();
        };
        if quotient > 0xFFFF {
            self.idle(6);
            return self.divide_overflow();
        }
        self.idle(divu_idle(dividend, divisor));
        self.finish_division(opcode, quotient, dividend % divisor)
    }

    pub(super) fn divs(&mut self, opcode: DivMulEaOpcode) -> Exec<()> {
        let divisor = i32::from(self.read_source(opcode.ea(), Size::Word)? as i16);
        let dividend = self.data_register(opcode.data_reg()) as i32;
        if divisor == 0 {
            return self.divide_by_zero();
        }
        let magnitude = dividend.unsigned_abs() / divisor.unsigned_abs();
        self.idle(divs_idle(dividend, divisor, magnitude));
        // The division itself can only wrap where the magnitude is too large.
        let quotient = dividend.wrapping_div(divisor);
        if magnitude > 0xFFFF || i16::try_from(quotient).is_err() {
            return self.divide_overflow();
        }
        let remainder = dividend.wrapping_rem(divisor);
        self.finish_division(opcode, quotient as u32, remainder as u32)
    }

    fn finish_division(
        &mut self,
        opcode: DivMulEaOpcode,
        quotient: u32,
        remainder: u32,
    ) -> Exec<()> {
        let result = remainder << 16 | quotient & 0xFFFF;
        self.set_data_register(opcode.data_reg(), result, Size::Long);
        self.set_logic_flags(quotient, Size::Word);
        self.prefetch()
    }

    /// Leaves the operands unchanged.
    fn divide_overflow(&mut self) -> Exec<()> {
        let extend = self.registers.status.ccr().extend();
        self.set_ccr(
            ConditionCodeRegister::new()
                .with_extend(extend)
                .with_negate(true)
                .with_overflow(true),
        );
        self.prefetch()
    }

    fn divide_by_zero(&mut self) -> Exec<()> {
        // The manual leaves N, Z and V undefined, and clears C.
        self.set_ccr(self.registers.status.ccr().with_carry(false));
        self.enter_exception(
            ExceptionVector::IntegerDivideByZero as u8,
            8,
            self.following_address(),
        )
    }

    pub(super) fn chk(&mut self, opcode: LeaChkOpcode) -> Exec<()> {
        let bound = self.read_source(opcode.ea(), Size::Word)? as i16;
        let value = self.data_register(opcode.reg()) as i16;
        let extend = self.registers.status.ccr().extend();
        self.set_ccr(
            ConditionCodeRegister::new()
                .with_extend(extend)
                .with_negate(value < 0)
                .with_zero(value == 0),
        );
        // The chip first compares with the bound, then with zero.
        let (_, overflow) = value.overflowing_sub(bound);
        if value > bound || overflow {
            self.enter_exception(ExceptionVector::Chk as u8, 8, self.following_address())
        } else if value < 0 {
            self.enter_exception(ExceptionVector::Chk as u8, 10, self.following_address())
        } else {
            self.idle(6);
            self.prefetch()
        }
    }
}

/// The clocks that `DIVU` takes without the bus. The method is by
/// Jorge Cwik, copyright 2005, under the GPL, version 2 or later. WinUAE has it as
/// `getDivu68kCycles`.
fn divu_idle(dividend: u32, divisor: u32) -> u32 {
    let divisor = divisor << 16;
    let mut remainder = dividend;
    let mut clocks = 72;
    for _ in 0..15 {
        let carry = remainder >> 31 != 0;
        remainder <<= 1;
        if carry {
            remainder = remainder.wrapping_sub(divisor);
        } else if remainder >= divisor {
            remainder -= divisor;
            clocks += 2;
        } else {
            clocks += 4;
        }
    }
    clocks
}

/// `magnitude` is the quotient of the absolute values.
fn divs_idle(dividend: i32, divisor: i32, magnitude: u32) -> u32 {
    let start = if dividend < 0 { 14 } else { 12 };
    if magnitude > 0xFFFF {
        return start;
    }
    let zeros = 15 - (magnitude >> 1).count_ones();
    let sign_clocks = match (dividend < 0, divisor < 0) {
        (false, false) => 104,
        (true, false) => 108,
        _ => 106,
    };
    start + sign_clocks + 2 * zeros
}
