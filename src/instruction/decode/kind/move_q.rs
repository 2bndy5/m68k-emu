use crate::instruction::{MoveQOpcode, OpCode};

const FIXED_BIT: u16 = 0b0000_0001_0000_0000;

pub fn decode(instruction: u16) -> Option<OpCode> {
    (instruction & FIXED_BIT == 0).then(|| OpCode::MoveQ(MoveQOpcode::from_bits(instruction)))
}
