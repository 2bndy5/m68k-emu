use crate::state::M68kState;
use crate::{M68k, M68kBus, M68kError};

/// Exception vectors defined for the M68000 family.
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
    pub const TRAP_INSTRUCTION_BASE: u8 = 32;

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

    /// Returns the vector table byte offset for this vector.
    pub const fn table_offset(self) -> u32 {
        (self as u32) << 2
    }
}

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) const ADDRESS_ERROR_CYCLES: u8 = 50;
    pub(crate) const GROUP2_TRAP_CYCLES: u8 = 34;

    pub(crate) fn raise_group2_exception(
        &mut self,
        vector: ExceptionVector,
        stacked_pc: u32,
    ) -> Result<u8, M68kError> {
        // If the CPU was stopped (STOP), resume it first so the PC
        // advances past the STOP instruction before stacking the
        // exception frame — mirrors WinUAE's `m68k_resumestopped()`. spell-checker: disable-line
        self.resume_stopped();

        let old_sr = self.registers.status.into_bits();
        self.debugger.on_exception(vector as u8, stacked_pc, old_sr);
        self.enter_exception_supervisor_state();
        self.stack_group2_frame_68000(stacked_pc, old_sr)?;
        self.jump_to_vector(vector)?;
        Ok(Self::exception_cycles_68000(vector))
    }

    pub(crate) fn raise_privilege_violation(&mut self, stacked_pc: u32) -> Result<u8, M68kError> {
        self.raise_group2_exception(ExceptionVector::PrivilegeViolation, stacked_pc)
    }

    pub(crate) fn raise_chk_exception(&mut self, stacked_pc: u32) -> Result<u8, M68kError> {
        self.raise_group2_exception(ExceptionVector::Chk, stacked_pc)
    }

    pub(crate) fn raise_address_error_with_custom_ssw(
        &mut self,
        fault_address: u32,
        instruction: u16,
        ssw_low: u8,
        stacked_pc: u32,
    ) -> Result<(), M68kError> {
        let old_sr = self.registers.status.into_bits();
        let special_status = (instruction & 0xFF00) | (ssw_low as u16);

        self.raise_address_error_with_frame(
            fault_address,
            instruction,
            special_status,
            old_sr,
            stacked_pc,
        )
    }

    fn raise_address_error_with_frame(
        &mut self,
        stacked_fault_address: u32,
        instruction: u16,
        special_status: u16,
        old_sr: u16,
        old_pc: u32,
    ) -> Result<(), M68kError> {
        // Resume from STOP if necessary before stacking the address-error frame.
        self.resume_stopped();

        let new_ssp = self.registers.ssp.wrapping_sub(14);
        self.registers.ssp = new_ssp;

        self.bus
            .write_16(Self::mask_address(new_ssp), special_status)
            .map_err(M68kError::from)?;

        self.bus
            .write_32(
                Self::mask_address(new_ssp.wrapping_add(2)),
                stacked_fault_address,
            )
            .map_err(M68kError::from)?;
        self.bus
            .write_16(Self::mask_address(new_ssp.wrapping_add(6)), instruction)
            .map_err(M68kError::from)?;
        self.bus
            .write_16(Self::mask_address(new_ssp.wrapping_add(8)), old_sr)
            .map_err(M68kError::from)?;
        self.bus
            .write_32(Self::mask_address(new_ssp.wrapping_add(10)), old_pc)
            .map_err(M68kError::from)?;

        self.registers.status = self.registers.status.with_sys(
            self.registers
                .status
                .sys()
                .with_supervisor_state(true)
                .with_trace_mode(false),
        );

        self.jump_to_vector(ExceptionVector::AddressError)?;

        Ok(())
    }

    /// Resume execution from a `Stopped` CPU state.
    ///
    /// For `STOP` this advances the PC past the opcode + immediate word
    /// (4 bytes). LPSTOP (Line F) isn't supported yet — TODO: LPSTOP
    /// resumes by advancing the PC by 6 bytes (opcode + .W + extra),
    /// so implement tracking of stop-type when adding LPSTOP support.
    pub(crate) fn resume_stopped(&mut self) {
        if self.state == M68kState::Stopped {
            // TODO: support LPSTOP (Line F) which uses a different immediate
            // size than regular STOP. For now assume standard STOP (.W).
            self.registers.pc = self.registers.pc.wrapping_add(4);
            self.state = M68kState::Running;
        }
    }

    pub(crate) fn trap_instruction_vector(trap_immediate: u8) -> ExceptionVector {
        match trap_immediate & 0x0F {
            0 => ExceptionVector::Trap0,
            1 => ExceptionVector::Trap1,
            2 => ExceptionVector::Trap2,
            3 => ExceptionVector::Trap3,
            4 => ExceptionVector::Trap4,
            5 => ExceptionVector::Trap5,
            6 => ExceptionVector::Trap6,
            7 => ExceptionVector::Trap7,
            8 => ExceptionVector::Trap8,
            9 => ExceptionVector::Trap9,
            10 => ExceptionVector::Trap10,
            11 => ExceptionVector::Trap11,
            12 => ExceptionVector::Trap12,
            13 => ExceptionVector::Trap13,
            14 => ExceptionVector::Trap14,
            _ => ExceptionVector::Trap15,
        }
    }

    fn stack_group2_frame_68000(&mut self, pc: u32, sr: u16) -> Result<(), M68kError> {
        self.push_32_ssp(pc)?;
        self.push_16_ssp(sr)?;
        Ok(())
    }

    fn enter_exception_supervisor_state(&mut self) {
        self.registers.status = self.registers.status.with_sys(
            self.registers
                .status
                .sys()
                .with_supervisor_state(true)
                .with_trace_mode(false),
        );
    }

    fn push_16_ssp(&mut self, value: u16) -> Result<(), M68kError> {
        let sp = self.registers.ssp.wrapping_sub(2);
        self.registers.ssp = sp;
        self.bus
            .write_16(Self::mask_address(sp), value)
            .map_err(M68kError::from)
    }

    fn push_32_ssp(&mut self, value: u32) -> Result<(), M68kError> {
        let sp = self.registers.ssp.wrapping_sub(4);
        self.registers.ssp = sp;
        self.bus
            .write_32(Self::mask_address(sp), value)
            .map_err(M68kError::from)
    }

    fn jump_to_vector(&mut self, vector: ExceptionVector) -> Result<(), M68kError> {
        let vector_address = self
            .registers
            .vector_base
            .wrapping_add(vector.table_offset());
        let vector_address = Self::mask_address(vector_address);
        let vector_pc = self.bus.read_32(vector_address)?;
        self.registers.pc = vector_pc;
        Ok(())
    }

    fn exception_cycles_68000(vector: ExceptionVector) -> u8 {
        match vector {
            ExceptionVector::AccessFault | ExceptionVector::AddressError => 50,
            ExceptionVector::IllegalInstruction => 34,
            ExceptionVector::IntegerDivideByZero => 38,
            ExceptionVector::Chk => 40,
            ExceptionVector::Trapv => 34,
            ExceptionVector::PrivilegeViolation
            | ExceptionVector::Trace
            | ExceptionVector::Line1010Emulator
            | ExceptionVector::Line1111Emulator => 34,
            ExceptionVector::UninitializedInterrupt
            | ExceptionVector::SpuriousInterrupt
            | ExceptionVector::InterruptAutovectorLevel1
            | ExceptionVector::InterruptAutovectorLevel2
            | ExceptionVector::InterruptAutovectorLevel3
            | ExceptionVector::InterruptAutovectorLevel4
            | ExceptionVector::InterruptAutovectorLevel5
            | ExceptionVector::InterruptAutovectorLevel6
            | ExceptionVector::InterruptAutovectorLevel7 => 44,
            ExceptionVector::Trap0
            | ExceptionVector::Trap1
            | ExceptionVector::Trap2
            | ExceptionVector::Trap3
            | ExceptionVector::Trap4
            | ExceptionVector::Trap5
            | ExceptionVector::Trap6
            | ExceptionVector::Trap7
            | ExceptionVector::Trap8
            | ExceptionVector::Trap9
            | ExceptionVector::Trap10
            | ExceptionVector::Trap11
            | ExceptionVector::Trap12
            | ExceptionVector::Trap13
            | ExceptionVector::Trap14
            | ExceptionVector::Trap15 => Self::GROUP2_TRAP_CYCLES,
            ExceptionVector::FormatError => 4,
        }
    }
}
