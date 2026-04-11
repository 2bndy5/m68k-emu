use crate::{M68k, M68kBus, M68kError};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_trap(&mut self, vector: u8) -> Result<u8, M68kError> {
        let trap_vector = Self::trap_instruction_vector(vector);
        let stacked_pc = self.registers.pc.wrapping_add(2);
        self.raise_group2_exception(trap_vector, stacked_pc)
    }
}
