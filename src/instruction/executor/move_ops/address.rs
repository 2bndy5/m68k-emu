use crate::{M68k, M68kBus, M68kError, instruction::AddressOpCode};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    const UNLINK_OPCODE_BASE: u16 = 0x4E58;
    const UNLINK_ADDRESS_ERROR_BASE: u8 = 0x50;
    const FUNCTION_CODE_SUPERVISOR_DATA: u8 = 0x05;
    const FUNCTION_CODE_USER_DATA: u8 = 0x01;

    pub(crate) fn execute_swap(&mut self, opcode: AddressOpCode) -> Result<u8, M68kError> {
        let reg = opcode.reg() as usize;
        let value = self.registers.data[reg];
        // Swap the two 16-bit halves of the register
        let high = (value >> 16) & 0xFFFF;
        let low = value & 0xFFFF;
        let result = (low << 16) | high;

        self.registers.data[reg] = result;
        // Update condition codes based on result
        self.registers.status =
            self.registers
                .status
                .with_ccr(crate::ControlCodeRegister::for_logic(
                    self.registers.status.ccr(),
                    result,
                    &crate::instruction::Size::Long,
                ));
        self.registers.pc = self.registers.pc.wrapping_add(2);
        Ok(4)
    }

    pub(crate) fn execute_link(&mut self, opcode: AddressOpCode) -> Result<u8, M68kError> {
        let reg = opcode.reg() as usize;
        let displacement = self
            .bus
            .read_16(Self::mask_address(self.registers.pc.wrapping_add(2)))?
            as i16 as i32 as u32;

        // Push current A7 to stack
        let stack_pointer = self.read_address_register(7).wrapping_sub(4);
        let addr_reg_value = self.read_address_register(reg);
        self.bus
            .write_32(Self::mask_address(stack_pointer), addr_reg_value)?;

        // Copy A7 to An
        self.write_address_register(reg, stack_pointer);

        // LINK allocates the frame by adding the signed displacement.
        let new_sp = stack_pointer.wrapping_add(displacement);
        self.write_address_register(7, new_sp);

        self.registers.pc = self.registers.pc.wrapping_add(4);
        Ok(16)
    }

    pub(crate) fn execute_unlink(&mut self, opcode: AddressOpCode) -> Result<u8, M68kError> {
        let reg = opcode.reg() as usize;
        let addr_reg_value = self.read_address_register(reg);

        if (addr_reg_value & 1) != 0 {
            let function_code = if self.registers.status.sys().supervisor_state() {
                Self::FUNCTION_CODE_SUPERVISOR_DATA
            } else {
                Self::FUNCTION_CODE_USER_DATA
            };

            self.raise_address_error_with_custom_ssw(
                addr_reg_value,
                Self::UNLINK_OPCODE_BASE | (opcode.into_bits() as u16),
                Self::UNLINK_ADDRESS_ERROR_BASE | function_code,
                self.registers.pc.wrapping_add(4),
            )?;

            return Ok(Self::ADDRESS_ERROR_CYCLES);
        }

        if reg == 7 {
            let restored_value = self.bus.read_32(Self::mask_address(addr_reg_value))?;
            self.write_address_register(7, restored_value);
            self.registers.pc = self.registers.pc.wrapping_add(2);
            return Ok(12);
        }

        // Copy An to A7.
        self.write_address_register(7, addr_reg_value);

        // Pop A7 and restore An
        let sp = self.read_address_register(7);
        let restored_value = self.bus.read_32(Self::mask_address(sp))?;
        self.write_address_register(reg, restored_value);

        let new_sp = sp.wrapping_add(4);
        self.write_address_register(7, new_sp);

        self.registers.pc = self.registers.pc.wrapping_add(2);
        Ok(12)
    }
}
