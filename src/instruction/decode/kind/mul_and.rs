use super::{address_mode, is_memory_alterable, size_bits};
use crate::instruction::{
    AbcdSbcdOpcode, AddSubAndOrEorCmpOpcode, DivMulEaOpcode, ExgOpcode, OpCode,
    decode::is_magic_mask,
};

const ABCD_MASK: u16 = 0b1111_0001_1111_0000;
const ABCD_MAGIC: u16 = 0b1100_0001_0000_0000;

const EXG_MASK: u16 = 0b1111_0001_1111_1000;
const EXG_DATA_MAGIC: u16 = 0b1100_0001_0100_0000;
const EXG_ADDRESS_MAGIC: u16 = 0b1100_0001_0100_1000;
const EXG_MIXED_MAGIC: u16 = 0b1100_0001_1000_1000;

/// Selects MULS over MULU, and `Dn,<ea>` over `<ea>,Dn`.
const VARIANT: u16 = 0b0000_0001_0000_0000;

pub fn decode(instruction: u16) -> Option<OpCode> {
    let mode = address_mode(instruction)?;
    let variant = instruction & VARIANT != 0;
    if size_bits(instruction) == 0b11 {
        let opcode = DivMulEaOpcode::from_bits(instruction);
        return mode.is_data().then_some(if variant {
            OpCode::Muls(opcode)
        } else {
            OpCode::Mulu(opcode)
        });
    }
    if is_magic_mask(instruction, ABCD_MAGIC, ABCD_MASK) {
        return Some(OpCode::Abcd(AbcdSbcdOpcode::from_bits(instruction)));
    }
    if matches!(
        instruction & EXG_MASK,
        EXG_DATA_MAGIC | EXG_ADDRESS_MAGIC | EXG_MIXED_MAGIC
    ) {
        return Some(OpCode::Exg(ExgOpcode::from_bits(instruction)));
    }
    let valid = if variant {
        is_memory_alterable(&mode)
    } else {
        mode.is_data()
    };
    valid.then(|| OpCode::And(AddSubAndOrEorCmpOpcode::from_bits(instruction)))
}
