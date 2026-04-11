use crate::instruction::{
    AbcdSbcdOpcode, AddSubAndOrEorCmpOpcode, DivMulEaOpcode, ExgOpcode, OpCode,
    decode::is_magic_mask,
};

const ABCD_MASK: u16 = 0b1111_0001_1111_0000;
const ABCD_MAGIC: u16 = 0b1100_0001_0000_0000;

const EXG_MASK: u16 = 0b1111_0001_0011_0000;
const EXG_MAGIC: u16 = 0b1100_0001_0000_0000;

pub fn decode(instruction: u16) -> Option<OpCode> {
    let fixed_bits = (instruction >> 6) & 7;
    match fixed_bits {
        0b011 => Some(OpCode::Mulu(DivMulEaOpcode::from_bits(instruction))),
        0b111 => Some(OpCode::Muls(DivMulEaOpcode::from_bits(instruction))),
        _ if is_magic_mask(instruction, ABCD_MAGIC, ABCD_MASK) => {
            Some(OpCode::Abcd(AbcdSbcdOpcode::from_bits(instruction)))
        }
        _ if is_magic_mask(instruction, EXG_MAGIC, EXG_MASK) => {
            Some(OpCode::Exg(ExgOpcode::from_bits(instruction)))
        }
        _ => Some(OpCode::And(AddSubAndOrEorCmpOpcode::from_bits(instruction))),
    }
}
