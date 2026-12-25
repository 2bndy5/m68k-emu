use super::{address_mode, is_memory_alterable, is_readable, size_bits};
use crate::instruction::{
    AddSubAndOrEorCmpOpcode, AddaSubaCmpaOpcode, AddxSubxOpcode, OpCode, decode::is_magic_mask,
};

const SUBX_MAGIC: u16 = 0b1001_0001_0000_0000;
const SUBX_MASK: u16 = 0b1111_0001_0011_0000;
const TO_MEMORY: u16 = 0b0000_0001_0000_0000;

pub fn decode(instruction: u16) -> Option<OpCode> {
    let mode = address_mode(instruction)?;
    if size_bits(instruction) == 0b11 {
        return Some(OpCode::Suba(AddaSubaCmpaOpcode::from_bits(instruction)));
    }
    if is_magic_mask(instruction, SUBX_MAGIC, SUBX_MASK) {
        return Some(OpCode::Subx(AddxSubxOpcode::from_bits(instruction)));
    }
    let valid = if instruction & TO_MEMORY == 0 {
        is_readable(instruction, &mode)
    } else {
        is_memory_alterable(&mode)
    };
    valid.then(|| OpCode::Sub(AddSubAndOrEorCmpOpcode::from_bits(instruction)))
}
