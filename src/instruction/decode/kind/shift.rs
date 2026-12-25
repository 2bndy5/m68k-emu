use super::{address_mode, is_memory_alterable, size_bits};
use crate::instruction::{OpCode, ShiftRotateMemOpcode, ShiftRotateRegOpcode};

pub fn decode(instruction: u16) -> Option<OpCode> {
    if size_bits(instruction) == 0b11 {
        decode_memory(instruction)
    } else {
        Some(decode_register(instruction))
    }
}

fn decode_memory(instruction: u16) -> Option<OpCode> {
    let operation = match instruction >> 9 & 0b111 {
        0b000 => OpCode::AsMem,
        0b001 => OpCode::LsMem,
        0b010 => OpCode::RoxMem,
        0b011 => OpCode::RoMem,
        _ => return None,
    };
    is_memory_alterable(&address_mode(instruction)?)
        .then(|| operation(ShiftRotateMemOpcode::from_bits(instruction)))
}

fn decode_register(instruction: u16) -> OpCode {
    let operation = match instruction >> 3 & 0b11 {
        0b00 => OpCode::AsReg,
        0b01 => OpCode::LsReg,
        0b10 => OpCode::RoxReg,
        _ => OpCode::RoReg,
    };
    operation(ShiftRotateRegOpcode::from_bits(instruction))
}
