use crate::{
    ControlCodeRegister, M68k, M68kBus, M68kError,
    instruction::{MoveQOpcode, Size},
};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_move_q(&mut self, opcode: MoveQOpcode) -> Result<u8, M68kError> {
        let value = opcode.data() as i8 as u32;
        self.registers.data[opcode.dst_reg() as usize] = value;
        self.registers.status = self
            .registers
            .status
            .with_ccr(ControlCodeRegister::for_logic(
                self.registers.status.ccr(),
                value,
                &Size::Long,
            ));
        self.registers.pc = self.registers.pc.wrapping_add(2);
        Ok(4)
    }
}
