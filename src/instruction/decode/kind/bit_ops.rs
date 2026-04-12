use crate::instruction::{
    DynamicBitEaOpcode, ImmediateEaOpcode, MovePOpcode, OpCode, StaticBitEaOpcode, constants::*,
};

pub fn decode(instruction: u16) -> Option<OpCode> {
    match instruction {
        ORI_TO_CCR => Some(OpCode::OriToCcr),
        ORI_TO_SR => Some(OpCode::OriToSr),
        ANDI_TO_CCR => Some(OpCode::AndiToCcr),
        ANDI_TO_SR => Some(OpCode::AndiToSr),
        EORI_TO_CCR => Some(OpCode::EoriToCcr),
        EORI_TO_SR => Some(OpCode::EoriToSr),
        _ => {
            let static_bits = instruction >> 9 & 7;
            let static_flag_asserted = (instruction >> 8) & 1 == 1;
            let static_size = instruction >> 6 & 0b11;
            match (static_bits, static_flag_asserted, static_size) {
                (0b000, false, _) => Some(OpCode::Ori(ImmediateEaOpcode::from_bits(
                    (instruction & 0xFF) as u8,
                ))),
                (0b001, false, _) => Some(OpCode::Andi(ImmediateEaOpcode::from_bits(
                    (instruction & 0xFF) as u8,
                ))),
                (0b010, false, _) => Some(OpCode::Subi(ImmediateEaOpcode::from_bits(
                    (instruction & 0xFF) as u8,
                ))),
                (0b011, false, _) => Some(OpCode::Addi(ImmediateEaOpcode::from_bits(
                    (instruction & 0xFF) as u8,
                ))),
                (0b101, false, _) => Some(OpCode::Eori(ImmediateEaOpcode::from_bits(
                    (instruction & 0xFF) as u8,
                ))),
                (0b110, false, _) => Some(OpCode::Cmpi(ImmediateEaOpcode::from_bits(
                    (instruction & 0xFF) as u8,
                ))),
                (0b100, false, 0b00) => Some(OpCode::BtstStatic(StaticBitEaOpcode::from_bits(
                    (instruction & 0xFF) as u8,
                ))),
                (0b100, false, 0b01) => Some(OpCode::BchgStatic(StaticBitEaOpcode::from_bits(
                    (instruction & 0xFF) as u8,
                ))),
                (0b100, false, 0b10) => Some(OpCode::BclrStatic(StaticBitEaOpcode::from_bits(
                    (instruction & 0xFF) as u8,
                ))),
                (0b100, false, 0b11) => Some(OpCode::BsetStatic(StaticBitEaOpcode::from_bits(
                    (instruction & 0xFF) as u8,
                ))),
                (_, true, _) if (instruction >> 3) & 7 == 1 => {
                    Some(OpCode::MoveP(MovePOpcode::from_bits(instruction)))
                }
                (_, true, 0b00) => Some(OpCode::BtstDynamic(DynamicBitEaOpcode::from_bits(
                    instruction,
                ))),
                (_, true, 0b01) => Some(OpCode::BchgDynamic(DynamicBitEaOpcode::from_bits(
                    instruction,
                ))),
                (_, true, 0b10) => Some(OpCode::BclrDynamic(DynamicBitEaOpcode::from_bits(
                    instruction,
                ))),
                (_, true, 0b11) => Some(OpCode::BsetDynamic(DynamicBitEaOpcode::from_bits(
                    instruction,
                ))),
                _ => None,
            }
        }
    }
}
