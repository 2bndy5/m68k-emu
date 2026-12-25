//! Exception entry.

use super::{
    Acknowledge, Exec, Fault, FaultKind, M68k, M68kBus, RunState,
    access::{LongOrder, Space},
};
use crate::{M68kDebugger, StatusRegister, instruction::Size};

/// Supervisor mode, with all interrupts below level 7 masked.
const RESET_STATUS: u16 = 0x2700;

/// Vectors with a fixed use in the M68000 family.
///
/// A device can use any number, for example from 64 to 255.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ExceptionVector {
    /// Access Fault (Bus Error)
    AccessFault = 2,
    /// Address Error
    AddressError = 3,
    /// Illegal Instruction
    IllegalInstruction = 4,
    /// Integer Divide by Zero
    IntegerDivideByZero = 5,
    /// CHK/CHK2 trap
    Chk = 6,
    /// FTRAPcc/TRAPcc/TRAPV trap
    Trapv = 7,
    /// Privilege Violation
    PrivilegeViolation = 8,
    /// Trace
    Trace = 9,
    /// Line 1010 Emulator (A-Line)
    Line1010Emulator = 10,
    /// Line 1111 Emulator (F-Line)
    Line1111Emulator = 11,
    /// Format Error
    FormatError = 14,
    /// Uninitialized Interrupt
    UninitializedInterrupt = 15,
    /// Spurious Interrupt
    SpuriousInterrupt = 24,
    /// Level 1 Interrupt Autovector
    InterruptAutovectorLevel1 = 25,
    /// Level 2 Interrupt Autovector
    InterruptAutovectorLevel2 = 26,
    /// Level 3 Interrupt Autovector
    InterruptAutovectorLevel3 = 27,
    /// Level 4 Interrupt Autovector
    InterruptAutovectorLevel4 = 28,
    /// Level 5 Interrupt Autovector
    InterruptAutovectorLevel5 = 29,
    /// Level 6 Interrupt Autovector
    InterruptAutovectorLevel6 = 30,
    /// Level 7 Interrupt Autovector
    InterruptAutovectorLevel7 = 31,
    /// TRAP #0
    Trap0 = 32,
    /// TRAP #1
    Trap1 = 33,
    /// TRAP #2
    Trap2 = 34,
    /// TRAP #3
    Trap3 = 35,
    /// TRAP #4
    Trap4 = 36,
    /// TRAP #5
    Trap5 = 37,
    /// TRAP #6
    Trap6 = 38,
    /// TRAP #7
    Trap7 = 39,
    /// TRAP #8
    Trap8 = 40,
    /// TRAP #9
    Trap9 = 41,
    /// TRAP #10
    Trap10 = 42,
    /// TRAP #11
    Trap11 = 43,
    /// TRAP #12
    Trap12 = 44,
    /// TRAP #13
    Trap13 = 45,
    /// TRAP #14
    Trap14 = 46,
    /// TRAP #15
    Trap15 = 47,
}

impl ExceptionVector {
    /// The vector with this number, or [`None`] if the number has no fixed use.
    pub const fn from_u8(value: u8) -> Option<Self> {
        match value {
            2 => Some(Self::AccessFault),
            3 => Some(Self::AddressError),
            4 => Some(Self::IllegalInstruction),
            5 => Some(Self::IntegerDivideByZero),
            6 => Some(Self::Chk),
            7 => Some(Self::Trapv),
            8 => Some(Self::PrivilegeViolation),
            9 => Some(Self::Trace),
            10 => Some(Self::Line1010Emulator),
            11 => Some(Self::Line1111Emulator),
            14 => Some(Self::FormatError),
            15 => Some(Self::UninitializedInterrupt),
            24 => Some(Self::SpuriousInterrupt),
            25 => Some(Self::InterruptAutovectorLevel1),
            26 => Some(Self::InterruptAutovectorLevel2),
            27 => Some(Self::InterruptAutovectorLevel3),
            28 => Some(Self::InterruptAutovectorLevel4),
            29 => Some(Self::InterruptAutovectorLevel5),
            30 => Some(Self::InterruptAutovectorLevel6),
            31 => Some(Self::InterruptAutovectorLevel7),
            32 => Some(Self::Trap0),
            33 => Some(Self::Trap1),
            34 => Some(Self::Trap2),
            35 => Some(Self::Trap3),
            36 => Some(Self::Trap4),
            37 => Some(Self::Trap5),
            38 => Some(Self::Trap6),
            39 => Some(Self::Trap7),
            40 => Some(Self::Trap8),
            41 => Some(Self::Trap9),
            42 => Some(Self::Trap10),
            43 => Some(Self::Trap11),
            44 => Some(Self::Trap12),
            45 => Some(Self::Trap13),
            46 => Some(Self::Trap14),
            47 => Some(Self::Trap15),
            _ => None,
        }
    }
}

/// The vector of an interrupt with level 1.
const FIRST_AUTOVECTOR: u8 = ExceptionVector::InterruptAutovectorLevel1 as u8;

/// Idle clocks before most exceptions are stacked.
pub(super) const LEAD_IDLE: u32 = 4;

impl<B: M68kBus, D: M68kDebugger> M68k<B, D> {
    /// Raises an exception that replaces the current instruction.
    ///
    /// The handler returns to this same instruction, which is not traced.
    pub(super) fn reject_instruction(&mut self, vector: ExceptionVector) -> Exec<()> {
        self.trace_pending = false;
        self.enter_exception(vector as u8, LEAD_IDLE, self.instruction_address)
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
            Acknowledge::Autovector => FIRST_AUTOVECTOR - 1 + level,
            Acknowledge::Vector(vector) => vector,
            Acknowledge::Spurious => ExceptionVector::SpuriousInterrupt as u8,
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
            FaultKind::Address => (ExceptionVector::AddressError as u8, 8),
            // From WinUAE. The manual gives 50 clocks for both errors, but the
            // fixtures show more for address errors, so it is not exact.
            FaultKind::Bus => (ExceptionVector::AccessFault as u8, 12),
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
        let vector_address = u32::from(vector) * 4;
        let target = self.read_data(vector_address, Size::Long)?;
        self.start_jump(target).map_err(|fault| match fault.kind {
            // The PC still points to the vector if its content is odd.
            FaultKind::Address => Fault {
                saved_pc: vector_address,
                ..fault
            },
            FaultKind::Bus => fault,
        })?;
        self.idle(2);
        self.prefetch()?;
        self.in_exception = false;
        self.run_state = RunState::Running;
        Ok(())
    }
}
