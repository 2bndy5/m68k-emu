use super::{
    OpCode,
    OpCodeKind::{self, *},
};
use crate::Model;

mod kind;
use kind::*;

/// Decodes the first word of an instruction for the given chip.
///
/// Returns [`None`] if the chip has no such instruction. The chip then raises
/// an illegal instruction exception.
pub fn decode_instruction(instruction: u16, model: Model) -> Option<OpCode> {
    // The 68000 is the only chip so far. Later ones add opcodes per model.
    let Model::M68000 = model;
    let op_code_kind = OpCodeKind::from_u8((instruction >> 12) as u8)?;

    match op_code_kind {
        BitOps => bit_ops::decode(instruction),
        MoveByte | MoveLong | MoveWord => move_::decode(instruction),
        Misc => misc::decode(instruction),
        AddSubQ => add_sub_q::decode(instruction),
        Branch => branch::decode(instruction),
        MoveQ => move_q::decode(instruction),
        DivOr => div_or::decode(instruction),
        Sub => sub::decode(instruction),
        ALine => Some(OpCode::LineA),
        CmpEor => cmp_eor::decode(instruction),
        MulAnd => mul_and::decode(instruction),
        Add => add::decode(instruction),
        Shift => shift::decode(instruction),
        FLine => Some(OpCode::LineF),
    }
}
