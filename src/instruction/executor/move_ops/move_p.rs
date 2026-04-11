use crate::{
    M68k, M68kBus, M68kError,
    instruction::{MoveDirection, MovePOpcode, Size},
};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_move_p(&mut self, opcode: MovePOpcode) -> Result<u8, M68kError> {
        let data_reg = opcode.data_reg() as usize;
        let addr_reg = opcode.addr_reg() as usize;

        // Displacement is the extension word following the opcode.
        let displacement = self.bus.read_16(self.registers.pc.wrapping_add(2))? as i16 as u32;
        let base = Self::mask_address(
            self.read_address_register(addr_reg)
                .wrapping_add(displacement),
        );

        let cycles = match opcode.direction() {
            MoveDirection::RegisterToMemory => {
                let value = self.registers.data[data_reg];
                match opcode.size() {
                    Size::Word => {
                        self.bus.write_8(base, (value >> 8) as u8)?;
                        self.bus.write_8(base.wrapping_add(2), value as u8)?;
                        16
                    }
                    Size::Long => {
                        self.bus.write_8(base, (value >> 24) as u8)?;
                        self.bus
                            .write_8(base.wrapping_add(2), (value >> 16) as u8)?;
                        self.bus.write_8(base.wrapping_add(4), (value >> 8) as u8)?;
                        self.bus.write_8(base.wrapping_add(6), value as u8)?;
                        24
                    }
                    Size::Byte => return Err(M68kError::UnsupportedOpCode(opcode.into_bits())),
                }
            }
            MoveDirection::MemoryToRegister => {
                match opcode.size() {
                    Size::Word => {
                        let hi = self.bus.read_8(base)? as u32;
                        let lo = self.bus.read_8(base.wrapping_add(2))? as u32;
                        let value = (hi << 8) | lo;
                        // Merge into lower 16 bits of Dn; upper bits unchanged.
                        self.registers.data[data_reg] =
                            (self.registers.data[data_reg] & 0xFFFF_0000) | value;
                        16
                    }
                    Size::Long => {
                        let b0 = self.bus.read_8(base)? as u32;
                        let b1 = self.bus.read_8(base.wrapping_add(2))? as u32;
                        let b2 = self.bus.read_8(base.wrapping_add(4))? as u32;
                        let b3 = self.bus.read_8(base.wrapping_add(6))? as u32;
                        self.registers.data[data_reg] = (b0 << 24) | (b1 << 16) | (b2 << 8) | b3;
                        24
                    }
                    Size::Byte => return Err(M68kError::UnsupportedOpCode(opcode.into_bits())),
                }
            }
        };

        // Opcode word (2) + displacement word (2).
        self.registers.pc = self.registers.pc.wrapping_add(4);
        Ok(cycles)
    }
}
