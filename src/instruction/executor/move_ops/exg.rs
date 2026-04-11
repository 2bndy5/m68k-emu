use crate::{M68k, M68kBus, M68kError, instruction::ExgOpcode};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_exg(&mut self, opcode: ExgOpcode) -> Result<u8, M68kError> {
        let reg_x = opcode.reg_x() as usize;
        let reg_y = opcode.reg_y() as usize;
        let op_mode = opcode.op_mode();
        let mode_flag = opcode.mode_flag();

        match (op_mode, mode_flag) {
            // 0b01000: Exchange data registers.
            (0b01, false) => {
                self.registers.data.swap(reg_x, reg_y);
            }
            // 0b01001: Exchange address registers.
            (0b01, true) => {
                let temp = self.read_address_register(reg_x);
                self.write_address_register(reg_x, self.read_address_register(reg_y));
                self.write_address_register(reg_y, temp);
            }
            // 0b10001: Exchange data register with address register.
            (0b10, true) => {
                #[allow(clippy::manual_swap)]
                {
                    let temp = self.registers.data[reg_x];
                    self.registers.data[reg_x] = self.read_address_register(reg_y);
                    self.write_address_register(reg_y, temp);
                }
            }
            _ => return Err(M68kError::UnsupportedOpCode(opcode.into_bits())),
        }

        self.registers.pc = self.registers.pc.wrapping_add(2);
        Ok(6)
    }
}
