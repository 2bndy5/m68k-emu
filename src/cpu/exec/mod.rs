//! What the instructions do.

use super::{Exec, M68k, M68kBus, exception::vector};
use crate::{M68kDebugger, OpCode};

impl<B: M68kBus, D: M68kDebugger> M68k<B, D> {
    pub(super) fn execute(&mut self, opcode: OpCode) -> Exec<()> {
        match opcode {
            OpCode::Illegal => self.reject_instruction(vector::ILLEGAL_INSTRUCTION),
            OpCode::LineA => self.reject_instruction(vector::LINE_A),
            OpCode::LineF => self.reject_instruction(vector::LINE_F),
            OpCode::Trap(number) => self.trap(vector::TRAP_BASE + (number & 0xF)),
            OpCode::Nop => self.prefetch(),
            _ => self.reject_instruction(vector::ILLEGAL_INSTRUCTION),
        }
    }
}
