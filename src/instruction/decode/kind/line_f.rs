use crate::{
    OpCode,
    instruction::{EffectiveAddress, PflushOpcode, PtestOpcode, decode::is_magic_mask},
};

const BGND: u16 = 0b0100_1010_1111_1010;

const PTEST_MASK: u16 = 0b1111_1111_1101_1000;
const PTEST_MAGIC: u16 = 0b1111_0101_0100_1000;

const P_OP_MASK: u16 = 0b1111_1111_1100_0000;
const PSAVE_MAGIC: u16 = 0b1111_0001_0000_0000;
const PRESTORE_MAGIC: u16 = 0b1111_0001_0100_0000;
const PFLUSH_MAGIC: u16 = 0b1111_0101_0000_0000;

pub fn decode(instruction: u16) -> Option<OpCode> {
    match instruction {
        BGND => Some(OpCode::Bgnd),
        _ if is_magic_mask(instruction, PTEST_MAGIC, PTEST_MASK) => {
            Some(OpCode::Ptest(PtestOpcode::from_bits(instruction)))
        }
        _ if is_magic_mask(instruction, PSAVE_MAGIC, P_OP_MASK) => Some(OpCode::Psave(
            EffectiveAddress::from_bits(instruction as u8),
        )),
        _ if is_magic_mask(instruction, PRESTORE_MAGIC, P_OP_MASK) => Some(OpCode::Prestore(
            EffectiveAddress::from_bits(instruction as u8),
        )),
        _ if is_magic_mask(instruction, PFLUSH_MAGIC, P_OP_MASK) => {
            Some(OpCode::Pflush(PflushOpcode::from_bits(instruction as u8)))
        }
        _ => Some(OpCode::NeedsLineFParams(instruction)),
    }
}
