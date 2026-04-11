use crate::instruction::{MoveQOpcode, OpCode};

pub fn decode(instruction: u16) -> Option<OpCode> {
    let fixed_bit = (instruction >> 8) & 1 == 0;
    if fixed_bit {
        return Some(OpCode::MoveQ(MoveQOpcode::from_bits(instruction)));
    }
    None
}
