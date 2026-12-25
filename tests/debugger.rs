//! What a debugger gets to see.

mod common;

use std::cell::RefCell;

use common::machine::*;
use m68k_emu::{ExceptionVector, M68k, M68kDebugger, OpCode, Registers};

#[derive(Default)]
struct Probe(RefCell<Vec<String>>);

impl M68kDebugger for Probe {
    fn on_execute_start(&self, instruction: &OpCode, registers: &Registers) {
        let pc = registers.pc();
        self.0
            .borrow_mut()
            .push(format!("start {instruction:?} {pc:X}"));
    }

    fn on_execute_end(&self, start: u32, instruction: &OpCode, cycles: u32, after: &Registers) {
        let pc = after.pc();
        self.0
            .borrow_mut()
            .push(format!("end {instruction:?} {start:X} {pc:X} {cycles}"));
    }

    fn on_exception(&self, vector: u8, return_pc: u32, status: u16) {
        let vector = ExceptionVector::from_u8(vector).unwrap();
        self.0
            .borrow_mut()
            .push(format!("{vector:?} {return_pc:X} {status:X}"));
    }
}

#[test]
fn debugger_sees_instructions_and_exceptions() {
    let cpu = running_at(0x1000, &[0x4E71, 0x4E70, 0x4AFC]); // NOP, RESET, ILLEGAL
    let state = cpu.state();
    let mut cpu = M68k::with_debugger(cpu.bus, Probe::default());
    cpu.set_state(state);
    cpu.step();
    cpu.step();
    cpu.step();
    cpu.bus.interrupt_level = 7;
    cpu.step();
    let handler = handler(4);
    assert_eq!(
        *cpu.debugger.0.borrow(),
        [
            "start Nop 1000".to_owned(),
            "end Nop 1000 1002 4".to_owned(),
            "start Reset 1002".to_owned(),
            "end Reset 1002 1004 132".to_owned(),
            "start Illegal 1004".to_owned(),
            "IllegalInstruction 1004 2700".to_owned(),
            format!("end Illegal 1004 {handler:X} 34"),
            format!("InterruptAutovectorLevel7 {handler:X} 2700"),
        ]
    );
}
