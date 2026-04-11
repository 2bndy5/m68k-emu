use crate::instruction::{AddSubQuickOpcode, OpCode, SccDbccOpcode};

pub fn decode(instruction: u16) -> Option<OpCode> {
    let conditional_fixed_bits = (instruction >> 6) & 0b11 == 0b11;
    if conditional_fixed_bits {
        let conditional_fixed_mode = (instruction >> 3) & 0b111 == 0b001;
        if conditional_fixed_mode {
            return Some(OpCode::Dbcc(SccDbccOpcode::from_bits(instruction)));
        }
        return Some(OpCode::Scc(SccDbccOpcode::from_bits(instruction)));
    }
    let data_mode = ((instruction >> 6) & 1) == 0;
    if data_mode {
        return Some(OpCode::Subq(AddSubQuickOpcode::from_bits(instruction)));
    }
    Some(OpCode::Addq(AddSubQuickOpcode::from_bits(instruction)))
}
