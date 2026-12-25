use super::{address_mode, is_data_alterable, size_bits};
use crate::instruction::{
    AddressMode, DynamicBitEaOpcode, ImmediateEaOpcode, MovePOpcode, OpCode, StaticBitEaOpcode,
    constants::*,
};

const DYNAMIC: u16 = 0b0000_0001_0000_0000;

pub fn decode(instruction: u16) -> Option<OpCode> {
    match instruction {
        ORI_TO_CCR => return Some(OpCode::OriToCcr),
        ORI_TO_SR => return Some(OpCode::OriToSr),
        ANDI_TO_CCR => return Some(OpCode::AndiToCcr),
        ANDI_TO_SR => return Some(OpCode::AndiToSr),
        EORI_TO_CCR => return Some(OpCode::EoriToCcr),
        EORI_TO_SR => return Some(OpCode::EoriToSr),
        _ => {}
    }
    let mode = address_mode(instruction)?;
    if instruction & DYNAMIC != 0 {
        return decode_dynamic_bit(instruction, &mode);
    }

    let operation = (instruction >> 9) & 7;
    if operation == 0b100 {
        return decode_static_bit(instruction, &mode);
    }
    if size_bits(instruction) == 0b11 || !is_data_alterable(&mode) {
        return None;
    }
    let opcode = ImmediateEaOpcode::from_bits(instruction as u8);
    match operation {
        0b000 => Some(OpCode::Ori(opcode)),
        0b001 => Some(OpCode::Andi(opcode)),
        0b010 => Some(OpCode::Subi(opcode)),
        0b011 => Some(OpCode::Addi(opcode)),
        0b101 => Some(OpCode::Eori(opcode)),
        0b110 => Some(OpCode::Cmpi(opcode)),
        _ => None,
    }
}

fn decode_static_bit(instruction: u16, mode: &AddressMode) -> Option<OpCode> {
    let opcode = StaticBitEaOpcode::from_bits(instruction as u8);
    match opcode.bit_op() {
        0b00 => (mode.is_data() && *mode != AddressMode::Immediate)
            .then_some(OpCode::BtstStatic(opcode)),
        _ if !is_data_alterable(mode) => None,
        0b01 => Some(OpCode::BchgStatic(opcode)),
        0b10 => Some(OpCode::BclrStatic(opcode)),
        _ => Some(OpCode::BsetStatic(opcode)),
    }
}

fn decode_dynamic_bit(instruction: u16, mode: &AddressMode) -> Option<OpCode> {
    if matches!(mode, AddressMode::AddressRegister(_)) {
        return Some(OpCode::MoveP(MovePOpcode::from_bits(instruction)));
    }
    let opcode = DynamicBitEaOpcode::from_bits(instruction);
    match opcode.bit_op() {
        0b00 => Some(OpCode::BtstDynamic(opcode)),
        _ if !is_data_alterable(mode) => None,
        0b01 => Some(OpCode::BchgDynamic(opcode)),
        0b10 => Some(OpCode::BclrDynamic(opcode)),
        _ => Some(OpCode::BsetDynamic(opcode)),
    }
}
