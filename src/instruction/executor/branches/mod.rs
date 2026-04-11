mod branch;
mod effective_address;
mod scc_dbcc;
mod trap;
mod unit;

use crate::instruction::AddressMode;
use crate::{M68k, M68kBus, M68kDebugger, instruction::Condition};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: M68kDebugger,
{
    fn condition_is_true(&self, condition: Condition) -> bool {
        let ccr = self.registers.status.ccr();
        let carry = ccr.carry();
        let zero = ccr.zero();
        let negative = ccr.negate();
        let overflow = ccr.overflow();

        match condition {
            Condition::True => true,
            Condition::False => false,
            Condition::Higher => !carry && !zero,
            Condition::LowerOrSame => carry || zero,
            Condition::CarryClear => !carry,
            Condition::CarrySet => carry,
            Condition::NotEqual => !zero,
            Condition::Equal => zero,
            Condition::OverflowClear => !overflow,
            Condition::OverflowSet => overflow,
            Condition::Plus => !negative,
            Condition::Minus => negative,
            Condition::GreaterOrEqual => negative == overflow,
            Condition::LessThan => negative != overflow,
            Condition::GreaterThan => !zero && (negative == overflow),
            Condition::LesserOrEqual => zero || (negative != overflow),
        }
    }

    fn prefetch_address_error_ssw_low(&self, opcode: u16) -> u8 {
        // WinUAE 68000 behavior: low 5 bits are access mode, upper low-byte bits
        // retain opcode bits 7..5 for undocumented frame contents.
        let mut mode = 0x12u8; // instruction fetch, read cycle, function code 2
        if self.registers.status.sys().supervisor_state() {
            mode |= 0x04;
        }
        (opcode as u8 & 0xE0) | mode
    }
}

fn alterable_memory_cycles(
    address_mode: AddressMode,
    direct_or_postinc: u8,
    predecrement: u8,
    displacement_or_abs_short: u8,
    index_or_abs_long: u8,
) -> u8 {
    match address_mode {
        AddressMode::Address(_) | AddressMode::AddressWithPostIncrement(_) => direct_or_postinc,
        AddressMode::AddressWithPreDecrement(_) => predecrement,
        AddressMode::AddressWithDisplacement(_) | AddressMode::AbsoluteShort => {
            displacement_or_abs_short
        }
        AddressMode::AddressWithIndex(_) | AddressMode::AbsoluteLong => index_or_abs_long,
        _ => direct_or_postinc,
    }
}
