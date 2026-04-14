use super::{
    OpCode,
    OpCodeKind::{self, *},
};
mod kind;
use kind::*;

/// Decode a 16 bit (big-endian) instruction into an [`OpCode`].
///
/// Returns [`None`] if the instruction is invalid or not supported by this emulator.
pub fn decode_instruction(instruction: u16) -> Option<OpCode> {
    let op_code_kind = OpCodeKind::from_u8((instruction >> 12) as u8)?;

    match op_code_kind {
        BitOps => bit_ops::decode(instruction),
        MoveByte | MoveLong | MoveWord => move_::decode(instruction),
        Misc => misc::decode(instruction),
        AddSubQ => add_sub_q::decode(instruction),
        Branch => branch::decode(instruction),
        MoveQ => move_q::decode(instruction),
        DivOr => div_or::decode(instruction),
        Sub => sub::decode(instruction),
        ALine => Some(OpCode::LineA),
        CmpEor => cmp_eor::decode(instruction),
        MulAnd => mul_and::decode(instruction),
        Add => add::decode(instruction),
        Shift => shift::decode(instruction),
        Cpu32CoProcIo => line_f::decode(instruction),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    extern crate std;
    use std::println;

    #[test]
    fn test_decode() {
        let instruction = 0x46FC; // Example instruction
        let decoded = decode_instruction(instruction);
        assert!(decoded.is_some());
        // Further assertions can be made based on the expected decoded instruction
        println!("Decoded instruction: {:?}", decoded.unwrap());
    }
}
