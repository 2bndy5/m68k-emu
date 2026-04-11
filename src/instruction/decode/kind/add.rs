use crate::instruction::{
    AddSubAndOrEorCmpOpcode, AddaSubaCmpaOpcode, AddxSubxOpcode, OpCode, decode::is_magic_mask,
};

const ADDX_MAGIC: u16 = 0b1101_0001_0000_0000;
const ADDX_MASK: u16 = 0b1111_0001_0011_0000;

pub fn decode(instruction: u16) -> Option<OpCode> {
    match true {
        _ if ((instruction >> 6) & 0b11) == 0b11 => {
            Some(OpCode::Adda(AddaSubaCmpaOpcode::from_bits(instruction)))
        }
        _ if is_magic_mask(instruction, ADDX_MAGIC, ADDX_MASK) => {
            Some(OpCode::Addx(AddxSubxOpcode::from_bits(instruction)))
        }
        _ => Some(OpCode::Add(AddSubAndOrEorCmpOpcode::from_bits(instruction))),
    }
}
