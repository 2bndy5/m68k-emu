use super::{address_mode, is_data_alterable, is_magic_mask, size_bits};
use crate::instruction::{
    AddressMode, AddressOpCode, EffectiveAddress, ExtOpcode, LeaChkOpcode, MoveDirection,
    MoveMOpcode, MoveToFromReg, MoveUspOpcode, OpCode, SingleEaSizeOpcode, constants::*,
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

/// Covers opcodes whose only field is an effective address.
const ADDRESS_ONLY_MASK: u16 = 0b1111_1111_1100_0000;
const JSR_MAGIC: u16 = 0b0100_1110_1000_0000;
const JMP_MAGIC: u16 = 0b0100_1110_1100_0000;

const MOVE_FROM_SR_MAGIC: u16 = 0b0100_0000_1100_0000;
const MOVE_TO_CCR_MAGIC: u16 = 0b0100_0100_1100_0000;
const MOVE_TO_SR_MAGIC: u16 = 0b0100_0110_1100_0000;
const TAS_MAGIC: u16 = 0b0100_1010_1100_0000;
const NBCD_MAGIC: u16 = 0b0100_1000_0000_0000;
const PEA_MAGIC: u16 = 0b0100_1000_0100_0000;

const LEA_CHK_MASK: u16 = 0b1111_0001_1100_0000;
const LEA_MAGIC: u16 = 0b0100_0001_1100_0000;
const CHK_MAGIC: u16 = 0b0100_0001_1000_0000;

const MOVE_M_MASK: u16 = 0b1111_1011_1000_0000;
const MOVE_M_MAGIC: u16 = 0b0100_1000_1000_0000;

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
        _ if is_magic_mask(instruction, EXT_MAGIC, EXT_MASK) => {
            Some(OpCode::Ext(ExtOpcode::from_bits(instruction as u8)))
        }
        _ => decode_with_address(instruction),
    }
}

fn decode_with_address(instruction: u16) -> Option<OpCode> {
    let ea = EffectiveAddress::from_bits(instruction as u8);
    let mode = address_mode(instruction)?;
    let opcode_and_validity = match instruction & ADDRESS_ONLY_MASK {
        JSR_MAGIC => (OpCode::Jsr(ea), mode.is_control()),
        JMP_MAGIC => (OpCode::Jmp(ea), mode.is_control()),
        PEA_MAGIC => (OpCode::Pea(ea), mode.is_control()),
        TAS_MAGIC => (OpCode::Tas(ea), is_data_alterable(&mode)),
        NBCD_MAGIC => (OpCode::Nbcd(ea), is_data_alterable(&mode)),
        MOVE_FROM_SR_MAGIC => (
            OpCode::MoveFromSr(MoveToFromReg::from_bits(instruction)),
            is_data_alterable(&mode),
        ),
        MOVE_TO_CCR_MAGIC => (
            OpCode::MoveToCcr(MoveToFromReg::from_bits(instruction)),
            mode.is_data(),
        ),
        MOVE_TO_SR_MAGIC => (
            OpCode::MoveToSr(MoveToFromReg::from_bits(instruction)),
            mode.is_data(),
        ),
        _ if is_magic_mask(instruction, MOVE_M_MAGIC, MOVE_M_MASK) => {
            let opcode = MoveMOpcode::from_bits(instruction);
            let valid = match opcode.direction() {
                MoveDirection::RegisterToMemory => {
                    mode.is_control() && mode.is_alterable()
                        || matches!(mode, AddressMode::AddressWithPreDecrement(_))
                }
                MoveDirection::MemoryToRegister => {
                    mode.is_control() || matches!(mode, AddressMode::AddressWithPostIncrement(_))
                }
            };
            (OpCode::MoveM(opcode), valid)
        }
        _ if is_magic_mask(instruction, LEA_MAGIC, LEA_CHK_MASK) => (
            OpCode::Lea(LeaChkOpcode::from_bits(instruction)),
            mode.is_control(),
        ),
        _ if is_magic_mask(instruction, CHK_MAGIC, LEA_CHK_MASK) => (
            OpCode::Chk(LeaChkOpcode::from_bits(instruction)),
            mode.is_data(),
        ),
        _ => return decode_unary(instruction).filter(|_| is_data_alterable(&mode)),
    };
    let (opcode, valid) = opcode_and_validity;
    valid.then_some(opcode)
}

fn decode_unary(instruction: u16) -> Option<OpCode> {
    if size_bits(instruction) == 0b11 {
        return None;
    }
    let opcode = SingleEaSizeOpcode::from_bits(instruction as u8);
    match (instruction >> 8) as u8 {
        NEGX_MAGIC => Some(OpCode::Negx(opcode)),
        CLR_MAGIC => Some(OpCode::Clr(opcode)),
        NEG_MAGIC => Some(OpCode::Neg(opcode)),
        NOT_MAGIC => Some(OpCode::Not(opcode)),
        TST_MAGIC => Some(OpCode::Tst(opcode)),
        _ => None,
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
