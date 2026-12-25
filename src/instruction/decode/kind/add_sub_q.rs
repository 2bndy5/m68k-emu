use super::{address_mode, is_data_alterable, is_readable, size_bits};
use crate::instruction::{AddSubQuickOpcode, AddressMode, OpCode, SccDbccOpcode};

pub fn decode(instruction: u16) -> Option<OpCode> {
    let mode = address_mode(instruction)?;
    if size_bits(instruction) == 0b11 {
        let opcode = SccDbccOpcode::from_bits(instruction);
        if matches!(mode, AddressMode::AddressRegister(_)) {
            return Some(OpCode::Dbcc(opcode));
        }
        return is_data_alterable(&mode).then_some(OpCode::Scc(opcode));
    }
    if !mode.is_alterable() || !is_readable(instruction, &mode) {
        return None;
    }
    let opcode = AddSubQuickOpcode::from_bits(instruction);
    if opcode.is_sub() == 0 {
        Some(OpCode::Addq(opcode))
    } else {
        Some(OpCode::Subq(opcode))
    }
}
