use crate::{
    ControlCodeRegister, M68k, M68kBus, M68kError,
    instruction::{AddressMode, CmpMOpCode, Size},
};

use super::{ExecutorFlow, address_error_size_base, is_unaligned_word_long};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_cmp_m(&mut self, opcode: CmpMOpCode) -> Result<u8, M68kError> {
        let opcode_bits = opcode.into_bits();
        let size = opcode.size();
        let Some(AddressMode::AddressRegister(source_reg)) = opcode.ea().address_mode() else {
            return Err(M68kError::UnsupportedOpCode(opcode_bits));
        };
        let destination_reg = opcode.reg_other();

        let source_register_index = source_reg as usize;
        let source_address = self.read_address_register(source_register_index);
        let source = match self.read_cmp_m_memory_operand(source_address, &size, opcode_bits)? {
            ExecutorFlow::Completed(value) => value,
            ExecutorFlow::AddressError(cycles) => {
                if matches!(size, Size::Word | Size::Long) {
                    let step = 2;
                    self.write_address_register(
                        source_register_index,
                        source_address.wrapping_add(step),
                    );
                }
                return Ok(cycles);
            }
        };
        let source_step = size.address_offset(source_reg);
        self.write_address_register(
            source_register_index,
            source_address.wrapping_add(source_step),
        );

        let destination_register_index = destination_reg as usize;
        let destination_address = self.read_address_register(destination_register_index);
        let destination =
            match self.read_cmp_m_memory_operand(destination_address, &size, opcode_bits)? {
                ExecutorFlow::Completed(value) => value,
                ExecutorFlow::AddressError(cycles) => return Ok(cycles),
            };
        let destination_step = size.address_offset(destination_reg);
        self.write_address_register(
            destination_register_index,
            destination_address.wrapping_add(destination_step),
        );

        let result = destination.wrapping_sub(source) & size.mask();
        self.registers.status = self
            .registers
            .status
            .with_ccr(ControlCodeRegister::for_compare(
                self.registers.status.ccr(),
                destination,
                source,
                result,
                &size,
            ));
        self.registers.pc = self.registers.pc.wrapping_add(2);

        Ok(match size {
            Size::Byte | Size::Word => 12,
            Size::Long => 20,
        })
    }

    fn read_cmp_m_memory_operand(
        &mut self,
        address: u32,
        size: &Size,
        opcode_bits: u16,
    ) -> Result<ExecutorFlow<u32>, M68kError> {
        self.read_memory_operand_with_address_error(address, size, |cpu| {
            cpu.raise_cmp_m_address_error_if_unaligned(address, size, opcode_bits)
        })
    }

    fn raise_cmp_m_address_error_if_unaligned(
        &mut self,
        address: u32,
        size: &Size,
        opcode_bits: u16,
    ) -> Result<Option<u8>, M68kError> {
        if !is_unaligned_word_long(address, size) {
            return Ok(None);
        }

        let ssw_low = address_error_size_base(size) | self.address_error_data_function_code();

        self.raise_address_error_with_custom_ssw(
            address,
            opcode_bits,
            ssw_low,
            self.registers.pc.wrapping_add(4),
        )?;

        Ok(Some(Self::ADDRESS_ERROR_CYCLES))
    }
}
