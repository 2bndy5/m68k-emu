use super::{address_mode, is_data_alterable};
use crate::instruction::{AddressMode, EffectiveAddress, MoveAOpcode, MoveOpcode, OpCode, Size};

pub fn decode(instruction: u16) -> Option<OpCode> {
    let opcode = MoveOpcode::from_bits(instruction);
    let source = address_mode(instruction)?;
    let destination = EffectiveAddress::new()
        .with_mode(opcode.dst_mode())
        .with_reg(opcode.dst_reg())
        .address_mode()
        .ok()?;
    let is_byte = opcode.size() == Size::Byte;
    if is_byte && !source.is_data() {
        return None;
    }
    if matches!(destination, AddressMode::AddressRegister(_)) {
        return (!is_byte).then(|| OpCode::MoveA(MoveAOpcode::from_bits(instruction)));
    }
    is_data_alterable(&destination).then_some(OpCode::Move(opcode))
}
