use super::{address_mode, is_memory_alterable, is_readable, size_bits};
use crate::instruction::{
    AddSubAndOrEorCmpOpcode, AddaSubaCmpaOpcode, AddxSubxOpcode, OpCode, decode::is_magic_mask,
};

const ADDX_MAGIC: u16 = 0b1101_0001_0000_0000;
const ADDX_MASK: u16 = 0b1111_0001_0011_0000;
const TO_MEMORY: u16 = 0b0000_0001_0000_0000;

pub fn decode(instruction: u16) -> Option<OpCode> {
    let mode = address_mode(instruction)?;
    if size_bits(instruction) == 0b11 {
        return Some(OpCode::Adda(AddaSubaCmpaOpcode::from_bits(instruction)));
    }
    if is_magic_mask(instruction, ADDX_MAGIC, ADDX_MASK) {
        return Some(OpCode::Addx(AddxSubxOpcode::from_bits(instruction)));
    }
    let valid = if instruction & TO_MEMORY == 0 {
        is_readable(instruction, &mode)
    } else {
        is_memory_alterable(&mode)
    };
    valid.then(|| OpCode::Add(AddSubAndOrEorCmpOpcode::from_bits(instruction)))
}
