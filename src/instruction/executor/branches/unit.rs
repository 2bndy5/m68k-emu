use crate::{
    ControlCodeRegister, M68k, M68kBus, M68kError, StatusRegister, exception::ExceptionVector,
    state::M68kState,
};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    const RESET_CYCLES_68000: u8 = 132;
    const NOP_CYCLES_68000: u8 = 4;
    const STOP_CYCLES_68000: u8 = 4;
    const RTE_CYCLES_68000: u8 = 20;
    const RTS_CYCLES_68000: u8 = 16;
    const RTR_CYCLES_68000: u8 = 20;
    const RETURN_PC_ADDRESS_ERROR_BASE: u8 = 0x70;
    const FUNCTION_CODE_SUPERVISOR_PROGRAM: u8 = 0x06;
    const FUNCTION_CODE_USER_PROGRAM: u8 = 0x02;
    const RTE_OPCODE: u16 = 0x4E73;
    const RTS_OPCODE: u16 = 0x4E75;
    const RTR_OPCODE: u16 = 0x4E77;

    pub(crate) fn execute_illegal(&mut self) -> Result<u8, M68kError> {
        self.raise_group2_exception(ExceptionVector::IllegalInstruction, self.registers.pc)
    }

    pub(crate) fn execute_line_a(&mut self) -> Result<u8, M68kError> {
        self.raise_group2_exception(ExceptionVector::Line1010Emulator, self.registers.pc)
    }

    pub(crate) fn execute_reset(&mut self) -> Result<u8, M68kError> {
        if !self.registers.status.sys().supervisor_state() {
            return self.raise_privilege_violation(self.registers.pc);
        }

        self.registers.pc = self.registers.pc.wrapping_add(2);
        Ok(Self::RESET_CYCLES_68000)
    }

    pub(crate) fn execute_nop(&mut self) -> Result<u8, M68kError> {
        self.registers.pc = self.registers.pc.wrapping_add(2);
        Ok(Self::NOP_CYCLES_68000)
    }

    pub(crate) fn execute_stop(&mut self) -> Result<u8, M68kError> {
        if !self.registers.status.sys().supervisor_state() {
            return self.raise_privilege_violation(self.registers.pc);
        }

        // Technically we should increment PC to the next instruction (4 bytes ahead),
        // but our test fixtures (similar to WinUAE behavior) expect the PC to remain.
        // The PC will be advanced when the execution is resumed, which matches WinUAE behavior.
        // See `M68k::resume_stopped()`.
        let sr = self.bus.read_16(self.registers.pc.wrapping_add(2))?;
        self.registers.status = StatusRegister::from_bits_68000(sr);
        self.state = M68kState::Stopped;
        Ok(Self::STOP_CYCLES_68000)
    }

    pub(crate) fn execute_rte(&mut self) -> Result<u8, M68kError> {
        if !self.registers.status.sys().supervisor_state() {
            return self.raise_privilege_violation(self.registers.pc);
        }

        let ssp = self.registers.ssp;
        let restored_sr = self.bus.read_16(Self::mask_address(ssp))?;
        let restored_pc = self.bus.read_32(Self::mask_address(ssp.wrapping_add(2)))?;

        self.registers.ssp = ssp.wrapping_add(6);
        self.registers.status = StatusRegister::from_bits_68000(restored_sr);

        if (restored_pc & 1) != 0 {
            return self.raise_program_counter_address_error(
                restored_pc,
                Self::RTE_OPCODE,
                Self::RETURN_PC_ADDRESS_ERROR_BASE,
                self.registers.pc.wrapping_add(2),
            );
        }

        self.registers.pc = restored_pc;
        Ok(Self::RTE_CYCLES_68000)
    }

    pub(crate) fn execute_rts(&mut self) -> Result<u8, M68kError> {
        let stack_pointer = self.read_address_register(7);
        let restored_pc = self.bus.read_32(Self::mask_address(stack_pointer))?;
        self.write_address_register(7, stack_pointer.wrapping_add(4));

        if (restored_pc & 1) != 0 {
            return self.raise_program_counter_address_error(
                restored_pc,
                Self::RTS_OPCODE,
                Self::RETURN_PC_ADDRESS_ERROR_BASE,
                self.registers.pc.wrapping_add(2),
            );
        }

        self.registers.pc = restored_pc;
        Ok(Self::RTS_CYCLES_68000)
    }

    pub(crate) fn execute_trapv(&mut self) -> Result<u8, M68kError> {
        if self.registers.status.ccr().overflow() {
            let stacked_pc = self.registers.pc.wrapping_add(2);
            return self.raise_group2_exception(ExceptionVector::Trapv, stacked_pc);
        }

        self.registers.pc = self.registers.pc.wrapping_add(2);
        Ok(4)
    }

    pub(crate) fn execute_rtr(&mut self) -> Result<u8, M68kError> {
        let stack_pointer = self.read_address_register(7);
        let restored_ccr = self.bus.read_16(Self::mask_address(stack_pointer))? as u8;
        let restored_pc = self
            .bus
            .read_32(Self::mask_address(stack_pointer.wrapping_add(2)))?;
        self.write_address_register(7, stack_pointer.wrapping_add(6));
        self.registers.status = self
            .registers
            .status
            .with_ccr(ControlCodeRegister::from_masked_bits(restored_ccr));

        if (restored_pc & 1) != 0 {
            return self.raise_program_counter_address_error(
                restored_pc,
                Self::RTR_OPCODE,
                Self::RETURN_PC_ADDRESS_ERROR_BASE,
                self.registers.pc.wrapping_add(2),
            );
        }

        self.registers.pc = restored_pc;
        Ok(Self::RTR_CYCLES_68000)
    }

    fn raise_program_counter_address_error(
        &mut self,
        fault_address: u32,
        instruction: u16,
        base: u8,
        stacked_pc: u32,
    ) -> Result<u8, M68kError> {
        let function_code = if self.registers.status.sys().supervisor_state() {
            Self::FUNCTION_CODE_SUPERVISOR_PROGRAM
        } else {
            Self::FUNCTION_CODE_USER_PROGRAM
        };

        self.raise_address_error_with_custom_ssw(
            fault_address,
            instruction,
            base | function_code,
            stacked_pc,
        )?;

        Ok(Self::ADDRESS_ERROR_CYCLES)
    }
}
