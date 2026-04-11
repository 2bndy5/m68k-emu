use crate::instruction::{OpCode, ShiftRotateMemOpcode, ShiftRotateRegOpcode};

pub fn decode(instruction: u16) -> Option<OpCode> {
    const MEMORY_FORM_SIZE_MASK: u8 = 0b11;
    let size_field = (instruction >> 6) as u8 & MEMORY_FORM_SIZE_MASK;

    if size_field == MEMORY_FORM_SIZE_MASK {
        decode_memory_group(
            (instruction >> 9) as u8 & MEMORY_FORM_SIZE_MASK,
            instruction,
        )
    } else {
        decode_register_group(
            (instruction >> 3) as u8 & MEMORY_FORM_SIZE_MASK,
            instruction,
        )
    }
}

fn decode_memory_group(group: u8, instruction: u16) -> Option<OpCode> {
    match group {
        0b00 => Some(OpCode::AsMem(ShiftRotateMemOpcode::from_bits(instruction))),
        0b01 => Some(OpCode::LsMem(ShiftRotateMemOpcode::from_bits(instruction))),
        0b10 => Some(OpCode::RoxMem(ShiftRotateMemOpcode::from_bits(instruction))),
        0b11 => Some(OpCode::RoMem(ShiftRotateMemOpcode::from_bits(instruction))),
        _ => None,
    }
}

fn decode_register_group(group: u8, instruction: u16) -> Option<OpCode> {
    match group {
        0b00 => Some(OpCode::AsReg(ShiftRotateRegOpcode::from_bits(instruction))),
        0b01 => Some(OpCode::LsReg(ShiftRotateRegOpcode::from_bits(instruction))),
        0b10 => Some(OpCode::RoxReg(ShiftRotateRegOpcode::from_bits(instruction))),
        0b11 => Some(OpCode::RoReg(ShiftRotateRegOpcode::from_bits(instruction))),
        _ => None,
    }
}
