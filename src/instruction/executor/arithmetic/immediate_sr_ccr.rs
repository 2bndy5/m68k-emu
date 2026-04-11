use crate::{ControlCodeRegister, M68k, M68kBus, M68kError, StatusRegister};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    const IMMEDIATE_TO_SR_CCR_CYCLES: u8 = 20;

    pub(crate) fn execute_ori_to_ccr(&mut self) -> Result<u8, M68kError> {
        self.execute_immediate_to_ccr(ControlCodeRegister::or_immediate)
    }

    pub(crate) fn execute_ori_to_sr(&mut self) -> Result<u8, M68kError> {
        self.execute_immediate_to_sr(|current, immediate| current | immediate)
    }

    pub(crate) fn execute_andi_to_ccr(&mut self) -> Result<u8, M68kError> {
        self.execute_immediate_to_ccr(ControlCodeRegister::and_immediate)
    }

    pub(crate) fn execute_andi_to_sr(&mut self) -> Result<u8, M68kError> {
        self.execute_immediate_to_sr(|current, immediate| current & immediate)
    }

    pub(crate) fn execute_eori_to_ccr(&mut self) -> Result<u8, M68kError> {
        self.execute_immediate_to_ccr(ControlCodeRegister::xor_immediate)
    }

    pub(crate) fn execute_eori_to_sr(&mut self) -> Result<u8, M68kError> {
        self.execute_immediate_to_sr(|current, immediate| current ^ immediate)
    }

    fn execute_immediate_to_ccr<F>(&mut self, op: F) -> Result<u8, M68kError>
    where
        F: FnOnce(ControlCodeRegister, u8) -> ControlCodeRegister,
    {
        let immediate = self.bus.read_16(self.registers.pc.wrapping_add(2))? as u8;
        let updated = op(self.registers.status.ccr(), immediate);
        self.registers.status = self.registers.status.with_ccr(updated);
        self.registers.pc = self.registers.pc.wrapping_add(4);
        Ok(Self::IMMEDIATE_TO_SR_CCR_CYCLES)
    }

    fn execute_immediate_to_sr<F>(&mut self, op: F) -> Result<u8, M68kError>
    where
        F: FnOnce(u16, u16) -> u16,
    {
        if !self.registers.status.sys().supervisor_state() {
            return self.raise_privilege_violation(self.registers.pc);
        }

        let immediate = self.bus.read_16(self.registers.pc.wrapping_add(2))?;
        let sr = self.registers.status.into_bits();
        self.registers.status = StatusRegister::from_bits_68000(op(sr, immediate));
        self.registers.pc = self.registers.pc.wrapping_add(4);
        Ok(Self::IMMEDIATE_TO_SR_CCR_CYCLES)
    }
}
