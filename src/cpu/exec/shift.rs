//! Shifts and rotates.

use crate::{
    ConditionCodeRegister, M68kDebugger,
    cpu::{Exec, M68k, M68kBus},
    instruction::{RotateDirection, RotateMode, ShiftRotateMemOpcode, ShiftRotateRegOpcode, Size},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Shift {
    Arithmetic,
    Logical,
    /// Rotates through X.
    RotateExtended,
    Rotate,
}

impl<B: M68kBus, D: M68kDebugger> M68k<B, D> {
    fn shift(
        &mut self,
        kind: Shift,
        direction: RotateDirection,
        value: u32,
        count: u32,
        size: Size,
    ) -> u32 {
        let previous = self.registers.status.ccr();
        let (result, ccr) = shift(kind, direction, value, count, size, previous);
        self.set_ccr(ccr);
        result
    }

    pub(super) fn shift_register(&mut self, kind: Shift, opcode: ShiftRotateRegOpcode) -> Exec<()> {
        let size = opcode.size();
        let count = match opcode.mode() {
            RotateMode::Register => self.data_register(opcode.rotation()) % 64,
            RotateMode::Immediate if opcode.rotation() == 0 => 8,
            RotateMode::Immediate => opcode.rotation().into(),
        };
        let value = self.data_register(opcode.reg());
        let result = self.shift(kind, opcode.direction(), value, count, size);
        self.set_data_register(opcode.reg(), result, size);
        self.prefetch()?;
        let base = if size == Size::Long { 4 } else { 2 };
        self.idle(base + 2 * count);
        Ok(())
    }

    pub(super) fn shift_memory(&mut self, kind: Shift, opcode: ShiftRotateMemOpcode) -> Exec<()> {
        self.modify(opcode.ea(), Size::Word, 0, |cpu, old| {
            cpu.shift(kind, opcode.direction(), old, 1, Size::Word)
        })
    }
}

/// Shifts one bit at a time, as the chip does.
fn shift(
    kind: Shift,
    direction: RotateDirection,
    value: u32,
    count: u32,
    size: Size,
    previous: ConditionCodeRegister,
) -> (u32, ConditionCodeRegister) {
    let sign = size.sign_bit_mask();
    let mut value = size.mask_value(value);
    let mut extend = previous.extend();
    let mut carry = kind == Shift::RotateExtended && extend;
    let mut overflow = false;
    for _ in 0..count {
        let old = value;
        carry = match direction {
            RotateDirection::Left => old & sign != 0,
            RotateDirection::Right => old & 1 != 0,
        };
        let incoming = match (kind, &direction) {
            (Shift::Arithmetic, RotateDirection::Right) => old & sign != 0,
            (Shift::Arithmetic | Shift::Logical, _) => false,
            (Shift::RotateExtended, _) => extend,
            (Shift::Rotate, _) => carry,
        };
        value = match direction {
            RotateDirection::Left => size.mask_value(old << 1) | u32::from(incoming),
            RotateDirection::Right => old >> 1 | if incoming { sign } else { 0 },
        };
        if kind != Shift::Rotate {
            extend = carry;
        }
        overflow |= kind == Shift::Arithmetic && (old ^ value) & sign != 0;
    }
    let ccr = ConditionCodeRegister::for_logic(previous, value, &size)
        .with_extend(extend)
        .with_overflow(overflow)
        .with_carry(carry);
    (value, ccr)
}
