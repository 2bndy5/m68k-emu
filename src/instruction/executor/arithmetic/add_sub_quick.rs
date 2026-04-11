use crate::{
    ControlCodeRegister, M68k, M68kBus, M68kError,
    instruction::{AddSubQuickOpcode, AddressMode, Size},
};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_addq(&mut self, opcode: AddSubQuickOpcode) -> Result<u8, M68kError> {
        self.execute_add_sub_quick(opcode, QuickArithmetic::Add)
    }

    pub(crate) fn execute_subq(&mut self, opcode: AddSubQuickOpcode) -> Result<u8, M68kError> {
        self.execute_add_sub_quick(opcode, QuickArithmetic::Sub)
    }

    fn execute_add_sub_quick(
        &mut self,
        opcode: AddSubQuickOpcode,
        arithmetic: QuickArithmetic,
    ) -> Result<u8, M68kError> {
        let quick_value = quick_immediate(opcode.data()) as u32;
        let extension_words = opcode
            .ea()
            .address_mode()
            .as_ref()
            .map(|mode| mode.extension_word_count())
            .unwrap_or(0);

        match opcode.ea().address_mode() {
            Some(AddressMode::DataRegister(reg)) => {
                let destination = self.registers.data[reg as usize];
                let result = arithmetic.apply(destination, quick_value, &opcode.size());
                self.write_data_register_sized(reg as usize, &opcode.size(), result);
                self.registers.status =
                    self.registers
                        .status
                        .with_ccr(ControlCodeRegister::for_add_sub(
                            matches!(arithmetic, QuickArithmetic::Sub),
                            destination,
                            quick_value,
                            result,
                            &opcode.size(),
                        ));
                self.registers.pc = self.registers.pc.wrapping_add(2);
                Ok(4)
            }
            Some(AddressMode::AddressRegister(reg)) => {
                if matches!(opcode.size(), Size::Byte) {
                    return Err(M68kError::UnsupportedOpCode(opcode.into_bits()));
                }

                let destination = self.registers.addr[reg as usize];
                let result =
                    arithmetic.apply_address_register(destination, quick_value, &opcode.size());
                self.registers.addr[reg as usize] = result;
                self.registers.pc = self.registers.pc.wrapping_add(2);
                Ok(4)
            }
            Some(address_mode) => {
                let address = self.resolve_data_alterable_address(
                    address_mode,
                    opcode.size(),
                    opcode.into_bits(),
                )?;
                let destination = self.read_sized_value(address, &opcode.size())?;
                let result = arithmetic.apply(destination, quick_value, &opcode.size());
                self.write_sized_value(address, result, &opcode.size())?;
                self.registers.status =
                    self.registers
                        .status
                        .with_ccr(ControlCodeRegister::for_add_sub(
                            matches!(arithmetic, QuickArithmetic::Sub),
                            destination,
                            quick_value,
                            result,
                            &opcode.size(),
                        ));
                self.advance_pc_by_words(extension_words);
                Ok(8)
            }
            None => Err(M68kError::UnsupportedOpCode(opcode.into_bits())),
        }
    }

    fn resolve_data_alterable_address(
        &mut self,
        address_mode: AddressMode,
        size: Size,
        opcode_bits: u16,
    ) -> Result<u32, M68kError> {
        let resolved = self.resolve_memory_ea(address_mode, opcode_bits, 2, &size, false, true)?;
        Ok(resolved.address)
    }
}

#[derive(Copy, Clone)]
enum QuickArithmetic {
    Add,
    Sub,
}

impl QuickArithmetic {
    fn apply(self, destination: u32, source: u32, size: &Size) -> u32 {
        match self {
            Self::Add => add_sized(destination, source, size),
            Self::Sub => sub_sized(destination, source, size),
        }
    }

    fn apply_address_register(self, destination: u32, source: u32, size: &Size) -> u32 {
        let source = sign_extend_quick(source, size);
        match self {
            Self::Add => destination.wrapping_add(source),
            Self::Sub => destination.wrapping_sub(source),
        }
    }
}

fn quick_immediate(encoded: u8) -> u8 {
    if encoded == 0 { 8 } else { encoded }
}

fn add_sized(destination: u32, source: u32, size: &Size) -> u32 {
    destination.wrapping_add(source) & size.mask()
}

fn sub_sized(destination: u32, source: u32, size: &Size) -> u32 {
    destination.wrapping_sub(source) & size.mask()
}

fn sign_extend_quick(value: u32, size: &Size) -> u32 {
    match size {
        Size::Byte => value as i8 as u32,
        Size::Word => value as i16 as u32,
        Size::Long => value,
    }
}
