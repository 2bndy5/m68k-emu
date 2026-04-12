use crate::{
    ControlCodeRegister, M68k, M68kBus, M68kError,
    instruction::{AddressMode, ImmediateEaOpcode, Size},
};

use super::cycles_by_size_memory;

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_ori(&mut self, opcode: ImmediateEaOpcode) -> Result<u8, M68kError> {
        self.execute_immediate_logic(opcode, |dst, imm, size| (dst | imm) & size.mask())
    }

    pub(crate) fn execute_andi(&mut self, opcode: ImmediateEaOpcode) -> Result<u8, M68kError> {
        self.execute_immediate_logic(opcode, |dst, imm, size| (dst & imm) & size.mask())
    }

    pub(crate) fn execute_subi(&mut self, opcode: ImmediateEaOpcode) -> Result<u8, M68kError> {
        self.execute_addi_subi(opcode, ImmediateArithmetic::Sub)
    }

    pub(crate) fn execute_addi(&mut self, opcode: ImmediateEaOpcode) -> Result<u8, M68kError> {
        self.execute_addi_subi(opcode, ImmediateArithmetic::Add)
    }

    pub(crate) fn execute_eori(&mut self, opcode: ImmediateEaOpcode) -> Result<u8, M68kError> {
        self.execute_immediate_logic(opcode, |dst, imm, size| (dst ^ imm) & size.mask())
    }

    pub(crate) fn execute_cmpi(&mut self, opcode: ImmediateEaOpcode) -> Result<u8, M68kError> {
        self.execute_immediate_compare(opcode)
    }

    fn execute_immediate_logic<F>(
        &mut self,
        opcode: ImmediateEaOpcode,
        op: F,
    ) -> Result<u8, M68kError>
    where
        F: Fn(u32, u32, &Size) -> u32,
    {
        let size = opcode.size();
        let ea_mode = opcode.ea().address_mode()?;
        let opcode_bits = opcode.into_bits() as u16;

        let immediate = self.read_immediate_operand(&size)?;
        let immediate_extension_words = size.immediate_extension_words();

        match ea_mode {
            AddressMode::DataRegister(reg) => {
                let index = reg as usize;
                let destination_raw = self.registers.data[index];
                let destination = size.mask_value(destination_raw);
                let result = op(destination, immediate, &size);

                self.write_data_register_sized(index, &size, result);
                self.registers.status =
                    self.registers
                        .status
                        .with_ccr(ControlCodeRegister::for_logic(
                            self.registers.status.ccr(),
                            result,
                            &size,
                        ));
                self.advance_pc_by_words(immediate_extension_words);

                Ok(cycles_for_immediate(&size, false))
            }
            address_mode => {
                let extension_offset = 2 + immediate_extension_words * 2;
                let resolved = self.resolve_memory_ea(
                    address_mode,
                    opcode_bits,
                    extension_offset,
                    &size,
                    false,
                    true,
                )?;
                let address = resolved.address;

                let destination = self.read_sized_value(address, &size)?;
                let result = op(destination, immediate, &size);
                self.write_sized_value(address, result, &size)?;
                self.registers.status =
                    self.registers
                        .status
                        .with_ccr(ControlCodeRegister::for_logic(
                            self.registers.status.ccr(),
                            result,
                            &size,
                        ));

                self.advance_pc_by_words(immediate_extension_words + resolved.extension_words);

                Ok(cycles_for_immediate(&size, true))
            }
        }
    }

    fn execute_immediate_compare(&mut self, opcode: ImmediateEaOpcode) -> Result<u8, M68kError> {
        let size = opcode.size();
        let ea_mode = opcode.ea().address_mode()?;
        let opcode_bits = opcode.into_bits() as u16;

        let immediate = self.read_immediate_operand(&size)?;
        let immediate_extension_words = size.immediate_extension_words();

        match ea_mode {
            AddressMode::DataRegister(reg) => {
                let index = reg as usize;
                let destination_raw = self.registers.data[index];
                let destination = size.mask_value(destination_raw);
                let result = destination.wrapping_sub(immediate) & size.mask();

                self.registers.status =
                    self.registers
                        .status
                        .with_ccr(ControlCodeRegister::for_compare(
                            self.registers.status.ccr(),
                            destination,
                            immediate,
                            result,
                            &size,
                        ));
                self.advance_pc_by_words(immediate_extension_words);

                Ok(cycles_for_immediate(&size, false))
            }
            address_mode => {
                let extension_offset = 2 + immediate_extension_words * 2;
                let resolved = self.resolve_memory_ea(
                    address_mode,
                    opcode_bits,
                    extension_offset,
                    &size,
                    false,
                    true,
                )?;
                let address = resolved.address;

                let destination = self.read_sized_value(address, &size)?;
                let result = destination.wrapping_sub(immediate) & size.mask();

                self.registers.status =
                    self.registers
                        .status
                        .with_ccr(ControlCodeRegister::for_compare(
                            self.registers.status.ccr(),
                            destination,
                            immediate,
                            result,
                            &size,
                        ));

                self.advance_pc_by_words(immediate_extension_words + resolved.extension_words);

                Ok(cycles_for_immediate(&size, true))
            }
        }
    }

    fn execute_addi_subi(
        &mut self,
        opcode: ImmediateEaOpcode,
        arithmetic: ImmediateArithmetic,
    ) -> Result<u8, M68kError> {
        let size = opcode.size();
        let ea_mode = opcode.ea().address_mode()?;
        let opcode_bits = opcode.into_bits() as u16;

        // Read immediate operand
        let immediate = self.read_immediate_operand(&size)?;
        let immediate_extension_words = size.immediate_extension_words();

        // Resolve destination and perform operation
        match ea_mode {
            AddressMode::DataRegister(reg) => {
                let index = reg as usize;
                let destination_raw = self.registers.data[index];
                let destination = size.mask_value(destination_raw);
                let result = arithmetic.apply(destination, immediate, &size);

                self.write_data_register_sized(index, &size, result);
                self.registers.status =
                    self.registers
                        .status
                        .with_ccr(ControlCodeRegister::for_add_sub(
                            matches!(arithmetic, ImmediateArithmetic::Sub),
                            destination,
                            immediate,
                            result,
                            &size,
                        ));
                self.advance_pc_by_words(immediate_extension_words);

                Ok(cycles_for_immediate(&size, false))
            }
            address_mode => {
                let extension_offset = 2 + immediate_extension_words * 2;
                let resolved = self.resolve_memory_ea(
                    address_mode,
                    opcode_bits,
                    extension_offset,
                    &size,
                    false,
                    true,
                )?;
                let address = resolved.address;

                let destination = self.read_sized_value(address, &size)?;
                let result = arithmetic.apply(destination, immediate, &size);
                self.write_sized_value(address, result, &size)?;
                self.registers.status =
                    self.registers
                        .status
                        .with_ccr(ControlCodeRegister::for_add_sub(
                            matches!(arithmetic, ImmediateArithmetic::Sub),
                            destination,
                            immediate,
                            result,
                            &size,
                        ));

                self.advance_pc_by_words(immediate_extension_words + resolved.extension_words);

                Ok(cycles_for_immediate(&size, true))
            }
        }
    }

    fn read_immediate_operand(&mut self, size: &Size) -> Result<u32, M68kError> {
        match size {
            Size::Byte => Ok(self.bus.read_16(self.registers.pc.wrapping_add(2))? as u32 & 0xFF),
            Size::Word => Ok(self.bus.read_16(self.registers.pc.wrapping_add(2))? as u32),
            Size::Long => Ok(self.bus.read_32(self.registers.pc.wrapping_add(2))?),
        }
    }
}

/// Module-local helper for immediate operations where timing constants
/// are always (8,12,16,20).
fn cycles_for_immediate(size: &Size, memory_access: bool) -> u8 {
    cycles_by_size_memory(size, memory_access, 8, 12, 16, 20)
}

#[derive(Copy, Clone)]
enum ImmediateArithmetic {
    Add,
    Sub,
}

impl ImmediateArithmetic {
    fn apply(self, destination: u32, immediate: u32, size: &Size) -> u32 {
        match self {
            Self::Add => destination.wrapping_add(immediate) & size.mask(),
            Self::Sub => destination.wrapping_sub(immediate) & size.mask(),
        }
    }
}
