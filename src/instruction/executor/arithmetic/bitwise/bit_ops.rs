use crate::{
    M68k, M68kBus, M68kError,
    instruction::{AddressMode, DynamicBitEaOpcode, Size, StaticBitEaOpcode},
};

#[derive(Copy, Clone)]
enum BitOpKind {
    Test,
    Change,
    Clear,
    Set,
}

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_btst_dynamic(
        &mut self,
        opcode: DynamicBitEaOpcode,
    ) -> Result<u8, M68kError> {
        self.execute_dynamic_bit_ea(opcode, BitOpKind::Test)
    }

    pub(crate) fn execute_bchg_dynamic(
        &mut self,
        opcode: DynamicBitEaOpcode,
    ) -> Result<u8, M68kError> {
        self.execute_dynamic_bit_ea(opcode, BitOpKind::Change)
    }

    pub(crate) fn execute_bclr_dynamic(
        &mut self,
        opcode: DynamicBitEaOpcode,
    ) -> Result<u8, M68kError> {
        self.execute_dynamic_bit_ea(opcode, BitOpKind::Clear)
    }

    pub(crate) fn execute_bset_dynamic(
        &mut self,
        opcode: DynamicBitEaOpcode,
    ) -> Result<u8, M68kError> {
        self.execute_dynamic_bit_ea(opcode, BitOpKind::Set)
    }

    pub(crate) fn execute_btst_static(
        &mut self,
        opcode: StaticBitEaOpcode,
    ) -> Result<u8, M68kError> {
        self.execute_static_bit_ea(opcode, BitOpKind::Test)
    }

    pub(crate) fn execute_bchg_static(
        &mut self,
        opcode: StaticBitEaOpcode,
    ) -> Result<u8, M68kError> {
        self.execute_static_bit_ea(opcode, BitOpKind::Change)
    }

    pub(crate) fn execute_bclr_static(
        &mut self,
        opcode: StaticBitEaOpcode,
    ) -> Result<u8, M68kError> {
        self.execute_static_bit_ea(opcode, BitOpKind::Clear)
    }

    pub(crate) fn execute_bset_static(
        &mut self,
        opcode: StaticBitEaOpcode,
    ) -> Result<u8, M68kError> {
        self.execute_static_bit_ea(opcode, BitOpKind::Set)
    }

    fn execute_dynamic_bit_ea(
        &mut self,
        opcode: DynamicBitEaOpcode,
        bit_op: BitOpKind,
    ) -> Result<u8, M68kError> {
        let bit_number = self.registers.data[opcode.data_reg() as usize];
        self.execute_bit_ea_common(
            opcode.ea().address_mode(),
            bit_number,
            bit_op,
            opcode.into_bits(),
            2,
        )
    }

    fn execute_static_bit_ea(
        &mut self,
        opcode: StaticBitEaOpcode,
        bit_op: BitOpKind,
    ) -> Result<u8, M68kError> {
        let bit_number = self.bus.read_16(self.registers.pc.wrapping_add(2))? as u32;
        self.execute_bit_ea_common(
            opcode.ea().address_mode(),
            bit_number,
            bit_op,
            opcode.into_bits() as u16,
            4,
        )
    }

    fn execute_bit_ea_common(
        &mut self,
        address_mode: Option<AddressMode>,
        bit_number: u32,
        bit_op: BitOpKind,
        opcode_bits: u16,
        extension_offset: u32,
    ) -> Result<u8, M68kError> {
        let address_mode = address_mode.ok_or(M68kError::UnsupportedOpCode(opcode_bits))?;

        match address_mode {
            AddressMode::DataRegister(reg) => {
                let index = reg as usize;
                let original = self.registers.data[index];
                let bit = bit_number & 31;
                let tested_set = ((original >> bit) & 1) != 0;
                self.update_bit_zero_flag(tested_set);

                if let Some(result) = bit_op.apply(original, bit) {
                    self.registers.data[index] = result;
                }

                self.registers.pc = self.registers.pc.wrapping_add(extension_offset);
                Ok(bit_op.cycles_data_register())
            }
            AddressMode::Address(_)
            | AddressMode::AddressWithPostIncrement(_)
            | AddressMode::AddressWithPreDecrement(_)
            | AddressMode::AddressWithDisplacement(_)
            | AddressMode::AddressWithIndex(_)
            | AddressMode::AbsoluteShort
            | AddressMode::AbsoluteLong
            | AddressMode::PCWithDisplacement
            | AddressMode::PCWithIndex => {
                let allow_pc_relative = matches!(bit_op, BitOpKind::Test);
                let resolved = self.resolve_memory_ea(
                    address_mode,
                    opcode_bits,
                    extension_offset,
                    &Size::Byte,
                    allow_pc_relative,
                    true,
                )?;

                let original = self.read_sized_value(resolved.address, &Size::Byte)?;
                let bit = bit_number & 7;
                let tested_set = ((original >> bit) & 1) != 0;
                self.update_bit_zero_flag(tested_set);

                if let Some(result) = bit_op.apply(original, bit) {
                    self.write_sized_value(resolved.address, result, &Size::Byte)?;
                }

                self.registers.pc = self
                    .registers
                    .pc
                    .wrapping_add(extension_offset + (resolved.extension_words * 2));
                Ok(bit_op.cycles_memory())
            }
            AddressMode::Immediate if matches!(bit_op, BitOpKind::Test) => {
                let value = self
                    .bus
                    .read_16(self.registers.pc.wrapping_add(extension_offset))?
                    as u32;
                let bit = bit_number & 7;
                let tested_set = ((value >> bit) & 1) != 0;
                self.update_bit_zero_flag(tested_set);
                self.registers.pc = self.registers.pc.wrapping_add(extension_offset + 2);
                Ok(bit_op.cycles_memory())
            }
            AddressMode::AddressRegister(_) | AddressMode::Immediate => {
                Err(M68kError::UnsupportedOpCode(opcode_bits))
            }
        }
    }

    fn update_bit_zero_flag(&mut self, tested_set: bool) {
        let ccr = self.registers.status.ccr();
        self.registers.status = self.registers.status.with_ccr(ccr.with_zero(!tested_set));
    }
}

impl BitOpKind {
    fn apply(self, value: u32, bit: u32) -> Option<u32> {
        let mask = 1u32 << bit;
        match self {
            Self::Test => None,
            Self::Change => Some(value ^ mask),
            Self::Clear => Some(value & !mask),
            Self::Set => Some(value | mask),
        }
    }

    fn cycles_data_register(&self) -> u8 {
        match self {
            Self::Test => 6,
            Self::Change | Self::Clear | Self::Set => 8,
        }
    }

    fn cycles_memory(&self) -> u8 {
        match self {
            Self::Test => 8,
            Self::Change | Self::Clear | Self::Set => 12,
        }
    }
}
