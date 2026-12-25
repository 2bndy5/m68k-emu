//! Exception entry.

use super::{
    Acknowledge, Exec, Fault, FaultKind, M68k, M68kBus, RunState,
    access::{LongOrder, Space},
};
use crate::{M68kDebugger, StatusRegister, instruction::Size};

/// Supervisor mode, with all interrupts below level 7 masked.
const RESET_STATUS: u16 = 0x2700;

/// Vector numbers used by the CPU itself.
pub(super) mod vector {
    pub const BUS_ERROR: u8 = 2;
    pub const ADDRESS_ERROR: u8 = 3;
    pub const ILLEGAL_INSTRUCTION: u8 = 4;
    pub const DIVIDE_BY_ZERO: u8 = 5;
    pub const CHK: u8 = 6;
    pub const TRAPV: u8 = 7;
    pub const PRIVILEGE_VIOLATION: u8 = 8;
    pub const TRACE: u8 = 9;
    pub const LINE_A: u8 = 10;
    pub const LINE_F: u8 = 11;
    pub const SPURIOUS_INTERRUPT: u8 = 24;
    /// Level 1 uses the vector after this one, and so on.
    pub const AUTOVECTOR_BASE: u8 = 24;
    pub const TRAP_BASE: u8 = 32;
}

/// Idle clocks before most exceptions are stacked.
pub(super) const LEAD_IDLE: u32 = 4;

impl<B: M68kBus, D: M68kDebugger> M68k<B, D> {
    /// Raises an exception that replaces the current instruction.
    ///
    /// The handler returns to this same instruction, which is not traced.
    pub(super) fn reject_instruction(&mut self, vector: u8) -> Exec<()> {
        self.trace_pending = false;
        self.enter_exception(vector, LEAD_IDLE, self.instruction_address)
    }

    /// Raises an exception that the current instruction asks for.
    pub(super) fn trap(&mut self, vector: u8) -> Exec<()> {
        self.enter_exception(vector, LEAD_IDLE, self.following_address())
    }

    /// Loads the stack pointer and the PC from the vector table.
    pub(super) fn enter_reset(&mut self) {
        self.trace_pending = false;
        self.interrupt_level = 0;
        self.in_exception = true;
        self.registers.vector_base = 0;
        self.registers.status = StatusRegister::from_bits(RESET_STATUS);
        self.run_state = match self.load_reset_vectors() {
            Ok(()) => RunState::Running,
            Err(_) => RunState::Halted,
        };
        self.in_exception = false;
    }

    fn load_reset_vectors(&mut self) -> Exec<()> {
        self.idle(14);
        self.registers.ssp = self.read(0, Size::Long, Space::Program)?;
        let target = self.read(4, Size::Long, Space::Program)?;
        self.start_jump(target)?;
        self.idle(2);
        self.prefetch()
    }

    pub(super) fn enter_interrupt(&mut self, level: u8) -> Exec<()> {
        let return_pc = self.next_instruction_address();
        self.in_exception = true;
        self.idle(6);
        let sr = self.enter_supervisor_mode();
        let status = self.registers.status;
        self.registers.status = status.with_sys(status.sys().with_interrupt_mask(level));

        let frame = self.reserve_short_frame();
        self.push_word(frame, 4, return_pc as u16)?;
        let vector = match self.acknowledge(level) {
            Acknowledge::Autovector => vector::AUTOVECTOR_BASE + level,
            Acknowledge::Vector(vector) => vector,
            Acknowledge::Spurious => vector::SPURIOUS_INTERRUPT,
        };
        self.debugger.on_exception(vector, return_pc, sr);
        self.idle(4);
        self.push_word(frame, 0, sr)?;
        self.push_word(frame, 2, (return_pc >> 16) as u16)?;
        self.start_handler(vector)
    }

    /// Makes room for a return address and a status register.
    fn reserve_short_frame(&mut self) -> u32 {
        self.registers.ssp = self.registers.ssp.wrapping_sub(6);
        self.registers.ssp
    }

    /// Stacks the three-word frame and starts the handler of `vector`.
    pub(super) fn enter_exception(
        &mut self,
        vector: u8,
        lead_idle: u32,
        return_pc: u32,
    ) -> Exec<()> {
        self.in_exception = true;
        self.idle(lead_idle);
        let sr = self.enter_supervisor_mode();
        self.stack_exception(vector, sr, return_pc)
    }

    /// The part of an exception after the change to supervisor mode.
    ///
    /// `sr` is the status register from before that change.
    pub(super) fn stack_exception(&mut self, vector: u8, sr: u16, return_pc: u32) -> Exec<()> {
        self.in_exception = true;
        self.debugger.on_exception(vector, return_pc, sr);

        let frame = self.reserve_short_frame();
        self.push_word(frame, 4, return_pc as u16)?;
        self.push_word(frame, 0, sr)?;
        self.push_word(frame, 2, (return_pc >> 16) as u16)?;
        self.start_handler(vector)
    }

    /// Stacks the seven-word frame of a bus or address error.
    ///
    /// Another fault on the way halts the CPU.
    pub(super) fn enter_fault(&mut self, fault: Fault) {
        self.in_exception = true;
        if self.stack_fault(fault).is_err() {
            self.in_exception = false;
            self.run_state = RunState::Halted;
        }
    }

    fn stack_fault(&mut self, fault: Fault) -> Exec<()> {
        let (vector, lead_idle) = match fault.kind {
            FaultKind::Address => (vector::ADDRESS_ERROR, 8),
            // From WinUAE. The manual gives 50 clocks for both errors, but the
            // fixtures show more for address errors, so it is not exact.
            FaultKind::Bus => (vector::BUS_ERROR, 12),
        };
        self.idle(lead_idle);
        let sr = self.enter_supervisor_mode();
        self.debugger.on_exception(vector, fault.saved_pc, sr);

        // The unused bits hold a part of the instruction.
        let status = self.instruction & 0xFFE0
            | u16::from(!fault.write) << 4
            | u16::from(fault.not_instruction) << 3
            | fault.function_code as u16;
        let frame = self.registers.ssp.wrapping_sub(14);
        self.registers.ssp = frame;
        self.push_word(frame, 12, fault.saved_pc as u16)?;
        self.push_word(frame, 8, sr)?;
        self.push_word(frame, 10, (fault.saved_pc >> 16) as u16)?;
        self.push_word(frame, 6, self.instruction)?;
        self.push_word(frame, 4, fault.address as u16)?;
        self.push_word(frame, 0, status)?;
        self.push_word(frame, 2, (fault.address >> 16) as u16)?;
        self.start_handler(vector)
    }

    fn push_word(&mut self, frame: u32, offset: u32, value: u16) -> Exec<()> {
        self.write_data(
            frame.wrapping_add(offset),
            value.into(),
            Size::Word,
            LongOrder::HighFirst,
        )
    }

    /// Returns the status register from before the change.
    pub(super) fn enter_supervisor_mode(&mut self) -> u16 {
        let status = self.registers.status;
        self.registers.status = status.with_sys(
            status
                .sys()
                .with_supervisor_state(true)
                .with_trace_mode(false),
        );
        status.into_bits()
    }

    fn start_handler(&mut self, vector: u8) -> Exec<()> {
        let target = self.read_data(u32::from(vector) * 4, Size::Long)?;
        self.start_jump(target)?;
        self.idle(2);
        self.prefetch()?;
        self.in_exception = false;
        self.run_state = RunState::Running;
        Ok(())
    }
}
