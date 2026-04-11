use crate::instruction::{AddSubAndOrEorCmpOpcode, AddaSubaCmpaOpcode, CmpMOpCode, OpCode};

pub fn decode(instruction: u16) -> Option<OpCode> {
    let op_mode = (instruction >> 6) & 0b111;
    match op_mode {
        0b000..=0b010 => Some(OpCode::Cmp(AddSubAndOrEorCmpOpcode::from_bits(instruction))),
        0b011 | 0b111 => Some(OpCode::Cmpa(AddaSubaCmpaOpcode::from_bits(instruction))),
        0b100..=0b110 if ((instruction >> 3) & 0b111) == 0b001 => {
            Some(OpCode::CmpM(CmpMOpCode::from_bits(instruction)))
        }
        0b100..=0b110 => Some(OpCode::Eor(AddSubAndOrEorCmpOpcode::from_bits(instruction))),
        _ => None,
    }
}
