mod types;
pub use types::*;
mod params;
pub use params::{
    ArithmeticExtendMode, Condition, MoveDirection, OpCodeKind, OperationOrder, RotateDirection,
    RotateMode, Size,
};

use crate::instruction::EffectiveAddress;

/// A decoded first word of an instruction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpCode {
    /// `ORI #<data>,CCR`.
    OriToCcr,
    /// `ORI #<data>,SR`.
    OriToSr,
    /// `ORI #<data>,<ea>`.
    Ori(ImmediateEaOpcode),
    /// `ANDI #<data>,CCR`.
    AndiToCcr,
    /// `ANDI #<data>,SR`.
    AndiToSr,
    /// `ANDI #<data>,<ea>`.
    Andi(ImmediateEaOpcode),
    /// `SUBI #<data>,<ea>`.
    Subi(ImmediateEaOpcode),
    /// `ADDI #<data>,<ea>`.
    Addi(ImmediateEaOpcode),
    /// `EORI #<data>,CCR`.
    EoriToCcr,
    /// `EORI #<data>,SR`.
    EoriToSr,
    /// `EORI #<data>,<ea>`.
    Eori(ImmediateEaOpcode),
    /// `CMPI #<data>,<ea>`.
    Cmpi(ImmediateEaOpcode),
    /// `BTST #<number>,<ea>`: tests a bit.
    BtstStatic(StaticBitEaOpcode),
    /// `BCHG #<number>,<ea>`: tests and inverts a bit.
    BchgStatic(StaticBitEaOpcode),
    /// `BCLR #<number>,<ea>`: tests and clears a bit.
    BclrStatic(StaticBitEaOpcode),
    /// `BSET #<number>,<ea>`: tests and sets a bit.
    BsetStatic(StaticBitEaOpcode),
    /// `BTST Dn,<ea>`: tests a bit.
    BtstDynamic(DynamicBitEaOpcode),
    /// `BCHG Dn,<ea>`: tests and inverts a bit.
    BchgDynamic(DynamicBitEaOpcode),
    /// `BCLR Dn,<ea>`: tests and clears a bit.
    BclrDynamic(DynamicBitEaOpcode),
    /// `BSET Dn,<ea>`: tests and sets a bit.
    BsetDynamic(DynamicBitEaOpcode),
    /// `MOVEP`: moves to or from every other byte of memory.
    MoveP(MovePOpcode),
    /// `MOVEA <ea>,An`.
    MoveA(MoveAOpcode),
    /// `MOVE <ea>,<ea>`.
    Move(MoveOpcode),
    /// `MOVE SR,<ea>`.
    MoveFromSr(MoveToFromReg),
    /// `MOVE <ea>,CCR`.
    MoveToCcr(MoveToFromReg),
    /// `MOVE <ea>,SR`.
    MoveToSr(MoveToFromReg),
    /// `MOVEM`: moves several registers.
    MoveM(MoveMOpcode),
    /// `MOVEQ #<data>,Dn`.
    MoveQ(MoveQOpcode),
    /// `NEGX <ea>`: negates with X.
    Negx(SingleEaSizeOpcode),
    /// `CLR <ea>`.
    Clr(SingleEaSizeOpcode),
    /// `NEG <ea>`.
    Neg(SingleEaSizeOpcode),
    /// `NOT <ea>`.
    Not(SingleEaSizeOpcode),
    /// `EXT Dn`: extends the sign.
    Ext(ExtOpcode),
    /// `NBCD <ea>`: negates a decimal number with X.
    Nbcd(EffectiveAddress),
    /// `SWAP Dn`: exchanges the halves of a register.
    Swap(AddressOpCode),
    /// `PEA <ea>`: pushes an address.
    Pea(EffectiveAddress),
    /// `ILLEGAL`.
    Illegal,
    /// `TAS <ea>`: tests a byte and sets its bit 7.
    Tas(EffectiveAddress),
    /// `TST <ea>`.
    Tst(SingleEaSizeOpcode),
    /// `TRAP #<vector>`.
    Trap(u8),
    /// `LINK An,#<displacement>`.
    Link(AddressOpCode),
    /// `UNLK An`.
    Unlink(AddressOpCode),
    /// `MOVE USP,An` and `MOVE An,USP`.
    MoveUsp(MoveUspOpcode),
    /// Any `$Axxx` opcode.
    LineA,
    /// `RESET`.
    Reset,
    /// `NOP`.
    Nop,
    /// `STOP #<data>`.
    Stop,
    /// `RTE`.
    Rte,
    /// `RTS`.
    Rts,
    /// `TRAPV`.
    Trapv,
    /// `RTR`.
    Rtr,
    /// `JSR <ea>`.
    Jsr(EffectiveAddress),
    /// `JMP <ea>`.
    Jmp(EffectiveAddress),
    /// `LEA <ea>,An`.
    Lea(LeaChkOpcode),
    /// `CHK <ea>,Dn`.
    Chk(LeaChkOpcode),
    /// `ADDQ #<data>,<ea>`.
    Addq(AddSubQuickOpcode),
    /// `SUBQ #<data>,<ea>`.
    Subq(AddSubQuickOpcode),
    /// `Scc <ea>`: sets a byte if a condition is true.
    Scc(SccDbccOpcode),
    /// `DBcc Dn,<label>`.
    Dbcc(SccDbccOpcode),
    /// `BRA <label>`.
    Bra(BranchOpcode),
    /// `BSR <label>`.
    Bsr(BranchOpcode),
    /// `Bcc <label>`.
    Bcc(BranchOpcode),
    /// `DIVU <ea>,Dn`.
    Divu(DivMulEaOpcode),
    /// `DIVS <ea>,Dn`.
    Divs(DivMulEaOpcode),
    /// `SBCD`: subtracts decimal numbers with X.
    Sbcd(AbcdSbcdOpcode),
    /// `OR` with a data register.
    Or(AddSubAndOrEorCmpOpcode),
    /// `SUB` with a data register.
    Sub(AddSubAndOrEorCmpOpcode),
    /// `SUBX`: subtracts with X.
    Subx(AddxSubxOpcode),
    /// `SUBA <ea>,An`.
    Suba(AddaSubaCmpaOpcode),
    /// `EOR Dn,<ea>`.
    Eor(AddSubAndOrEorCmpOpcode),
    /// `CMPM (Ay)+,(Ax)+`.
    CmpM(CmpMOpCode),
    /// `CMP <ea>,Dn`.
    Cmp(AddSubAndOrEorCmpOpcode),
    /// `CMPA <ea>,An`.
    Cmpa(AddaSubaCmpaOpcode),
    /// `MULU <ea>,Dn`.
    Mulu(DivMulEaOpcode),
    /// `MULS <ea>,Dn`.
    Muls(DivMulEaOpcode),
    /// `ABCD`: adds decimal numbers with X.
    Abcd(AbcdSbcdOpcode),
    /// `EXG`: exchanges two registers.
    Exg(ExgOpcode),
    /// `AND` with a data register.
    And(AddSubAndOrEorCmpOpcode),
    /// `ADD` with a data register.
    Add(AddSubAndOrEorCmpOpcode),
    /// `ADDX`: adds with X.
    Addx(AddxSubxOpcode),
    /// `ADDA <ea>,An`.
    Adda(AddaSubaCmpaOpcode),
    /// `ASL <ea>` and `ASR <ea>`.
    AsMem(ShiftRotateMemOpcode),
    /// `LSL <ea>` and `LSR <ea>`.
    LsMem(ShiftRotateMemOpcode),
    /// `ROXL <ea>` and `ROXR <ea>`.
    RoxMem(ShiftRotateMemOpcode),
    /// `ROL <ea>` and `ROR <ea>`.
    RoMem(ShiftRotateMemOpcode),
    /// `ASL` and `ASR` of a data register.
    AsReg(ShiftRotateRegOpcode),
    /// `LSL` and `LSR` of a data register.
    LsReg(ShiftRotateRegOpcode),
    /// `ROXL` and `ROXR` of a data register.
    RoxReg(ShiftRotateRegOpcode),
    /// `ROL` and `ROR` of a data register.
    RoReg(ShiftRotateRegOpcode),
    /// Any `$Fxxx` opcode on a chip without a coprocessor interface.
    ///
    /// Later chips assign meanings to these. There, the first word selects a
    /// family, which decides whether a second word has to be read.
    LineF,
}
