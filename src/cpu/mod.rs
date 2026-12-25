//! The CPU core.

use crate::{
    M68kDebugger, Model, NullDebugger, Registers, StatusRegister,
    instruction::decode::decode_instruction,
};

mod access;
mod address;
mod bus;
mod exception;
mod exec;
mod snapshot;

pub use bus::{
    Access, Acknowledge, BusFault, FunctionCode, Lanes, M68kBus, Reply, TestAndSetFault, Wait,
};
pub use exception::ExceptionVector;
pub use snapshot::{SNAPSHOT_LENGTH, SnapshotError};

/// A 68000 connected to a machine.
///
/// The guest program can never make this fail: whatever it does wrong turns
/// into an exception of the emulated CPU, or halts it.
pub struct M68k<B: M68kBus, D: M68kDebugger = NullDebugger> {
    /// The PC in here is only meaningful in a [`CpuState`].
    registers: Registers,
    /// The word of the current instruction, or of the next one between steps.
    instruction: u16,
    /// The word after `instruction`, which is already fetched.
    queued: u16,
    /// Where the word after `queued` is fetched from.
    next_fetch: u32,
    /// The address of the current instruction.
    instruction_address: u32,
    /// Whether an exception is being processed instead of an instruction.
    in_exception: bool,
    run_state: RunState,
    trace_pending: bool,
    /// The interrupt level seen last, to detect a change to level 7.
    interrupt_level: u8,
    clock: u64,
    /// The machine.
    pub bus: B,
    /// The debugger.
    pub debugger: D,
}

/// What the CPU does when it is stepped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RunState {
    /// It loads the stack pointer and the PC from the vector table.
    #[default]
    Reset,
    /// It runs instructions.
    Running,
    /// It waits for an interrupt after a `STOP` instruction.
    Stopped,
    /// It does nothing until it is reset, because of a fault while it was
    /// processing a bus or address error.
    Halted,
}

/// Everything the CPU remembers between two steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CpuState {
    /// The programmer's registers. The PC is the address of the next
    /// instruction.
    pub registers: Registers,
    /// The two words fetched ahead. Changing memory does not change them.
    ///
    /// Unless the CPU is stopped, these are the words at the PC.
    pub prefetch: [u16; 2],
    /// What the CPU does when it is stepped.
    pub run_state: RunState,
    /// Whether the last instruction was traced, and its exception is due.
    pub trace_pending: bool,
    /// The interrupt level that the CPU saw last.
    pub interrupt_level: u8,
    /// The clocks since the CPU was created.
    pub clock: u64,
}

/// The result of a part of an instruction, which a fault can cut short.
type Exec<T> = Result<T, Fault>;

/// Clocks of a step in which the CPU only waits.
const WAIT_CLOCKS: u32 = 4;

/// A failed access, which becomes a bus error or address error exception.
#[derive(Debug, Clone, Copy)]
struct Fault {
    kind: FaultKind,
    address: u32,
    write: bool,
    function_code: FunctionCode,
    /// Whether the access belongs to exception processing.
    not_instruction: bool,
    saved_pc: u32,
}

impl Fault {
    /// Corrects the saved PC, which depends on how far the chip has advanced
    /// its PC at the time of the access.
    fn with_pc_offset(self, offset: i32) -> Self {
        Self {
            saved_pc: self.saved_pc.wrapping_add_signed(offset),
            ..self
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FaultKind {
    Address,
    Bus,
}

impl<B: M68kBus> M68k<B> {
    /// Creates a CPU that starts with a reset.
    pub fn new(bus: B) -> Self {
        Self::with_debugger(bus, NullDebugger)
    }
}

impl<B: M68kBus, D: M68kDebugger> M68k<B, D> {
    /// Creates a CPU with a debugger. It starts with a reset.
    pub fn with_debugger(bus: B, debugger: D) -> Self {
        Self {
            registers: Registers::default(),
            instruction: 0,
            queued: 0,
            next_fetch: 4, // So that the PC is 0.
            instruction_address: 0,
            in_exception: false,
            run_state: RunState::Reset,
            trace_pending: false,
            interrupt_level: 0,
            clock: 0,
            bus,
            debugger,
        }
    }

    /// Copies the state of the CPU.
    pub fn state(&self) -> CpuState {
        CpuState {
            registers: self.visible_registers(),
            prefetch: [self.instruction, self.queued],
            run_state: self.run_state,
            trace_pending: self.trace_pending,
            interrupt_level: self.interrupt_level,
            clock: self.clock,
        }
    }

    /// Replaces the state of the CPU.
    ///
    /// To change only the PC, use [`jump_to`](Self::jump_to), which also
    /// fetches the instructions there.
    ///
    /// Bits of the status register that a 68000 does not have are cleared.
    pub fn set_state(&mut self, state: CpuState) {
        self.registers = state.registers;
        self.registers.status = StatusRegister::from_bits_68000(state.registers.status.into_bits());
        [self.instruction, self.queued] = state.prefetch;
        self.run_state = state.run_state;
        self.next_fetch = state.registers.pc.wrapping_add(self.queue_length());
        self.trace_pending = state.trace_pending;
        self.interrupt_level = state.interrupt_level;
        self.clock = state.clock;
        self.in_exception = false;
    }

    /// Bytes between the next instruction and the next fetch.
    ///
    /// `STOP` does not refill the queue, so nothing is left in it.
    fn queue_length(&self) -> u32 {
        match self.run_state {
            RunState::Stopped => 0,
            _ => 4,
        }
    }

    fn visible_registers(&self) -> Registers {
        Registers {
            pc: self.next_instruction_address(),
            ..self.registers
        }
    }

    fn is_supervisor(&self) -> bool {
        self.registers.status.sys().supervisor_state()
    }

    fn next_instruction_address(&self) -> u32 {
        self.next_fetch.wrapping_sub(self.queue_length())
    }

    /// Continues at `address`, like a `JMP` instruction, and returns the number
    /// of clocks this took.
    ///
    /// This fetches the first two words there. It also starts a CPU that is
    /// stopped, halted or waiting for a reset, so a loader can run a program
    /// without a vector table. Set the status register and the stack pointer
    /// with [`set_state`](Self::set_state) first, as a new CPU is in user mode
    /// with both at 0.
    ///
    /// A bad address raises an exception in the guest.
    pub fn jump_to(&mut self, address: u32) -> u32 {
        let start = self.clock;
        self.run_state = RunState::Running;
        let result = self.jump(address);
        self.settle(result);
        self.clock.wrapping_sub(start) as u32
    }

    /// Resets the CPU, like its `RESET` pin. The next [`step`](Self::step)
    /// loads the stack pointer and the PC.
    pub fn reset(&mut self) {
        self.run_state = RunState::Reset;
    }

    /// Runs until the clock reaches `clock`.
    ///
    /// The last step usually ends later than that. The next call takes the
    /// difference into account, because [`CpuState::clock`] is the real time.
    pub fn run_until(&mut self, clock: u64) {
        while self.clock < clock {
            self.step();
        }
    }

    /// Runs one instruction, or enters one exception.
    ///
    /// A stopped or halted CPU waits for 4 clocks. Returns the number of clocks
    /// this took.
    pub fn step(&mut self) -> u32 {
        let start = self.clock;
        self.run_step();
        self.clock.wrapping_sub(start) as u32
    }

    fn run_step(&mut self) {
        match self.run_state {
            RunState::Reset => return self.enter_reset(),
            RunState::Halted => return self.idle(WAIT_CLOCKS),
            RunState::Running | RunState::Stopped => {}
        }
        if self.trace_pending {
            self.trace_pending = false;
            return self.leave_with_exception(ExceptionVector::Trace);
        }
        if let Some(level) = self.accept_interrupt() {
            let result = self.enter_interrupt(level);
            return self.settle(result);
        }
        if self.run_state == RunState::Stopped {
            if self.is_supervisor() {
                return self.idle(WAIT_CLOCKS);
            }
            // WinUAE documents this for a STOP that clears S.
            return self.leave_with_exception(ExceptionVector::PrivilegeViolation);
        }
        self.run_instruction();
    }

    /// Enters an exception that returns to the next instruction.
    fn leave_with_exception(&mut self, vector: ExceptionVector) {
        let return_pc = self.next_instruction_address();
        let result = self.enter_exception(vector as u8, exception::LEAD_IDLE, return_pc);
        self.settle(result);
    }

    /// The interrupt level to handle now, if there is one.
    ///
    /// Level 7 ignores the mask, but only when the level changes to 7.
    fn accept_interrupt(&mut self) -> Option<u8> {
        let level = self.sample_interrupt_level();
        let is_new = level > self.interrupt_level;
        self.interrupt_level = level;
        let mask = self.registers.status.sys().interrupt_mask();
        (level > mask || level == 7 && is_new).then_some(level)
    }

    fn run_instruction(&mut self) {
        let start = self.clock;
        // Rejecting the instruction or a fault takes this back.
        self.trace_pending = self.registers.status.sys().trace_mode();
        self.instruction_address = self.next_fetch.wrapping_sub(4);
        let Some(opcode) = decode_instruction(self.instruction, Model::M68000) else {
            let result = self.reject_instruction(ExceptionVector::IllegalInstruction);
            return self.settle(result);
        };
        self.debugger
            .on_execute_start(&opcode, &self.visible_registers());
        let result = self.execute(opcode);
        self.settle(result);
        self.debugger.on_execute_end(
            self.instruction_address,
            &opcode,
            self.clock.wrapping_sub(start) as u32,
            &self.visible_registers(),
        );
    }

    /// Enters the exception for a fault, if there was one.
    fn settle(&mut self, result: Exec<()>) {
        if let Err(fault) = result {
            self.trace_pending = false;
            self.enter_fault(fault);
        }
    }
}
