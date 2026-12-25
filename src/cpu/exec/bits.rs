//! Instructions that test and change a single bit.

use crate::{
    M68kDebugger,
    cpu::{Exec, M68k, M68kBus, address::mode_of},
    instruction::{AddressMode, DynamicBitEaOpcode, EffectiveAddress, Size, StaticBitEaOpcode},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BitOperation {
    Test,
    Change,
    Clear,
    Set,
}

impl<B: M68kBus, D: M68kDebugger> M68k<B, D> {
    /// The bit number is in an extension word.
    pub(super) fn static_bit(
        &mut self,
        operation: BitOperation,
        opcode: StaticBitEaOpcode,
    ) -> Exec<()> {
        let number = self.next_word()?.into();
        self.bit(operation, opcode.ea(), number)
    }

    /// The bit number is in a data register.
    pub(super) fn dynamic_bit(
        &mut self,
        operation: BitOperation,
        opcode: DynamicBitEaOpcode,
    ) -> Exec<()> {
        let number = self.data_register(opcode.data_reg());
        self.bit(operation, opcode.ea(), number)
    }

    /// Works on all of a data register, but on a byte elsewhere.
    fn bit(&mut self, operation: BitOperation, ea: EffectiveAddress, number: u32) -> Exec<()> {
        let mode = mode_of(ea);
        let is_register = matches!(mode, AddressMode::DataRegister(_));
        let (size, number) = if is_register {
            (Size::Long, number % 32)
        } else {
            (Size::Byte, number % 8)
        };
        let bit = 1 << number;

        if operation == BitOperation::Test {
            let value = self.read_source(ea, size)?;
            self.set_zero(value & bit == 0);
            self.prefetch()?;
            if is_register || mode == AddressMode::Immediate {
                self.idle(2);
            }
            return Ok(());
        }
        let high_half_idle = if number < 16 { 0 } else { 2 };
        let idle = high_half_idle
            + if operation == BitOperation::Clear {
                4
            } else {
                2
            };
        self.modify(ea, size, idle, |cpu, old| {
            cpu.set_zero(old & bit == 0);
            match operation {
                BitOperation::Test => old,
                BitOperation::Change => old ^ bit,
                BitOperation::Clear => old & !bit,
                BitOperation::Set => old | bit,
            }
        })
    }

    fn set_zero(&mut self, zero: bool) {
        self.set_ccr(self.registers.status.ccr().with_zero(zero));
    }
}
