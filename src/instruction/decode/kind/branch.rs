use crate::instruction::{BranchOpcode, OpCode};

pub fn decode(instruction: u16) -> Option<OpCode> {
    let condition = (instruction >> 8) as u8 & 0x0F;
    match condition {
        0 => Some(OpCode::Bra(BranchOpcode::from_bits(instruction))),
        1 => Some(OpCode::Bsr(BranchOpcode::from_bits(instruction))),
        _ => Some(OpCode::Bcc(BranchOpcode::from_bits(instruction))),
    }
}
