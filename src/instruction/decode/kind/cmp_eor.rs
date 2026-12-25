use super::{address_mode, is_data_alterable, is_readable, size_bits};
use crate::instruction::{
    AddSubAndOrEorCmpOpcode, AddaSubaCmpaOpcode, AddressMode, CmpMOpCode, OpCode,
};

const EOR: u16 = 0b0000_0001_0000_0000;

pub fn decode(instruction: u16) -> Option<OpCode> {
    let mode = address_mode(instruction)?;
    if size_bits(instruction) == 0b11 {
        return Some(OpCode::Cmpa(AddaSubaCmpaOpcode::from_bits(instruction)));
    }
    let opcode = AddSubAndOrEorCmpOpcode::from_bits(instruction);
    if instruction & EOR == 0 {
        is_readable(instruction, &mode).then_some(OpCode::Cmp(opcode))
    } else if matches!(mode, AddressMode::AddressRegister(_)) {
        Some(OpCode::CmpM(CmpMOpCode::from_bits(instruction)))
    } else {
        is_data_alterable(&mode).then_some(OpCode::Eor(opcode))
    }
}
