use super::{address_mode, is_magic_mask, is_memory_alterable, is_readable, size_bits};
use crate::instruction::{AddSubAndOrEorCmpOpcode, AddaSubaCmpaOpcode, AddxSubxOpcode, OpCode};

const EXTENDED_MASK: u16 = 0b0000_0001_0011_0000;
const EXTENDED_MAGIC: u16 = 0b0000_0001_0000_0000;
const TO_MEMORY: u16 = 0b0000_0001_0000_0000;

/// Decodes `ADD`, `ADDA` and `ADDX`, or the same forms of `SUB`.
pub fn decode(
    instruction: u16,
    data: fn(AddSubAndOrEorCmpOpcode) -> OpCode,
    address: fn(AddaSubaCmpaOpcode) -> OpCode,
    extended: fn(AddxSubxOpcode) -> OpCode,
) -> Option<OpCode> {
    let mode = address_mode(instruction)?;
    if size_bits(instruction) == 0b11 {
        return Some(address(AddaSubaCmpaOpcode::from_bits(instruction)));
    }
    if is_magic_mask(instruction, EXTENDED_MAGIC, EXTENDED_MASK) {
        return Some(extended(AddxSubxOpcode::from_bits(instruction)));
    }
    let valid = if instruction & TO_MEMORY == 0 {
        is_readable(instruction, &mode)
    } else {
        is_memory_alterable(&mode)
    };
    valid.then(|| data(AddSubAndOrEorCmpOpcode::from_bits(instruction)))
}
