use crate::{
    ControlCodeRegister, M68k, M68kBus, M68kError,
    instruction::{ExtOpcode, Size},
};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_ext(&mut self, opcode: ExtOpcode) -> Result<u8, M68kError> {
        let index = opcode.reg() as usize;
        let dst_size = opcode.size();
        let source = self.registers.data[index];

        let result = match dst_size {
            Size::Word => (source as u8 as i8 as i32 as u32) & Size::Word.mask(),
            Size::Long => source as u16 as i16 as i32 as u32,
            Size::Byte => return Err(M68kError::UnsupportedOpCode(opcode.into_bits() as u16)),
        };

        self.registers.data[index] = dst_size.merge_value(self.registers.data[index], result);
        self.registers.status = self
            .registers
            .status
            .with_ccr(ControlCodeRegister::for_logic(
                self.registers.status.ccr(),
                result,
                &dst_size,
            ));
        self.registers.pc = self.registers.pc.wrapping_add(2);

        Ok(4)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::instruction::tests::TestBus;

    #[test]
    fn execute_ext_word_sign_extends_low_byte_and_preserves_upper_word() {
        let mut cpu = M68k::new(TestBus::default());
        cpu.registers.pc = 0x100;
        cpu.registers.data[2] = 0xAAAA_0080;
        cpu.registers.status = cpu.registers.status.with_ccr(
            ControlCodeRegister::new()
                .with_extend(true)
                .with_carry(true)
                .with_overflow(true),
        );

        let cycles = cpu.execute_ext(ExtOpcode::from_bits(0x82)).unwrap();

        assert_eq!(cycles, 4);
        assert_eq!(cpu.registers.data[2], 0xAAAA_FF80);
        assert_eq!(cpu.registers.pc, 0x102);
        assert!(cpu.registers.status.ccr().extend());
        assert!(!cpu.registers.status.ccr().carry());
        assert!(!cpu.registers.status.ccr().overflow());
        assert!(!cpu.registers.status.ccr().zero());
        assert!(cpu.registers.status.ccr().negate());
    }

    #[test]
    fn execute_ext_long_sign_extends_low_word_to_long() {
        let mut cpu = M68k::new(TestBus::default());
        cpu.registers.pc = 0x200;
        cpu.registers.data[1] = 0x1234_7FFF;
        cpu.registers.status = cpu
            .registers
            .status
            .with_ccr(ControlCodeRegister::new().with_extend(true));

        let cycles = cpu.execute_ext(ExtOpcode::from_bits(0xC1)).unwrap();

        assert_eq!(cycles, 4);
        assert_eq!(cpu.registers.data[1], 0x0000_7FFF);
        assert_eq!(cpu.registers.pc, 0x202);
        assert!(cpu.registers.status.ccr().extend());
        assert!(!cpu.registers.status.ccr().carry());
        assert!(!cpu.registers.status.ccr().overflow());
        assert!(!cpu.registers.status.ccr().negate());
        assert!(!cpu.registers.status.ccr().zero());
    }
}
