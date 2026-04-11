use crate::instruction::{MoveAOpcode, MoveOpcode, OpCode};

pub fn decode(instruction: u16) -> Option<OpCode> {
    let dst_mode = ((instruction >> 6) & 7) as u8;
    if dst_mode == 1 {
        Some(OpCode::MoveA(MoveAOpcode::from_bits(instruction)))
    } else {
        Some(OpCode::Move(MoveOpcode::from_bits(instruction)))
    }
}
