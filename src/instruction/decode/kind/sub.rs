use crate::instruction::{
    AddSubAndOrEorCmpOpcode, AddaSubaCmpaOpcode, AddxSubxOpcode, OpCode, decode::is_magic_mask,
};

const SUBX_MAGIC: u16 = 0b1001_0001_0000_0000;
const SUBX_MASK: u16 = 0b1111_0001_0011_0000;

pub fn decode(instruction: u16) -> Option<OpCode> {
    match true {
        _ if ((instruction >> 6) & 0b11) == 0b11 => {
            Some(OpCode::Suba(AddaSubaCmpaOpcode::from_bits(instruction)))
        }
        _ if is_magic_mask(instruction, SUBX_MAGIC, SUBX_MASK) => {
            Some(OpCode::Subx(AddxSubxOpcode::from_bits(instruction)))
        }
        _ => Some(OpCode::Sub(AddSubAndOrEorCmpOpcode::from_bits(instruction))),
    }
}
