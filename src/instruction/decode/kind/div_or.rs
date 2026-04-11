use crate::instruction::{AbcdSbcdOpcode, AddSubAndOrEorCmpOpcode, DivMulEaOpcode, OpCode};

pub fn decode(instruction: u16) -> Option<OpCode> {
    let fixed_bits = (instruction >> 6) & 7;
    match fixed_bits {
        0b011 => Some(OpCode::Divu(DivMulEaOpcode::from_bits(instruction))),
        0b111 => Some(OpCode::Divs(DivMulEaOpcode::from_bits(instruction))),
        _ if (instruction >> 4) & 0b11111 == 0b10000 => {
            Some(OpCode::Sbcd(AbcdSbcdOpcode::from_bits(instruction)))
        }
        _ => Some(OpCode::Or(AddSubAndOrEorCmpOpcode::from_bits(instruction))),
    }
}
