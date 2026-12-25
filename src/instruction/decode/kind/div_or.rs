use super::{address_mode, is_memory_alterable, size_bits};
use crate::instruction::{
    AbcdSbcdOpcode, AddSubAndOrEorCmpOpcode, DivMulEaOpcode, OpCode, decode::is_magic_mask,
};

const SBCD_MASK: u16 = 0b1111_0001_1111_0000;
const SBCD_MAGIC: u16 = 0b1000_0001_0000_0000;
/// Selects DIVS over DIVU, and `Dn,<ea>` over `<ea>,Dn`.
const VARIANT: u16 = 0b0000_0001_0000_0000;

pub fn decode(instruction: u16) -> Option<OpCode> {
    let mode = address_mode(instruction)?;
    let variant = instruction & VARIANT != 0;
    if size_bits(instruction) == 0b11 {
        let opcode = DivMulEaOpcode::from_bits(instruction);
        return mode.is_data().then_some(if variant {
            OpCode::Divs(opcode)
        } else {
            OpCode::Divu(opcode)
        });
    }
    if is_magic_mask(instruction, SBCD_MAGIC, SBCD_MASK) {
        return Some(OpCode::Sbcd(AbcdSbcdOpcode::from_bits(instruction)));
    }
    let valid = if variant {
        is_memory_alterable(&mode)
    } else {
        mode.is_data()
    };
    valid.then(|| OpCode::Or(AddSubAndOrEorCmpOpcode::from_bits(instruction)))
}
