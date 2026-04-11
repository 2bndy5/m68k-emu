use crate::{Registers, exception::ExceptionVector, instruction::OpCode};

/// A debug probe interface for observing CPU execution.
pub trait M68kDebugger {
    /// Called before an instruction executes.
    fn on_execute_start(&self, instruction: &OpCode, registers: &Registers) {
        let _ = instruction;
        let _ = registers;
    }

    /// Called after an instruction executes.
    fn on_execute_end(
        &self,
        pc_start: u32,
        instruction: &OpCode,
        cycles: u8,
        registers: &Registers,
    ) {
        let _ = pc_start;
        let _ = instruction;
        let _ = cycles;
        let _ = registers;
    }

    /// Called when an exception is raised.
    fn on_exception(&self, vector: ExceptionVector, stacked_pc: u32, status_register: u16) {
        let _ = vector;
        let _ = stacked_pc;
        let _ = status_register;
    }
}

/// Default debugger implementation used by `M68k::new`.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullDebugger;

impl M68kDebugger for NullDebugger {}
