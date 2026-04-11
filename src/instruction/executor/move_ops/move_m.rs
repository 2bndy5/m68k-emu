use crate::{
    M68k, M68kBus, M68kError,
    instruction::{AddressMode, MoveDirection, MoveMOpcode, Size},
};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_move_m(&mut self, opcode: MoveMOpcode) -> Result<u8, M68kError> {
        let opcode_bits = opcode.into_bits();
        let size = opcode.size();
        let ea = opcode.ea();

        // Register list is always the extension word at PC+2.
        let register_list = self.bus.read_16(self.registers.pc.wrapping_add(2))?;

        match opcode.direction() {
            MoveDirection::RegisterToMemory => {
                if let Some(cycles) =
                    self.movem_reg_to_mem(ea, register_list, &size, opcode_bits)?
                {
                    return Ok(cycles);
                }
            }
            MoveDirection::MemoryToRegister => {
                if let Some(cycles) =
                    self.movem_mem_to_reg(ea, register_list, &size, opcode_bits)?
                {
                    return Ok(cycles);
                }
            }
        }

        Ok(8)
    }

    fn movem_reg_to_mem(
        &mut self,
        ea: crate::instruction::EffectiveAddress,
        register_list: u16,
        size: &Size,
        opcode_bits: u16,
    ) -> Result<Option<u8>, M68kError> {
        let bytes = size.as_bytes();

        match ea
            .address_mode()
            .ok_or(M68kError::UnsupportedOpCode(opcode_bits))?
        {
            // Predecrement: reversed register order, update An after.
            AddressMode::AddressWithPreDecrement(reg) => {
                let index = reg as usize;
                let mut address = self.read_address_register(index);

                for i in 0u16..16 {
                    if register_list & (1 << i) != 0 {
                        let reg_idx = 15 - i as usize;
                        let value = self.movem_get_reg(reg_idx);
                        match size {
                            Size::Word => {
                                address = address.wrapping_sub(bytes);
                                if let Some(cycles) = self.raise_movem_address_error_if_unaligned(
                                    address,
                                    size,
                                    opcode_bits,
                                    true,
                                    AddressMode::AddressWithPreDecrement(reg),
                                    0,
                                )? {
                                    return Ok(Some(cycles));
                                }
                                self.bus
                                    .write_16(Self::mask_address(address), value as u16)?;
                            }
                            Size::Long => {
                                // 68000 predecrement long transfer is word-wise on the bus:
                                // low word at A-2 first, then high word at A-4.
                                address = address.wrapping_sub(2);
                                if let Some(cycles) = self.raise_movem_address_error_if_unaligned(
                                    address,
                                    size,
                                    opcode_bits,
                                    true,
                                    AddressMode::AddressWithPreDecrement(reg),
                                    0,
                                )? {
                                    return Ok(Some(cycles));
                                }
                                self.bus
                                    .write_16(Self::mask_address(address), value as u16)?;

                                address = address.wrapping_sub(2);
                                if let Some(cycles) = self.raise_movem_address_error_if_unaligned(
                                    address,
                                    size,
                                    opcode_bits,
                                    true,
                                    AddressMode::AddressWithPreDecrement(reg),
                                    0,
                                )? {
                                    return Ok(Some(cycles));
                                }
                                self.bus
                                    .write_16(Self::mask_address(address), (value >> 16) as u16)?;
                            }
                            Size::Byte => return Err(M68kError::UnsupportedOpCode(opcode_bits)),
                        }
                    }
                }

                self.write_address_register(index, address);
                // opcode (2) + register list (2)
                self.registers.pc = self.registers.pc.wrapping_add(4);
            }

            // Other destination modes: forward register order, no An update.
            address_mode => {
                let (base, ea_words) = self.resolve_movem_address(address_mode, opcode_bits)?;
                let mut address = base;

                for i in 0u16..16 {
                    if register_list & (1 << i) != 0 {
                        let value = self.movem_get_reg(i as usize);
                        if let Some(cycles) = self.raise_movem_address_error_if_unaligned(
                            address,
                            size,
                            opcode_bits,
                            true,
                            address_mode,
                            ea_words,
                        )? {
                            return Ok(Some(cycles));
                        }

                        match size {
                            Size::Word => {
                                self.bus
                                    .write_16(Self::mask_address(address), value as u16)?;
                            }
                            Size::Long => {
                                self.bus.write_32(Self::mask_address(address), value)?;
                            }
                            Size::Byte => return Err(M68kError::UnsupportedOpCode(opcode_bits)),
                        }
                        address = address.wrapping_add(bytes);
                    }
                }

                // opcode (2) + register list (2) + EA extension words
                self.registers.pc = self.registers.pc.wrapping_add(4 + ea_words * 2);
            }
        }

        Ok(None)
    }

    fn movem_mem_to_reg(
        &mut self,
        ea: crate::instruction::EffectiveAddress,
        register_list: u16,
        size: &Size,
        opcode_bits: u16,
    ) -> Result<Option<u8>, M68kError> {
        let bytes = size.as_bytes();

        match ea
            .address_mode()
            .ok_or(M68kError::UnsupportedOpCode(opcode_bits))?
        {
            // Post-increment: update An after all transfers.
            AddressMode::AddressWithPostIncrement(reg) => {
                let index = reg as usize;
                let mut address = self.read_address_register(index);

                for i in 0u16..16 {
                    if register_list & (1 << i) != 0 {
                        if let Some(cycles) = self.raise_movem_address_error_if_unaligned(
                            address,
                            size,
                            opcode_bits,
                            false,
                            AddressMode::AddressWithPostIncrement(reg),
                            0,
                        )? {
                            return Ok(Some(cycles));
                        }

                        let value = self.movem_read_value(address, size, opcode_bits)?;
                        self.movem_set_reg(i as usize, value);
                        address = address.wrapping_add(bytes);
                    }
                }

                self.write_address_register(index, address);
                self.registers.pc = self.registers.pc.wrapping_add(4);
            }

            // Other source modes: no An update.
            address_mode => {
                let (base, ea_words) = self.resolve_movem_address(address_mode, opcode_bits)?;
                let mut address = base;

                for i in 0u16..16 {
                    if register_list & (1 << i) != 0 {
                        if let Some(cycles) = self.raise_movem_address_error_if_unaligned(
                            address,
                            size,
                            opcode_bits,
                            false,
                            address_mode,
                            ea_words,
                        )? {
                            return Ok(Some(cycles));
                        }

                        let value = self.movem_read_value(address, size, opcode_bits)?;
                        self.movem_set_reg(i as usize, value);
                        address = address.wrapping_add(bytes);
                    }
                }

                self.registers.pc = self.registers.pc.wrapping_add(4 + ea_words * 2);
            }
        }

        Ok(None)
    }

    fn raise_movem_address_error_if_unaligned(
        &mut self,
        address: u32,
        size: &Size,
        opcode_bits: u16,
        destination_cycle: bool,
        address_mode: AddressMode,
        ea_words: u32,
    ) -> Result<Option<u8>, M68kError> {
        if (address & 1) == 0 {
            return Ok(None);
        }

        let program_space = matches!(
            address_mode,
            AddressMode::PCWithDisplacement | AddressMode::PCWithIndex
        );
        let function_code = if self.registers.status.sys().supervisor_state() {
            if program_space { 0x06 } else { 0x05 }
        } else if program_space {
            0x02
        } else {
            0x01
        };

        // MOVEM SSW encoding (68000):
        // - mode base: 0x80 for (An)/(An)+, 0xA0 for other valid MOVEM memory modes
        // - size modifier: +0x40 for long transfers
        // - transfer modifier: +0x10 for memory-to-register cycles
        let mut ssw_base = if matches!(
            address_mode,
            AddressMode::Address(_) | AddressMode::AddressWithPostIncrement(_)
        ) {
            0x80
        } else {
            0xA0
        };
        if matches!(size, Size::Long) {
            ssw_base |= 0x40;
        }
        if !destination_cycle {
            ssw_base |= 0x10;
        }

        let ssw_low = ssw_base | function_code;

        let stacked_pc = self.registers.pc.wrapping_add(6 + ea_words.wrapping_mul(2));
        self.raise_address_error_with_custom_ssw(address, opcode_bits, ssw_low, stacked_pc)?;

        Ok(Some(Self::ADDRESS_ERROR_CYCLES))
    }

    /// Resolve a MOVEM EA to a starting memory address plus the number of
    /// extension words consumed.  The register-list word at PC+2 is treated
    /// as already consumed (`consumed_words = 1`), so EA extensions begin at
    /// PC+4.
    fn resolve_movem_address(
        &mut self,
        address_mode: AddressMode,
        opcode_bits: u16,
    ) -> Result<(u32, u32), M68kError> {
        // EA extension words begin after the register-list word.
        let base_pc = self.extension_base_pc(1);

        self.resolve_address_mode_at(address_mode, base_pc, opcode_bits, true)
    }

    /// Read one MOVEM value from memory.  Word values are sign-extended per
    /// the M68000 specification (and Musashi's MAKE_INT_16 behaviour).
    fn movem_read_value(
        &mut self,
        address: u32,
        size: &Size,
        opcode_bits: u16,
    ) -> Result<u32, M68kError> {
        match size {
            Size::Word => {
                let w = self.bus.read_16(Self::mask_address(address))?;
                Ok((w as i16) as u32)
            }
            Size::Long => Ok(self.bus.read_32(Self::mask_address(address))?),
            Size::Byte => Err(M68kError::UnsupportedOpCode(opcode_bits)),
        }
    }

    /// Read the i-th register from the REG_DA-style index (0-7 = D0-D7,
    /// 8-15 = A0-A7).
    fn movem_get_reg(&self, index: usize) -> u32 {
        if index < 8 {
            self.registers.data[index]
        } else {
            self.read_address_register(index - 8)
        }
    }

    /// Write to the i-th register using the REG_DA-style index.
    fn movem_set_reg(&mut self, index: usize, value: u32) {
        if index < 8 {
            self.registers.data[index] = value;
        } else {
            self.write_address_register(index - 8, value);
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use crate::{
        M68k,
        instruction::{MoveMOpcode, tests::TestBus},
    };

    #[test]
    fn movem_l_address_error_ssw_matches_fixture_case_4cd0() {
        let mut bus = TestBus::default();
        // Register list at PC+2
        bus.write_u16_be(0x1002, 0x0001);
        // Address-error vector (vector 3) at VBR + 12
        bus.write_u32_be(12, 0);

        let mut cpu = M68k::new(bus);
        cpu.registers.pc = 0x1000;
        cpu.registers.ssp = 0x2000;
        cpu.registers.addr[0] = 0x0001_0001;
        cpu.registers.status = cpu
            .registers
            .status
            .with_sys(cpu.registers.status.sys().with_supervisor_state(true));

        let cycles = cpu.execute_move_m(MoveMOpcode::from_bits(0x4CD0)).unwrap();
        assert_eq!(cycles, M68k::<TestBus>::ADDRESS_ERROR_CYCLES);

        let frame_base = 0x2000u32.wrapping_sub(14);
        // Expected low-byte from fixture: 0xD5
        assert_eq!(cpu.bus.read_u8(frame_base.wrapping_add(1)), 0xD5);
    }

    #[test]
    fn movem_w_index_address_error_ssw_matches_fixture_case_4cb0() {
        let mut bus = TestBus::default();
        // Register list at PC+2
        bus.write_u16_be(0x1002, 0x0001);
        // Brief extension at PC+4: displacement 1, index contribution 0.
        bus.write_u16_be(0x1004, 0x0001);
        // Address-error vector (vector 3) at VBR + 12
        bus.write_u32_be(12, 0);

        let mut cpu = M68k::new(bus);
        cpu.registers.pc = 0x1000;
        cpu.registers.ssp = 0x2000;
        cpu.registers.addr[0] = 0x0000_0000;
        cpu.registers.data[0] = 0;
        // User mode for function code 0x01.
        cpu.registers.status = cpu
            .registers
            .status
            .with_sys(cpu.registers.status.sys().with_supervisor_state(false));

        let cycles = cpu.execute_move_m(MoveMOpcode::from_bits(0x4CB0)).unwrap();
        assert_eq!(cycles, M68k::<TestBus>::ADDRESS_ERROR_CYCLES);

        let frame_base = 0x2000u32.wrapping_sub(14);
        // Expected low-byte from fixture: 0xB1
        assert_eq!(cpu.bus.read_u8(frame_base.wrapping_add(1)), 0xB1);
    }
}
