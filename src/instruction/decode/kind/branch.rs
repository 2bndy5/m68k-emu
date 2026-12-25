use crate::instruction::{BranchOpcode, OpCode};

pub fn decode(instruction: u16) -> OpCode {
    let operation = match instruction >> 8 & 0xF {
        0 => OpCode::Bra,
        1 => OpCode::Bsr,
        _ => OpCode::Bcc,
    };
    operation(BranchOpcode::from_bits(instruction))
}
