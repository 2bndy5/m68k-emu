//! What the instructions do.

use super::{Exec, M68k, M68kBus, exception::vector};
use crate::{M68kDebugger, OpCode};

mod transfer;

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
            _ => self.reject_instruction(vector::ILLEGAL_INSTRUCTION),
        }
    }
}
