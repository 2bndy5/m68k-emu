//! Decimal arithmetic: two digits in a byte.
//!
//! The manual leaves N and V undefined, and the result of invalid digits.
//! These follow the real chip, which corrects a binary result.

use super::arithmetic::Alu;
use crate::{
    ControlCodeRegister, M68kDebugger,
    cpu::{Exec, M68k, M68kBus, access::LongOrder, address::mode_of},
    instruction::{AbcdSbcdOpcode, ArithmeticExtendMode, EffectiveAddress, Size},
};

/// The highest bit of each digit.
const DIGIT_CARRIES: u16 = 0x88;

impl<B: M68kBus, D: M68kDebugger> M68k<B, D> {
    fn decimal(&mut self, operation: Alu, old: u32, source: u32) -> u32 {
        let previous = self.registers.status.ccr();
        let (result, ccr) = match operation {
            Alu::Sub => subtract(previous, old as u8, source as u8),
            _ => add(previous, old as u8, source as u8),
        };
        self.set_ccr(ccr);
        result.into()
    }

    /// `ABCD` and `SBCD`.
    pub(super) fn alu_decimal(&mut self, operation: Alu, opcode: AbcdSbcdOpcode) -> Exec<()> {
        let (source, destination) = (opcode.src_reg(), opcode.dst_reg());
        if opcode.mode() == ArithmeticExtendMode::DataRegister {
            let result = self.decimal(
                operation,
                self.data_register(destination),
                self.data_register(source),
            );
            self.set_data_register(destination, result, Size::Byte);
            self.prefetch()?;
            self.idle(2);
            return Ok(());
        }
        self.idle(2);
        let source = self.read_decrement(source, Size::Byte)?;
        let old = self.read_decrement(destination, Size::Byte)?;
        let result = self.decimal(operation, old, source);
        self.prefetch()?;
        let address = self.address_register(destination);
        self.write_data(address, result, Size::Byte, LongOrder::HighFirst)
    }

    pub(super) fn nbcd(&mut self, ea: EffectiveAddress) -> Exec<()> {
        self.modify(ea, Size::Byte, 0, |cpu, old| cpu.decimal(Alu::Sub, 0, old))?;
        if !mode_of(ea).is_memory() {
            self.idle(2);
        }
        Ok(())
    }
}

/// 6 for each digit whose carry is set, to skip the values 10 to 15.
fn correction(carries: u16) -> u16 {
    carries - (carries >> 2)
}

fn add(previous: ControlCodeRegister, old: u8, source: u8) -> (u8, ControlCodeRegister) {
    let (old, source) = (u16::from(old), u16::from(source));
    let sum = old + source + u16::from(previous.extend());
    let binary_carries = (old & source | !sum & (old | source)) & DIGIT_CARRIES;
    // Adding 6 more overflows a digit exactly when it is above 9.
    let decimal_carries = (((sum + 0x66) ^ sum) & 0x110) >> 1;
    let result = sum + correction(binary_carries | decimal_carries);
    let carry = (binary_carries | sum & !result) & 0x80 != 0;
    let overflow = !sum & result & 0x80 != 0;
    let result = result as u8;
    let ccr = ControlCodeRegister::for_nbcd(previous, result, carry, overflow);
    (result, ccr)
}

fn subtract(previous: ControlCodeRegister, old: u8, source: u8) -> (u8, ControlCodeRegister) {
    let (old, source) = (u16::from(old), u16::from(source));
    let difference = old
        .wrapping_sub(source)
        .wrapping_sub(previous.extend().into());
    let borrows = (!old & source | difference & (!old | source)) & DIGIT_CARRIES;
    let result = difference.wrapping_sub(correction(borrows));
    let borrow = (borrows | !difference & result) & 0x80 != 0;
    let overflow = difference & !result & 0x80 != 0;
    let result = result as u8;
    let ccr = ControlCodeRegister::for_nbcd(previous, result, borrow, overflow);
    (result, ccr)
}
