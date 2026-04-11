use crate::{
    ControlCodeRegister, M68k, M68kBus, M68kError, StatusRegister,
    instruction::{MoveToFromReg, Size},
};

use super::common::{MoveAddressErrorProfile, MoveExecFlow, MoveWriteContext};

/// SR mask for the MC68000: only T1, S, I2:I0, X, N, Z, V, C bits are valid.
const SR_MASK: u16 = 0xA71F;

/// CCR mask: only X, N, Z, V, C bits (lower 5 bits) are defined.
const CCR_MASK: u8 = 0x1F;

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    /// MOVE from SR — reads the Status Register and writes it to the destination EA.
    ///
    /// On the MC68000 this instruction is unprivileged; the privilege check was
    /// added for the MC68010.
    pub(crate) fn execute_move_from_sr(&mut self, opcode: MoveToFromReg) -> Result<u8, M68kError> {
        let opcode_bits = opcode.into_bits();
        let sr_value = self.registers.status.into_bits() as u32;

        let (target, extension_words) =
            self.resolve_move_destination(opcode.ea(), &Size::Word, opcode_bits, 0)?;
        if let MoveExecFlow::AddressError(cycles) = self.write_move_destination(
            target,
            sr_value,
            MoveWriteContext {
                size: &Size::Word,
                opcode_bits,
                source_mode: None,
                consumed_words: 0,
            },
        )? {
            return Ok(cycles);
        }
        self.advance_pc_by_words(extension_words);

        Ok(4)
    }

    /// MOVE to CCR — reads a word value from the source EA and writes the
    /// lower 5 bits into the CCR.  The upper byte of SR is not affected.
    pub(crate) fn execute_move_to_ccr(&mut self, opcode: MoveToFromReg) -> Result<u8, M68kError> {
        let opcode_bits = opcode.into_bits();
        let (value, extension_words) = match self.read_move_source(
            opcode.ea(),
            &Size::Word,
            opcode_bits,
            0,
            MoveAddressErrorProfile::Move,
        )? {
            MoveExecFlow::Completed(v) => v,
            MoveExecFlow::AddressError(cycles) => return Ok(cycles),
        };
        let new_ccr = ControlCodeRegister::from_bits((value as u8) & CCR_MASK);
        self.registers.status = self.registers.status.with_ccr(new_ccr);
        self.advance_pc_by_words(extension_words);

        Ok(12)
    }

    /// MOVE to SR — reads a word value from the source EA and writes the full
    /// Status Register.  Requires supervisor mode.
    pub(crate) fn execute_move_to_sr(&mut self, opcode: MoveToFromReg) -> Result<u8, M68kError> {
        if !self.registers.status.sys().supervisor_state() {
            return self.raise_privilege_violation(self.registers.pc);
        }

        let opcode_bits = opcode.into_bits();
        let (value, extension_words) = match self.read_move_source(
            opcode.ea(),
            &Size::Word,
            opcode_bits,
            0,
            MoveAddressErrorProfile::Move,
        )? {
            MoveExecFlow::Completed(v) => v,
            MoveExecFlow::AddressError(cycles) => return Ok(cycles),
        };
        self.registers.status = StatusRegister::from_bits((value as u16) & SR_MASK);
        self.advance_pc_by_words(extension_words);

        Ok(12)
    }
}
