use crate::{
    M68k, M68kBus, M68kError,
    instruction::{MoveDirection, MoveUspOpcode},
};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_move_usp(&mut self, opcode: MoveUspOpcode) -> Result<u8, M68kError> {
        if !self.registers.status.sys().supervisor_state() {
            return self.raise_privilege_violation(self.registers.pc);
        }

        let register = opcode.reg() as usize;
        match opcode.direction() {
            MoveDirection::RegisterToMemory => {
                self.registers.usp = self.read_address_register(register);
            }
            MoveDirection::MemoryToRegister => {
                self.write_address_register(register, self.registers.usp);
            }
        }

        self.registers.pc = self.registers.pc.wrapping_add(2);
        Ok(4)
    }
}
