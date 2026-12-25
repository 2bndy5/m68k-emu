use super::{address_mode, is_magic_mask, is_memory_alterable, size_bits};
use crate::instruction::{
    AbcdSbcdOpcode, AddSubAndOrEorCmpOpcode, DivMulEaOpcode, ExgOpcode, OpCode,
};

const DECIMAL_MASK: u16 = 0b0000_0001_1111_0000;
const DECIMAL_MAGIC: u16 = 0b0000_0001_0000_0000;

const EXG_MASK: u16 = 0b0000_0001_1111_1000;
const EXG_DATA_MAGIC: u16 = 0b0000_0001_0100_0000;
const EXG_ADDRESS_MAGIC: u16 = 0b0000_0001_0100_1000;
const EXG_MIXED_MAGIC: u16 = 0b0000_0001_1000_1000;

/// Selects the signed form of `MUL` and `DIV`, and `Dn,<ea>` over `<ea>,Dn`.
const VARIANT: u16 = 0b0000_0001_0000_0000;

/// Decodes `AND`, `MULU`, `MULS`, `ABCD` and `EXG`.
pub fn decode_and(instruction: u16) -> Option<OpCode> {
    if matches!(
        instruction & EXG_MASK,
        EXG_DATA_MAGIC | EXG_ADDRESS_MAGIC | EXG_MIXED_MAGIC
    ) {
        return Some(OpCode::Exg(ExgOpcode::from_bits(instruction)));
    }
    decode(
        instruction,
        OpCode::And,
        OpCode::Mulu,
        OpCode::Muls,
        OpCode::Abcd,
    )
}

/// Decodes `OR`, `DIVU`, `DIVS` and `SBCD`.
pub fn decode_or(instruction: u16) -> Option<OpCode> {
    decode(
        instruction,
        OpCode::Or,
        OpCode::Divu,
        OpCode::Divs,
        OpCode::Sbcd,
    )
}

fn decode(
    instruction: u16,
    logic: fn(AddSubAndOrEorCmpOpcode) -> OpCode,
    unsigned: fn(DivMulEaOpcode) -> OpCode,
    signed: fn(DivMulEaOpcode) -> OpCode,
    decimal: fn(AbcdSbcdOpcode) -> OpCode,
) -> Option<OpCode> {
    let mode = address_mode(instruction)?;
    let is_variant = instruction & VARIANT != 0;
    if size_bits(instruction) == 0b11 {
        let operation = if is_variant { signed } else { unsigned };
        return mode
            .is_data()
            .then(|| operation(DivMulEaOpcode::from_bits(instruction)));
    }
    if is_magic_mask(instruction, DECIMAL_MAGIC, DECIMAL_MASK) {
        return Some(decimal(AbcdSbcdOpcode::from_bits(instruction)));
    }
    let valid = if is_variant {
        is_memory_alterable(&mode)
    } else {
        mode.is_data()
    };
    valid.then(|| logic(AddSubAndOrEorCmpOpcode::from_bits(instruction)))
}
