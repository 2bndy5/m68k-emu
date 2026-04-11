use super::is_magic_mask;
use crate::instruction::{
    AddressOpCode, EffectiveAddress, ExtOpcode, LeaChkOpcode, MoveMOpcode, MoveToFromReg,
    MoveUspOpcode, OpCode, SingleEaSizeOpcode, constants::*,
};

const TRAP_MAGIC: u16 = 0b0100_1110_0100_0000;
const MOVE_TRAP_MASK: u16 = 0b1111_1111_1111_0000;
const MOVE_USP_MAGIC: u16 = 0b0100_1110_0110_0000;

const LINK_MASK: u16 = 0b1111_1111_1111_1000;
const LINK_MAGIC: u16 = 0b0100_1110_0101_0000;
const UNLINK_MAGIC: u16 = 0b0100_1110_0101_1000;
const SWAP_MAGIC: u16 = 0b0100_1000_0100_0000;

const EXT_MASK: u16 = 0b1111_1111_1011_1000;
const EXT_MAGIC: u16 = 0b0100_1000_1000_0000;

const JSR_JMP_MASK: u16 = 0b1111_1111_1100_0000;
const JSR_MAGIC: u16 = 0b0100_1110_1000_0000;
const JMP_MAGIC: u16 = 0b0100_1110_1100_0000;

const MOVE_X_MASK: u16 = 0b1111_1111_1100_0000;
const MOVE_FROM_SR_MAGIC: u16 = 0b0100_0000_1100_0000;
const MOVE_TO_CCR_MAGIC: u16 = 0b0100_0100_1100_0000;
const MOVE_TO_SR_MAGIC: u16 = 0b0100_0110_1100_0000;
const TAS_MAGIC: u16 = 0b0100_1010_1100_0000;
const NBCD_MAGIC: u16 = 0b0100_1000_0000_0000;
const PEA_MAGIC: u16 = 0b0100_1000_0100_0000;

const MOVE_M_MASK: u16 = 0b1111_1011_1000_0000;
const MOVE_M_MAGIC: u16 = 0b0100_1000_1000_0000;

const UNARY_MASK: u8 = 0xFF;
const NEGX_MAGIC: u8 = 0b0100_0000;
const CLR_MAGIC: u8 = 0b0100_0010;
const NEG_MAGIC: u8 = 0b0100_0100;
const NOT_MAGIC: u8 = 0b0100_0110;
const TST_MAGIC: u8 = 0b0100_1010;

/// Decodes instructions that start with 0b0100___.
pub fn decode(instruction: u16) -> Option<OpCode> {
    match instruction {
        ILLEGAL => Some(OpCode::Illegal),
        RESET => Some(OpCode::Reset),
        NOP => Some(OpCode::Nop),
        STOP => Some(OpCode::Stop),
        RTE => Some(OpCode::Rte),
        RTS => Some(OpCode::Rts),
        TRAPV => Some(OpCode::Trapv),
        RTR => Some(OpCode::Rtr),
        _ if is_magic_mask(instruction, TRAP_MAGIC, MOVE_TRAP_MASK) => {
            Some(OpCode::Trap((instruction & 0xF) as u8))
        }
        _ if is_magic_mask(instruction, LINK_MAGIC, LINK_MASK) => {
            Some(OpCode::Link(AddressOpCode::from_bits(instruction as u8)))
        }
        _ if is_magic_mask(instruction, UNLINK_MAGIC, LINK_MASK) => {
            Some(OpCode::Unlink(AddressOpCode::from_bits(instruction as u8)))
        }
        _ if is_magic_mask(instruction, SWAP_MAGIC, LINK_MASK) => {
            Some(OpCode::Swap(AddressOpCode::from_bits(instruction as u8)))
        }
        _ if is_magic_mask(instruction, MOVE_USP_MAGIC, MOVE_TRAP_MASK) => {
            Some(OpCode::MoveUsp(MoveUspOpcode::from_bits(instruction as u8)))
        }
        _ if is_magic_mask(instruction, JSR_MAGIC, JSR_JMP_MASK) => {
            Some(OpCode::Jsr(EffectiveAddress::from_bits(instruction as u8)))
        }
        _ if is_magic_mask(instruction, JMP_MAGIC, JSR_JMP_MASK) => {
            Some(OpCode::Jmp(EffectiveAddress::from_bits(instruction as u8)))
        }
        _ if is_magic_mask(instruction, MOVE_FROM_SR_MAGIC, MOVE_X_MASK) => {
            Some(OpCode::MoveFromSr(MoveToFromReg::from_bits(instruction)))
        }
        _ if is_magic_mask(instruction, MOVE_TO_CCR_MAGIC, MOVE_X_MASK) => {
            Some(OpCode::MoveToCcr(MoveToFromReg::from_bits(instruction)))
        }
        _ if is_magic_mask(instruction, MOVE_TO_SR_MAGIC, MOVE_X_MASK) => {
            Some(OpCode::MoveToSr(MoveToFromReg::from_bits(instruction)))
        }
        _ if is_magic_mask(instruction, EXT_MAGIC, EXT_MASK) => {
            Some(OpCode::Ext(ExtOpcode::from_bits(instruction as u8)))
        }
        _ if is_magic_mask(instruction, TAS_MAGIC, MOVE_X_MASK) => {
            Some(OpCode::Tas(EffectiveAddress::from_bits(instruction as u8)))
        }
        _ if is_magic_mask(instruction, NBCD_MAGIC, MOVE_X_MASK) => {
            Some(OpCode::Nbcd(EffectiveAddress::from_bits(instruction as u8)))
        }
        _ if is_magic_mask(instruction, PEA_MAGIC, MOVE_X_MASK) => {
            Some(OpCode::Pea(EffectiveAddress::from_bits(instruction as u8)))
        }
        _ if is_magic_mask(instruction, MOVE_M_MAGIC, MOVE_M_MASK) => {
            Some(OpCode::MoveM(MoveMOpcode::from_bits(instruction)))
        }
        _ => {
            let high_byte = (instruction >> 8) as u8;
            if is_magic_mask(high_byte, NEGX_MAGIC, UNARY_MASK) {
                return Some(OpCode::Negx(SingleEaSizeOpcode::from_bits(
                    instruction as u8,
                )));
            }
            if is_magic_mask(high_byte, CLR_MAGIC, UNARY_MASK) {
                return Some(OpCode::Clr(SingleEaSizeOpcode::from_bits(
                    instruction as u8,
                )));
            }
            if is_magic_mask(high_byte, NEG_MAGIC, UNARY_MASK) {
                return Some(OpCode::Neg(SingleEaSizeOpcode::from_bits(
                    instruction as u8,
                )));
            }
            if is_magic_mask(high_byte, NOT_MAGIC, UNARY_MASK) {
                return Some(OpCode::Not(SingleEaSizeOpcode::from_bits(
                    instruction as u8,
                )));
            }
            if is_magic_mask(high_byte, TST_MAGIC, UNARY_MASK) {
                return Some(OpCode::Tst(SingleEaSizeOpcode::from_bits(
                    instruction as u8,
                )));
            }

            let bits_6_9 = (instruction >> 6) as u8 & 0b111;
            match bits_6_9 {
                0b111 => Some(OpCode::Lea(LeaChkOpcode::from_bits(instruction))),
                0b110 => Some(OpCode::Chk(LeaChkOpcode::from_bits(instruction))),
                _ => None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::panic)]
    use super::decode;
    use crate::instruction::{AddressMode, MoveDirection, OpCode, Size};

    #[test]
    fn decodes_movem_l_mem_to_reg_indirect_a0() {
        let instruction = 0x4CD0;
        let decoded = decode(instruction);

        let Some(OpCode::MoveM(opcode)) = decoded else {
            panic!("expected MOVEM decode for 0x{instruction:04X}");
        };

        assert_eq!(opcode.direction(), MoveDirection::MemoryToRegister);
        assert_eq!(opcode.size(), Size::Long);
        assert_eq!(opcode.ea().address_mode(), Some(AddressMode::Address(0)));
    }

    #[test]
    fn decodes_movem_l_reg_to_mem_indirect_a0() {
        let instruction = 0x48D0;
        let decoded = decode(instruction);

        let Some(OpCode::MoveM(opcode)) = decoded else {
            panic!("expected MOVEM decode for 0x{instruction:04X}");
        };

        assert_eq!(opcode.direction(), MoveDirection::RegisterToMemory);
        assert_eq!(opcode.size(), Size::Long);
        assert_eq!(opcode.ea().address_mode(), Some(AddressMode::Address(0)));
    }
}
