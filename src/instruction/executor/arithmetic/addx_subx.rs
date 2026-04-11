use crate::{
    ControlCodeRegister, M68k, M68kBus, M68kError,
    instruction::{AddxSubxOpcode, ArithmeticExtendMode, Size},
};

use super::{address_error_size_base, is_unaligned_word_long};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_subx(&mut self, opcode: AddxSubxOpcode) -> Result<u8, M68kError> {
        self.execute_add_sub_x(opcode, ExtendArithmetic::Sub)
    }

    pub(crate) fn execute_addx(&mut self, opcode: AddxSubxOpcode) -> Result<u8, M68kError> {
        self.execute_add_sub_x(opcode, ExtendArithmetic::Add)
    }

    fn execute_add_sub_x(
        &mut self,
        opcode: AddxSubxOpcode,
        arithmetic: ExtendArithmetic,
    ) -> Result<u8, M68kError> {
        let size = opcode.size();
        let previous_zero = self.registers.status.ccr().zero();
        let extend = self.registers.status.ccr().extend();

        match opcode.mode() {
            ArithmeticExtendMode::DataRegister => {
                let src_index = opcode.src_reg() as usize;
                let dst_index = opcode.dst_reg() as usize;

                let source = size.mask_value(self.registers.data[src_index]);
                let destination_raw = self.registers.data[dst_index];
                let destination = size.mask_value(destination_raw);

                let result = arithmetic.result(source, destination, extend, &size, previous_zero);
                self.write_data_register_sized(dst_index, &size, result.value);
                self.registers.status = self.registers.status.with_ccr(result.ccr);
                self.registers.pc = self.registers.pc.wrapping_add(2);

                Ok(add_subx_register_cycles(&size))
            }
            ArithmeticExtendMode::PreDecrementAddressRegister => {
                let src_index = opcode.src_reg() as usize;
                let dst_index = opcode.dst_reg() as usize;
                let opcode_bits = opcode.into_bits();

                if size == Size::Long {
                    let source_step = size.address_offset(opcode.src_reg());
                    let src_addr = self
                        .read_address_register(src_index)
                        .wrapping_sub(source_step);

                    if let Some(cycles) = self.raise_addx_subx_address_error_if_unaligned(
                        src_addr,
                        &size,
                        opcode_bits,
                    )? {
                        return Ok(cycles);
                    }

                    let source = self.read_sized_value(src_addr, &size)?;
                    self.write_address_register(src_index, src_addr);

                    let dst_step = size.address_offset(opcode.dst_reg());
                    let dst_addr = self.read_address_register(dst_index).wrapping_sub(dst_step);

                    if let Some(cycles) = self.raise_addx_subx_address_error_if_unaligned(
                        dst_addr,
                        &size,
                        opcode_bits,
                    )? {
                        return Ok(cycles);
                    }

                    let destination = self.read_sized_value(dst_addr, &size)?;
                    self.write_address_register(dst_index, dst_addr);

                    let result =
                        arithmetic.result(source, destination, extend, &size, previous_zero);

                    self.write_sized_value(dst_addr, result.value, &size)?;
                    self.registers.status = self.registers.status.with_ccr(result.ccr);
                    self.registers.pc = self.registers.pc.wrapping_add(2);

                    return Ok(add_subx_memory_cycles(&size));
                }

                let source_step = size.address_offset(opcode.src_reg());
                let src_addr = self
                    .read_address_register(src_index)
                    .wrapping_sub(source_step);
                self.write_address_register(src_index, src_addr);

                if let Some(cycles) =
                    self.raise_addx_subx_address_error_if_unaligned(src_addr, &size, opcode_bits)?
                {
                    return Ok(cycles);
                }

                let source = self.read_sized_value(src_addr, &size)?;

                let dst_step = size.address_offset(opcode.dst_reg());
                let dst_addr = self.read_address_register(dst_index).wrapping_sub(dst_step);
                self.write_address_register(dst_index, dst_addr);

                if let Some(cycles) =
                    self.raise_addx_subx_address_error_if_unaligned(dst_addr, &size, opcode_bits)?
                {
                    return Ok(cycles);
                }

                let destination = self.read_sized_value(dst_addr, &size)?;
                let result = arithmetic.result(source, destination, extend, &size, previous_zero);

                self.write_sized_value(dst_addr, result.value, &size)?;
                self.registers.status = self.registers.status.with_ccr(result.ccr);
                self.registers.pc = self.registers.pc.wrapping_add(2);

                Ok(add_subx_memory_cycles(&size))
            }
        }
    }

    fn raise_addx_subx_address_error_if_unaligned(
        &mut self,
        address: u32,
        size: &Size,
        opcode_bits: u16,
    ) -> Result<Option<u8>, M68kError> {
        if !is_unaligned_word_long(address, size) {
            return Ok(None);
        }

        let ssw_base = address_error_size_base(size);
        let stacked_fault_address = if matches!(size, Size::Long) {
            address.wrapping_add(2)
        } else {
            address
        };

        self.raise_address_error_with_custom_ssw(
            stacked_fault_address,
            opcode_bits,
            ssw_base | self.address_error_data_function_code(),
            self.registers.pc.wrapping_add(4),
        )?;

        Ok(Some(Self::ADDRESS_ERROR_CYCLES))
    }
}

#[derive(Copy, Clone)]
enum ExtendArithmetic {
    Add,
    Sub,
}

impl ExtendArithmetic {
    fn result(
        self,
        source: u32,
        destination: u32,
        extend: bool,
        size: &Size,
        previous_zero: bool,
    ) -> AddSubxResult {
        match self {
            Self::Add => addx_result(source, destination, extend, size, previous_zero),
            Self::Sub => subx_result(source, destination, extend, size, previous_zero),
        }
    }
}

struct AddSubxResult {
    value: u32,
    ccr: ControlCodeRegister,
}

fn addx_result(
    source: u32,
    destination: u32,
    extend: bool,
    size: &Size,
    previous_zero: bool,
) -> AddSubxResult {
    let mask = size.mask();
    let sign = size.sign_bit_mask();
    let lhs = (destination & mask) as u64;
    let rhs = (source & mask) as u64;
    let extend = extend as u64;
    let rhs_with_extend = rhs + extend;
    let sum = lhs + rhs_with_extend;
    let result = (sum as u32) & mask;
    let carry = sum > mask as u64;
    let source_masked = source & mask;
    let overflow = ((!((lhs as u32) ^ source_masked) & ((lhs as u32) ^ result)) & sign) != 0;
    let zero = if result == 0 { previous_zero } else { false };

    AddSubxResult {
        value: result,
        ccr: ControlCodeRegister::new()
            .with_negate((result & sign) != 0)
            .with_zero(zero)
            .with_overflow(overflow)
            .with_carry(carry)
            .with_extend(carry),
    }
}

fn subx_result(
    source: u32,
    destination: u32,
    extend: bool,
    size: &Size,
    previous_zero: bool,
) -> AddSubxResult {
    let mask = size.mask();
    let sign = size.sign_bit_mask();
    let lhs = (destination & mask) as u64;
    let rhs = (source & mask) as u64;
    let extend = extend as u64;
    let rhs_with_extend = rhs + extend;
    let result = (lhs.wrapping_sub(rhs_with_extend) as u32) & mask;
    let borrow = rhs_with_extend > lhs;
    let source_masked = source & mask;
    let overflow = (((lhs as u32 ^ source_masked) & (lhs as u32 ^ result)) & sign) != 0;
    let zero = if result == 0 { previous_zero } else { false };

    AddSubxResult {
        value: result,
        ccr: ControlCodeRegister::new()
            .with_negate((result & sign) != 0)
            .with_zero(zero)
            .with_overflow(overflow)
            .with_carry(borrow)
            .with_extend(borrow),
    }
}

fn add_subx_register_cycles(size: &Size) -> u8 {
    match size {
        Size::Long => 8,
        Size::Byte | Size::Word => 4,
    }
}

fn add_subx_memory_cycles(size: &Size) -> u8 {
    match size {
        Size::Long => 30,
        Size::Byte | Size::Word => 18,
    }
}
