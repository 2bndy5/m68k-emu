//! What the instructions do.

use super::{Exec, M68k, M68kBus, exception::vector};
use crate::{M68kDebugger, OpCode};

mod arithmetic;
mod transfer;

use arithmetic::Alu;

impl<B: M68kBus, D: M68kDebugger> M68k<B, D> {
    pub(super) fn execute(&mut self, opcode: OpCode) -> Exec<()> {
        match opcode {
            OpCode::Illegal => self.reject_instruction(vector::ILLEGAL_INSTRUCTION),
            OpCode::LineA => self.reject_instruction(vector::LINE_A),
            OpCode::LineF => self.reject_instruction(vector::LINE_F),
            OpCode::Trap(number) => self.trap(vector::TRAP_BASE + (number & 0xF)),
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
            _ => self.reject_instruction(vector::ILLEGAL_INSTRUCTION),
        }
    }
}
