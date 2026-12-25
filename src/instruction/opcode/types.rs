use super::params::Size;
use crate::instruction::{
    EffectiveAddress,
    opcode::params::{
        ArithmeticExtendMode, Condition, MoveDirection, OperationOrder, RotateDirection, RotateMode,
    },
};
use bitfield_struct::bitfield;

/// The second word of `PTEST`.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct PtestOpcode {
    #[bits(10)]
    _op_prefix: u16,
    pub is_read: bool,
    #[bits(2)]
    _unused: u8,
    #[bits(3)]
    pub reg: u8,
}

/// The second word of `PFLUSH`.
#[bitfield(u8, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct PflushOpcode {
    #[bits(2)]
    _unused: u8,
    #[bits(3)]
    pub op_mode: u16,
    #[bits(3)]
    pub reg: u8,
}

/// `MOVE` between an operand and SR or CCR.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct MoveToFromReg {
    #[bits(10)]
    pub op_prefix: u16,
    #[bits(6)]
    pub ea: EffectiveAddress,
}

/// The low byte of an instruction with immediate data.
#[bitfield(u8, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct ImmediateEaOpcode {
    #[bits(2, from = Size::about_operand, into = Size::operand_bits)]
    pub size: Size,
    #[bits(6)]
    pub ea: EffectiveAddress,
}

/// A bit instruction that takes the bit number from a register.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct DynamicBitEaOpcode {
    #[bits(4)]
    pub op_prefix: u8,
    #[bits(3)]
    pub data_reg: u8,
    _static_flag: bool,
    #[bits(2)]
    pub bit_op: u8,
    #[bits(6)]
    pub ea: EffectiveAddress,
}

/// The low byte of a bit instruction with a constant bit number.
#[bitfield(u8, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct StaticBitEaOpcode {
    #[bits(2)]
    pub bit_op: u8,
    #[bits(6)]
    pub ea: EffectiveAddress,
}

/// `MOVE`.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct MoveOpcode {
    #[bits(2)]
    _unused: u8,
    #[bits(2, from = Size::about_operation, into = Size::operation_bits)]
    pub size: Size,
    #[bits(3)]
    pub dst_reg: u8,
    #[bits(3)]
    pub dst_mode: u8,
    #[bits(6)]
    pub ea: EffectiveAddress,
}

/// `MOVEA`.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct MoveAOpcode {
    #[bits(2)]
    _unused: u8,
    #[bits(2, from = Size::about_operation, into = Size::operation_bits)]
    pub size: Size,
    #[bits(3)]
    pub addr_reg: u8,
    #[bits(3)]
    pub op_mode: u8,
    #[bits(6)]
    pub ea: EffectiveAddress,
}

/// `MOVEP`.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct MovePOpcode {
    #[bits(4)]
    _unused: u8,
    #[bits(3)]
    pub data_reg: u8,
    /// Opcode marker bit — always 1 for MOVEP.
    _fixed: bool,
    /// Transfer direction: 0 = memory-to-register (er), 1 = register-to-memory (re).
    #[bits(1, from = MoveDirection::from_flag_inverted, into = MoveDirection::as_flag_inverted)]
    pub direction: MoveDirection,
    /// Operand size: 0 = Word (16-bit), 1 = Long (32-bit).
    #[bits(1, from = Size::from_flag, into = Size::as_flag)]
    pub size: Size,
    /// Address-mode field — always 0b001 (address-register indirect with displacement).
    #[bits(3)]
    _addr_mode: u8,
    /// Address register (An).
    #[bits(3)]
    pub addr_reg: u8,
}

/// `MOVEM`.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct MoveMOpcode {
    #[bits(5)]
    _unused: u8,
    #[bits(1, from = MoveDirection::from_flag, into = MoveDirection::as_flag)]
    pub direction: MoveDirection,
    #[bits(3)]
    _fixed: u8,
    #[bits(1, from = Size::from_flag, into = Size::as_flag)]
    pub size: Size,
    #[bits(6)]
    pub ea: EffectiveAddress,
}

/// The low byte of `MOVE USP`.
#[bitfield(u8, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct MoveUspOpcode {
    #[bits(4)]
    _unused: u8,
    #[bits(1, from = MoveDirection::from_flag, into = MoveDirection::as_flag)]
    pub direction: MoveDirection,
    #[bits(3)]
    pub reg: u8,
}

/// The low byte of `LINK`, `UNLK` and `SWAP`.
#[bitfield(u8, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct AddressOpCode {
    #[bits(5)]
    _unused: u8,
    #[bits(3)]
    pub reg: u8,
}

/// `MOVE SR,<ea>`.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct MoveSrEaOpcode {
    #[bits(10)]
    pub op_prefix: u16,
    #[bits(6)]
    pub ea: EffectiveAddress,
}

/// `MOVE <ea>,SR`.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct MoveEaSrOpcode {
    #[bits(10)]
    pub op_prefix: u16,
    #[bits(6)]
    pub ea: EffectiveAddress,
}

/// The low byte of an instruction with one operand and a size.
#[bitfield(u8, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct SingleEaSizeOpcode {
    #[bits(2, from = Size::about_operand, into = Size::operand_bits)]
    pub size: Size,
    #[bits(6)]
    pub ea: EffectiveAddress,
}

/// The low byte of `EXT`.
#[bitfield(u8, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct ExtOpcode {
    _unused: bool,
    #[bits(1, from = Size::from_flag, into = Size::as_flag)]
    pub size: Size,
    #[bits(3)]
    _unused_mode: u8,
    #[bits(3)]
    pub reg: u8,
}

/// The low byte of `TRAP`.
#[bitfield(u8, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct TrapOpcode {
    #[bits(4)]
    _unused: u8,
    #[bits(4)]
    pub vector: u8,
}

/// `MOVEQ`.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct MoveQOpcode {
    #[bits(4)]
    _unused: u8,
    #[bits(3)]
    pub dst_reg: u8,
    _unused_flag: bool,
    pub data: u8,
}

/// `LEA` and `CHK`.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct LeaChkOpcode {
    #[bits(4)]
    pub op_prefix: u8,
    #[bits(3)]
    pub reg: u8,
    #[bits(2, from = Size::about_operation, into = Size::operation_bits)]
    pub size: Size,
    pub _fixed_bit: bool,
    #[bits(6)]
    pub ea: EffectiveAddress,
}

/// `ADDQ` and `SUBQ`.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct AddSubQuickOpcode {
    #[bits(4)]
    pub op_prefix: u8,
    #[bits(3)]
    pub data: u8,
    #[bits(1)]
    pub is_sub: u8,
    #[bits(2, from = Size::about_operand, into = Size::operand_bits)]
    pub size: Size,
    #[bits(6)]
    pub ea: EffectiveAddress,
}

/// `Scc` and `DBcc`.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct SccDbccOpcode {
    #[bits(4)]
    _unused: u8,
    #[bits(4, from = Condition::from_u8, into = Condition::as_u8)]
    pub condition: Condition,
    #[bits(2)]
    _fixed_bits: u8,
    #[bits(6)]
    pub ea: EffectiveAddress,
}

/// `BRA`, `BSR` and `Bcc`.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct BranchOpcode {
    #[bits(4)]
    _unused: u8,
    #[bits(4, from = Condition::from_u8, into = Condition::as_u8)]
    pub condition: Condition,
    #[bits(8)]
    pub displacement: u8,
}

/// `MOVEQ`, with all bits as fields.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct MoveqOpcode {
    #[bits(4)]
    _unused: u8,
    #[bits(3)]
    pub data_reg: u8,
    #[bits(1)]
    pub op_fixed: u8,
    #[bits(8)]
    pub immediate: u8,
}

/// `DIVU`, `DIVS`, `MULU` and `MULS`.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct DivMulEaOpcode {
    #[bits(4)]
    _unused: u8,
    #[bits(3)]
    pub data_reg: u8,
    #[bits(3)]
    pub op_mode: u8,
    #[bits(6)]
    pub ea: EffectiveAddress,
}

/// Arithmetic and logic between an operand and a data register.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct AddSubAndOrEorCmpOpcode {
    #[bits(4)]
    _unused: u8,
    #[bits(3)]
    pub data_reg: u8,
    #[bits(1, from = OperationOrder::from_flag, into = OperationOrder::as_flag)]
    pub direction: OperationOrder,
    #[bits(2, from = Size::about_operand, into = Size::operand_bits)]
    pub size: Size,
    #[bits(6)]
    pub ea: EffectiveAddress,
}

/// `CMPM`.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct CmpMOpCode {
    #[bits(4)]
    _unused: u8,
    #[bits(3)]
    pub reg_other: u8,
    _fixed_flag: bool,
    #[bits(2, from = Size::about_operand, into = Size::operand_bits)]
    pub size: Size,
    #[bits(6)]
    pub ea: EffectiveAddress,
}

/// `ADDA`, `SUBA` and `CMPA`.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct AddaSubaCmpaOpcode {
    #[bits(4)]
    _unused: u8,
    #[bits(3)]
    pub addr_reg: u8,
    /// true if it is a long, false if it is a word
    #[bits(1, from = Size::from_flag, into = Size::as_flag)]
    pub size: Size,
    #[bits(2)]
    _fixed_bits: u8,
    #[bits(6)]
    pub ea: EffectiveAddress,
}

/// `ADDX` and `SUBX`.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct AddxSubxOpcode {
    #[bits(4)]
    _unused: u8,
    #[bits(3)]
    pub dst_reg: u8,
    _fixed_bit: bool,
    #[bits(2, from = Size::about_operand, into = Size::operand_bits)]
    pub size: Size,
    #[bits(2)]
    _fixed_bits: u8,
    #[bits(1, from = ArithmeticExtendMode::from_flag, into = ArithmeticExtendMode::as_flag)]
    pub mode: ArithmeticExtendMode,
    #[bits(3)]
    pub src_reg: u8,
}

/// `ABCD` and `SBCD`.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct AbcdSbcdOpcode {
    #[bits(4)]
    _unused: u8,
    #[bits(3)]
    pub dst_reg: u8,
    #[bits(5)]
    _fixed_bits: u8,
    #[bits(1, from = ArithmeticExtendMode::from_flag, into = ArithmeticExtendMode::as_flag)]
    pub mode: ArithmeticExtendMode,
    #[bits(3)]
    pub src_reg: u8,
}

/// `EXG`.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct ExgOpcode {
    #[bits(4)]
    _unused: u8,
    #[bits(3)]
    pub reg_x: u8,
    _fixed_bit: bool,
    #[bits(2)]
    pub op_mode: u8,
    #[bits(2)]
    _fixed_bits: u8,
    pub mode_flag: bool,
    #[bits(3)]
    pub reg_y: u8,
}

/// A shift or rotate of a data register.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct ShiftRotateRegOpcode {
    #[bits(4)]
    _unused: u8,
    #[bits(3)]
    pub rotation: u8,
    #[bits(1, from = RotateDirection::from_flag, into = RotateDirection::as_flag)]
    pub direction: RotateDirection,
    #[bits(2, from = Size::about_operand, into = Size::operand_bits)]
    pub size: Size,
    #[bits(1, from = RotateMode::from_flag, into = RotateMode::as_flag)]
    pub mode: RotateMode,
    #[bits(2)]
    _fixed_bits: u8,
    #[bits(3)]
    pub reg: u8,
}

/// A shift or rotate of a word in memory by one bit.
#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct ShiftRotateMemOpcode {
    #[bits(4)]
    _unused: u8,
    #[bits(3)]
    _fixed_op: u8,
    #[bits(1, from = RotateDirection::from_flag, into = RotateDirection::as_flag)]
    pub direction: RotateDirection,
    #[bits(2)]
    _fixed_bits: u8,
    #[bits(6)]
    pub ea: EffectiveAddress,
}
