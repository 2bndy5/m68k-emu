use crate::{
    M68k, M68kBus, M68kError,
    instruction::{
        AddressMode, EffectiveAddress, RotateDirection, ShiftRotateMemOpcode, ShiftRotateRegOpcode,
        Size,
    },
};

#[derive(Copy, Clone)]
enum ShiftRotateKind {
    ArithmeticShift,
    LogicalShift,
    RotateWithExtend,
    Rotate,
}

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_as_reg(&mut self, opcode: ShiftRotateRegOpcode) -> Result<u8, M68kError> {
        self.execute_shift_rotate_reg(opcode, ShiftRotateKind::ArithmeticShift)
    }

    pub(crate) fn execute_ls_reg(&mut self, opcode: ShiftRotateRegOpcode) -> Result<u8, M68kError> {
        self.execute_shift_rotate_reg(opcode, ShiftRotateKind::LogicalShift)
    }

    pub(crate) fn execute_rox_reg(
        &mut self,
        opcode: ShiftRotateRegOpcode,
    ) -> Result<u8, M68kError> {
        self.execute_shift_rotate_reg(opcode, ShiftRotateKind::RotateWithExtend)
    }

    pub(crate) fn execute_ro_reg(&mut self, opcode: ShiftRotateRegOpcode) -> Result<u8, M68kError> {
        self.execute_shift_rotate_reg(opcode, ShiftRotateKind::Rotate)
    }

    pub(crate) fn execute_as_mem(&mut self, opcode: ShiftRotateMemOpcode) -> Result<u8, M68kError> {
        self.execute_shift_rotate_mem(opcode, ShiftRotateKind::ArithmeticShift)
    }

    pub(crate) fn execute_ls_mem(&mut self, opcode: ShiftRotateMemOpcode) -> Result<u8, M68kError> {
        self.execute_shift_rotate_mem(opcode, ShiftRotateKind::LogicalShift)
    }

    pub(crate) fn execute_rox_mem(
        &mut self,
        opcode: ShiftRotateMemOpcode,
    ) -> Result<u8, M68kError> {
        self.execute_shift_rotate_mem(opcode, ShiftRotateKind::RotateWithExtend)
    }

    pub(crate) fn execute_ro_mem(&mut self, opcode: ShiftRotateMemOpcode) -> Result<u8, M68kError> {
        self.execute_shift_rotate_mem(opcode, ShiftRotateKind::Rotate)
    }

    fn execute_shift_rotate_reg(
        &mut self,
        opcode: ShiftRotateRegOpcode,
        kind: ShiftRotateKind,
    ) -> Result<u8, M68kError> {
        let bits = opcode.into_bits();
        let direction = opcode.direction();
        let size = match (bits >> 6) & 0b11 {
            0b00 => Size::Byte,
            0b01 => Size::Word,
            0b10 => Size::Long,
            _ => return Err(M68kError::UnsupportedOpCode(bits)),
        };

        let dst_reg = (bits & 0b111) as usize;
        let count_or_reg = ((bits >> 9) & 0b111) as usize;
        let register_count = ((bits >> 5) & 1) != 0;
        let count = if register_count {
            self.registers.data[count_or_reg] & 0x3F
        } else {
            let immediate = count_or_reg as u32;
            if immediate == 0 { 8 } else { immediate }
        };

        let previous = self.registers.status.ccr();
        let source = size.mask_value(self.registers.data[dst_reg]);
        let outcome = apply_shift_rotate(kind, direction, source, &size, count, previous.extend());

        self.registers.data[dst_reg] =
            size.merge_value(self.registers.data[dst_reg], outcome.value);
        self.registers.status = self.registers.status.with_ccr(outcome.ccr(previous));
        self.registers.pc = self.registers.pc.wrapping_add(2);

        let base_cycles = match size {
            Size::Long => 8,
            Size::Byte | Size::Word => 6,
        };

        Ok(base_cycles + ((count as u8) << 1))
    }

    fn execute_shift_rotate_mem(
        &mut self,
        opcode: ShiftRotateMemOpcode,
        kind: ShiftRotateKind,
    ) -> Result<u8, M68kError> {
        let bits = opcode.into_bits();
        let direction = opcode.direction();
        let size = Size::Word;

        let ea = EffectiveAddress::from_bits((bits & 0x3F) as u8);
        let address_mode = ea
            .address_mode()
            .ok_or(M68kError::UnsupportedOpCode(bits))?;

        match address_mode {
            AddressMode::Address(_)
            | AddressMode::AddressWithPostIncrement(_)
            | AddressMode::AddressWithPreDecrement(_)
            | AddressMode::AddressWithDisplacement(_)
            | AddressMode::AddressWithIndex(_)
            | AddressMode::AbsoluteShort
            | AddressMode::AbsoluteLong => {
                let resolved = self.resolve_memory_ea(address_mode, bits, 2, &size, false, true)?;

                if let Some(cycles) = self.raise_shift_rotate_mem_address_error_if_unaligned(
                    resolved.address,
                    bits,
                    address_mode,
                    self.stacked_pc_for_mode(address_mode, &size),
                )? {
                    return Ok(cycles);
                }

                let previous = self.registers.status.ccr();
                let source = self.read_sized_value(resolved.address, &size)?;
                let outcome =
                    apply_shift_rotate(kind, direction, source, &size, 1, previous.extend());

                self.write_sized_value(resolved.address, outcome.value, &size)?;
                self.registers.status = self.registers.status.with_ccr(outcome.ccr(previous));
                self.advance_pc_by_words(resolved.extension_words);
                Ok(8)
            }
            AddressMode::DataRegister(_)
            | AddressMode::AddressRegister(_)
            | AddressMode::PCWithDisplacement
            | AddressMode::PCWithIndex
            | AddressMode::Immediate => Err(M68kError::UnsupportedOpCode(bits)),
        }
    }

    fn raise_shift_rotate_mem_address_error_if_unaligned(
        &mut self,
        address: u32,
        opcode_bits: u16,
        address_mode: AddressMode,
        stacked_pc: u32,
    ) -> Result<Option<u8>, M68kError> {
        self.raise_data_address_error_if_unaligned(
            address,
            &Size::Word,
            opcode_bits,
            address_mode,
            stacked_pc,
            true,
        )
    }
}

struct ShiftRotateOutcome {
    value: u32,
    negative: bool,
    zero: bool,
    overflow: bool,
    carry: Option<bool>,
    extend: Option<bool>,
}

impl ShiftRotateOutcome {
    fn ccr(self, previous: crate::ControlCodeRegister) -> crate::ControlCodeRegister {
        let mut ccr = previous
            .with_negate(self.negative)
            .with_zero(self.zero)
            .with_overflow(self.overflow);

        if let Some(carry) = self.carry {
            ccr = ccr.with_carry(carry);
        }
        if let Some(extend) = self.extend {
            ccr = ccr.with_extend(extend);
        }

        ccr
    }
}

fn apply_shift_rotate(
    kind: ShiftRotateKind,
    direction: RotateDirection,
    source: u32,
    size: &Size,
    count: u32,
    extend_in: bool,
) -> ShiftRotateOutcome {
    let mask = size.mask();
    let sign_mask = size.sign_bit_mask();
    let width = match size {
        Size::Byte => 8u32,
        Size::Word => 16u32,
        Size::Long => 32u32,
    };

    let mut value = source & mask;

    if count == 0 {
        let carry = if matches!(kind, ShiftRotateKind::RotateWithExtend) {
            Some(extend_in)
        } else {
            Some(false)
        };

        return ShiftRotateOutcome {
            value,
            negative: (value & sign_mask) != 0,
            zero: value == 0,
            overflow: false,
            carry,
            extend: None,
        };
    }

    let mut last_out = false;
    let mut overflow = false;

    match kind {
        ShiftRotateKind::ArithmeticShift => match direction {
            RotateDirection::Right => {
                for _ in 0..count {
                    last_out = (value & 1) != 0;
                    let sign = value & sign_mask;
                    value = (value >> 1) | sign;
                    value &= mask;
                }
            }
            RotateDirection::Left => {
                for _ in 0..count {
                    let old_sign = (value & sign_mask) != 0;
                    last_out = old_sign;
                    value = (value << 1) & mask;
                    let new_sign = (value & sign_mask) != 0;
                    overflow |= old_sign != new_sign;
                }
            }
        },
        ShiftRotateKind::LogicalShift => match direction {
            RotateDirection::Right => {
                for _ in 0..count {
                    last_out = (value & 1) != 0;
                    value >>= 1;
                }
            }
            RotateDirection::Left => {
                for _ in 0..count {
                    last_out = (value & sign_mask) != 0;
                    value = (value << 1) & mask;
                }
            }
        },
        ShiftRotateKind::Rotate => match direction {
            RotateDirection::Right => {
                let rotate = count % width;
                if rotate != 0 {
                    value = ((value >> rotate) | (value << (width - rotate))) & mask;
                }
                let carry_bit = (count.wrapping_sub(1)) % width;
                last_out = ((source >> carry_bit) & 1) != 0;
            }
            RotateDirection::Left => {
                let rotate = count % width;
                if rotate != 0 {
                    value = ((value << rotate) | (value >> (width - rotate))) & mask;
                }
                let carry_bit = width - (count % width);
                let carry_bit = if carry_bit == width { 0 } else { carry_bit };
                last_out = ((source >> carry_bit) & 1) != 0;
            }
        },
        ShiftRotateKind::RotateWithExtend => {
            let mut x = extend_in;
            match direction {
                RotateDirection::Right => {
                    for _ in 0..count {
                        let new_x = (value & 1) != 0;
                        value = (value >> 1) | ((x as u32) << (width - 1));
                        value &= mask;
                        x = new_x;
                        last_out = new_x;
                    }
                }
                RotateDirection::Left => {
                    for _ in 0..count {
                        let new_x = (value & sign_mask) != 0;
                        value = ((value << 1) & mask) | (x as u32);
                        x = new_x;
                        last_out = new_x;
                    }
                }
            }
        }
    }

    ShiftRotateOutcome {
        value,
        negative: (value & sign_mask) != 0,
        zero: value == 0,
        overflow,
        carry: Some(last_out),
        extend: if matches!(
            kind,
            ShiftRotateKind::Rotate | ShiftRotateKind::RotateWithExtend
        ) {
            if matches!(kind, ShiftRotateKind::RotateWithExtend) {
                Some(last_out)
            } else {
                None
            }
        } else {
            Some(last_out)
        },
    }
}
