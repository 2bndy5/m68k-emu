#![no_std]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod bus;
pub mod cpu;
pub use bus::M68kBus;

mod debugger;
pub use debugger::{M68kDebugger, NullDebugger};

pub mod instruction;
pub use instruction::OpCode;
use instruction::decode::decode_instruction;

pub mod state;
pub use state::{M68kSnapshot, M68kState};

mod register;
pub use register::{ControlCodeRegister, Registers, StatusRegister, SystemByte};

mod model;
pub use model::Model;

mod error;
pub use error::{M68kBusError, M68kError};

pub mod exception;

pub struct M68k<B, D = NullDebugger>
where
    B: M68kBus,
    D: M68kDebugger,
{
    state: M68kState,
    pub registers: Registers,
    pub bus: B,
    pub debugger: D,
}

impl<B> M68k<B, NullDebugger>
where
    B: M68kBus,
{
    /// Creates a CPU with a no-op debugger.
    pub fn new(bus: B) -> Self {
        Self::with_debugger(bus, NullDebugger)
    }
}

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: M68kDebugger,
{
    const ADDRESS_BUS_MASK: u32 = 0x00FF_FFFF;

    fn mask_address(address: u32) -> u32 {
        address & Self::ADDRESS_BUS_MASK
    }

    /// Creates a CPU with an explicit debugger implementation.
    pub fn with_debugger(bus: B, debugger: D) -> Self {
        Self {
            state: M68kState::Init,
            registers: Registers::default(),
            bus,
            debugger,
        }
    }

    pub fn reset(&mut self) -> Result<u8, M68kError> {
        self.init()
    }

    fn init(&mut self) -> Result<u8, M68kError> {
        self.registers.ssp = self.bus.read_32(0)?;
        self.registers.pc = self.bus.read_32(4)?;
        self.state = M68kState::Running;
        Ok(0)
    }

    pub fn step(&mut self) -> Result<u8, M68kError> {
        match &self.state {
            M68kState::Init => self.init(),
            M68kState::Running => {
                // Fetch instruction
                let pc = self.registers.pc;
                let address = Self::mask_address(pc);
                let opcode = self.bus.read_16(address)?;

                // Decode the opcode into an instruction
                let instruction = decode_instruction(opcode, Model::M68000)
                    .ok_or(M68kError::UnsupportedOpCode(opcode))?;
                self.debugger
                    .on_execute_start(&instruction, &self.registers);

                // execute instruction
                let cycles = self.execute(instruction)?;
                self.debugger
                    .on_execute_end(pc, &instruction, cycles.into(), &self.registers);
                Ok(cycles)
            }
            M68kState::Stopped => Err(M68kError::CPUHalted),
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use core::cell::Cell;

    use crate::{
        M68k, M68kDebugger, NullDebugger, exception::ExceptionVector, instruction::OpCode,
        instruction::tests::TestBus,
    };

    #[derive(Default)]
    struct Probe {
        execute_start_calls: Cell<u32>,
        execute_end_calls: Cell<u32>,
    }

    impl M68kDebugger for Probe {
        fn on_execute_start(&self, _instruction: &OpCode, _registers: &crate::Registers) {
            self.execute_start_calls
                .set(self.execute_start_calls.get() + 1);
        }

        fn on_execute_end(
            &self,
            _start_pc: u32,
            _opcode: &OpCode,
            _cycles: u32,
            _registers: &crate::Registers,
        ) {
            self.execute_end_calls.set(self.execute_end_calls.get() + 1);
        }
    }

    #[test]
    fn with_debugger_invokes_instruction_probe_hooks() {
        let mut bus = TestBus::default();
        bus.write_u32_be(0, 0x0000_1000);
        bus.write_u32_be(4, 0x0000_0100);
        bus.write_u16_be(0x0000_0100, 0x4E71); // NOP

        let probe = Probe::default();
        let mut cpu = M68k::with_debugger(bus, probe);

        cpu.step().expect("init step should succeed");
        cpu.step().expect("nop step should succeed");

        assert_eq!(cpu.debugger.execute_start_calls.get(), 1);
        assert_eq!(cpu.debugger.execute_end_calls.get(), 1);
    }

    #[test]
    fn new_uses_null_debugger_type() {
        fn assert_null_debugger(cpu: &M68k<TestBus, NullDebugger>) {
            let _ = cpu;
        }

        let cpu = M68k::new(TestBus::default());
        assert_null_debugger(&cpu);
    }

    #[derive(Default)]
    struct ExceptionProbe {
        exception_calls: Cell<u32>,
        last_vector: Cell<Option<u8>>,
    }

    impl M68kDebugger for ExceptionProbe {
        fn on_exception(&self, vector: u8, _stacked_pc: u32, _status_register: u16) {
            self.exception_calls.set(self.exception_calls.get() + 1);
            self.last_vector.set(Some(vector));
        }
    }

    #[test]
    fn with_debugger_reports_illegal_instruction_exception() {
        let mut bus = TestBus::default();
        bus.write_u32_be(0, 0x0000_1000);
        bus.write_u32_be(4, 0x0000_0200);
        bus.write_u16_be(0x0000_0200, 0x4AFC); // ILLEGAL
        bus.write_u32_be(
            (ExceptionVector::IllegalInstruction as u32) << 2,
            0x0000_0400,
        );

        let probe = ExceptionProbe::default();
        let mut cpu = M68k::with_debugger(bus, probe);

        cpu.step().expect("init step should succeed");
        let cycles = cpu.step().expect("illegal instruction should trap");

        assert_eq!(cycles, 34);
        assert_eq!(cpu.debugger.exception_calls.get(), 1);
        assert_eq!(
            cpu.debugger.last_vector.get(),
            Some(ExceptionVector::IllegalInstruction as u8)
        );
    }
}
