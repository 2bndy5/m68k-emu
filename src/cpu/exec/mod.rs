//! What the instructions do.

use super::{ExceptionVector, Exec, M68k, M68kBus};
use crate::{M68kDebugger, OpCode};

mod arithmetic;
mod bcd;
mod bits;
mod flow;
mod logic;
mod mul_div;
mod shift;
mod system;
mod transfer;

use arithmetic::Alu;
use bits::BitOperation;
use shift::Shift;
use system::{StatusPart, is_privileged};

impl<B: M68kBus, D: M68kDebugger> M68k<B, D> {
    pub(super) fn execute(&mut self, opcode: OpCode) -> Exec<()> {
        if is_privileged(&opcode) && !self.is_supervisor() {
            return self.reject_instruction(ExceptionVector::PrivilegeViolation);
        }
        match opcode {
            OpCode::Illegal => self.reject_instruction(ExceptionVector::IllegalInstruction),
            OpCode::LineA => self.reject_instruction(ExceptionVector::Line1010Emulator),
            OpCode::LineF => self.reject_instruction(ExceptionVector::Line1111Emulator),
            OpCode::Trap(number) => self.trap(ExceptionVector::Trap0 as u8 + (number & 0xF)),
            OpCode::Nop => self.prefetch(),
            OpCode::Move(opcode) => self.move_(opcode),
            OpCode::MoveA(opcode) => self.movea(opcode),
            OpCode::MoveQ(opcode) => self.moveq(opcode),
            OpCode::Lea(opcode) => self.lea(opcode),
            OpCode::Pea(ea) => self.pea(ea),
            OpCode::MoveM(opcode) => self.movem(opcode),
            OpCode::MoveP(opcode) => self.movep(opcode),
            OpCode::Exg(opcode) => self.exg(opcode),
            OpCode::Swap(opcode) => self.swap(opcode),
            OpCode::Link(opcode) => self.link(opcode),
            OpCode::Unlink(opcode) => self.unlink(opcode),
            OpCode::Add(opcode) => self.alu(Alu::Add, opcode),
            OpCode::Addi(opcode) => self.alu_immediate(Alu::Add, opcode),
            OpCode::Addq(opcode) => self.alu_quick(Alu::Add, opcode),
            OpCode::Adda(opcode) => self.alu_address(Alu::Add, opcode),
            OpCode::Addx(opcode) => self.alu_extended(Alu::Add, opcode),
            OpCode::Sub(opcode) => self.alu(Alu::Sub, opcode),
            OpCode::Subi(opcode) => self.alu_immediate(Alu::Sub, opcode),
            OpCode::Subq(opcode) => self.alu_quick(Alu::Sub, opcode),
            OpCode::Suba(opcode) => self.alu_address(Alu::Sub, opcode),
            OpCode::Subx(opcode) => self.alu_extended(Alu::Sub, opcode),
            OpCode::Cmp(opcode) => self.cmp(opcode),
            OpCode::Cmpi(opcode) => self.cmpi(opcode),
            OpCode::Cmpa(opcode) => self.cmpa(opcode),
            OpCode::CmpM(opcode) => self.cmpm(opcode),
            OpCode::Neg(opcode) => self.neg(opcode),
            OpCode::Negx(opcode) => self.negx(opcode),
            OpCode::Clr(opcode) => self.clr(opcode),
            OpCode::Tst(opcode) => self.tst(opcode),
            OpCode::Ext(opcode) => self.ext(opcode),
            OpCode::And(opcode) => self.alu(Alu::And, opcode),
            OpCode::Andi(opcode) => self.alu_immediate(Alu::And, opcode),
            OpCode::Or(opcode) => self.alu(Alu::Or, opcode),
            OpCode::Ori(opcode) => self.alu_immediate(Alu::Or, opcode),
            OpCode::Eor(opcode) => self.alu(Alu::Eor, opcode),
            OpCode::Eori(opcode) => self.alu_immediate(Alu::Eor, opcode),
            OpCode::Not(opcode) => self.not(opcode),
            OpCode::Abcd(opcode) => self.alu_decimal(Alu::Add, opcode),
            OpCode::Sbcd(opcode) => self.alu_decimal(Alu::Sub, opcode),
            OpCode::Nbcd(ea) => self.nbcd(ea),
            OpCode::Scc(opcode) => self.scc(opcode),
            OpCode::Tas(ea) => self.tas(ea),
            OpCode::AsReg(opcode) => self.shift_register(Shift::Arithmetic, opcode),
            OpCode::AsMem(opcode) => self.shift_memory(Shift::Arithmetic, opcode),
            OpCode::LsReg(opcode) => self.shift_register(Shift::Logical, opcode),
            OpCode::LsMem(opcode) => self.shift_memory(Shift::Logical, opcode),
            OpCode::RoxReg(opcode) => self.shift_register(Shift::RotateExtended, opcode),
            OpCode::RoxMem(opcode) => self.shift_memory(Shift::RotateExtended, opcode),
            OpCode::RoReg(opcode) => self.shift_register(Shift::Rotate, opcode),
            OpCode::RoMem(opcode) => self.shift_memory(Shift::Rotate, opcode),
            OpCode::BtstStatic(opcode) => self.static_bit(BitOperation::Test, opcode),
            OpCode::BtstDynamic(opcode) => self.dynamic_bit(BitOperation::Test, opcode),
            OpCode::BchgStatic(opcode) => self.static_bit(BitOperation::Change, opcode),
            OpCode::BchgDynamic(opcode) => self.dynamic_bit(BitOperation::Change, opcode),
            OpCode::BclrStatic(opcode) => self.static_bit(BitOperation::Clear, opcode),
            OpCode::BclrDynamic(opcode) => self.dynamic_bit(BitOperation::Clear, opcode),
            OpCode::BsetStatic(opcode) => self.static_bit(BitOperation::Set, opcode),
            OpCode::BsetDynamic(opcode) => self.dynamic_bit(BitOperation::Set, opcode),
            OpCode::Mulu(opcode) => self.mulu(opcode),
            OpCode::Muls(opcode) => self.muls(opcode),
            OpCode::Divu(opcode) => self.divu(opcode),
            OpCode::Divs(opcode) => self.divs(opcode),
            OpCode::Chk(opcode) => self.chk(opcode),
            OpCode::Bra(opcode) | OpCode::Bcc(opcode) => self.branch(opcode),
            OpCode::Bsr(opcode) => self.bsr(opcode),
            OpCode::Dbcc(opcode) => self.dbcc(opcode),
            OpCode::Jmp(ea) => self.jmp(ea),
            OpCode::Jsr(ea) => self.jsr(ea),
            OpCode::Rts => self.rts(),
            OpCode::Rtr => self.rtr(),
            OpCode::Rte => self.rte(),
            OpCode::Trapv => self.trapv(),
            OpCode::OriToCcr => self.change_status(Alu::Or, StatusPart::Conditions),
            OpCode::OriToSr => self.change_status(Alu::Or, StatusPart::All),
            OpCode::AndiToCcr => self.change_status(Alu::And, StatusPart::Conditions),
            OpCode::AndiToSr => self.change_status(Alu::And, StatusPart::All),
            OpCode::EoriToCcr => self.change_status(Alu::Eor, StatusPart::Conditions),
            OpCode::EoriToSr => self.change_status(Alu::Eor, StatusPart::All),
            OpCode::MoveToCcr(opcode) => self.move_to_status(StatusPart::Conditions, opcode),
            OpCode::MoveToSr(opcode) => self.move_to_status(StatusPart::All, opcode),
            OpCode::MoveFromSr(opcode) => self.move_from_sr(opcode),
            OpCode::MoveUsp(opcode) => self.move_usp(opcode),
            OpCode::Reset => self.reset_devices(),
            OpCode::Stop => self.stop(),
        }
    }
}
