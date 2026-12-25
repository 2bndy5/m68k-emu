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
    match OpCodeKind::of(instruction) {
        BitOps => bit_ops::decode(instruction),
        MoveByte | MoveLong | MoveWord => move_::decode(instruction),
        Misc => misc::decode(instruction),
        AddSubQ => add_sub_q::decode(instruction),
        Branch => Some(branch::decode(instruction)),
        MoveQ => move_q::decode(instruction),
        DivOr => and_or::decode_or(instruction),
        Sub => add_sub::decode(instruction, OpCode::Sub, OpCode::Suba, OpCode::Subx),
        ALine => Some(OpCode::LineA),
        CmpEor => cmp_eor::decode(instruction),
        MulAnd => and_or::decode_and(instruction),
        Add => add_sub::decode(instruction, OpCode::Add, OpCode::Adda, OpCode::Addx),
        Shift => shift::decode(instruction),
        FLine => Some(OpCode::LineF),
    }
}
