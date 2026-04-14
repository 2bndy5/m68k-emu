use crate::{
    M68k, M68kBus, M68kError,
    instruction::{EffectiveAddress, PflushOpcode, PtestOpcode, Size},
};

// const MASK_NOT_LAST_3: u16 = 0xFFF8;

pub const LPSTOP_HIGH: u16 = 0b1111_1000_0000_0000;
pub const LPSTOP_LOW: u16 = 0b0000_0001_1100_0000;

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_ptest(&mut self, opcode: PtestOpcode) -> Result<u8, M68kError> {
        // PTEST is a privileged instruction that tests the state of the processor.
        // The exact behavior depends on the implementation and the parameters, but it generally returns information about the processor state in Dn.
        // For now, we'll just return 0 and leave it as a TODO to implement the actual behavior based on the opcode parameters.
        todo!(
            "PTEST instruction with reg D{} and is_read={}",
            opcode.reg(),
            opcode.is_read()
        );
    }

    pub(crate) fn execute_psave(&mut self, opcode: EffectiveAddress) -> Result<u8, M68kError> {
        // PTEST is a privileged instruction that tests the state of the processor.
        // The exact behavior depends on the implementation and the parameters, but it generally returns information about the processor state in Dn.
        // For now, we'll just return 0 and leave it as a TODO to implement the actual behavior based on the opcode parameters.
        todo!(
            "PSAVE instruction with effective address{:06b}",
            opcode.into_bits()
        );
    }

    pub(crate) fn execute_prestore(&mut self, opcode: EffectiveAddress) -> Result<u8, M68kError> {
        // PTEST is a privileged instruction that tests the state of the processor.
        // The exact behavior depends on the implementation and the parameters, but it generally returns information about the processor state in Dn.
        // For now, we'll just return 0 and leave it as a TODO to implement the actual behavior based on the opcode parameters.
        todo!(
            "PRESTORE instruction with effective address{:06b}",
            opcode.into_bits()
        );
    }

    pub(crate) fn execute_pflush(&mut self, opcode: PflushOpcode) -> Result<u8, M68kError> {
        // PTEST is a privileged instruction that tests the state of the processor.
        // The exact behavior depends on the implementation and the parameters, but it generally returns information about the processor state in Dn.
        // For now, we'll just return 0 and leave it as a TODO to implement the actual behavior based on the opcode parameters.
        todo!(
            "PFLUSH instruction with mode {} address{:03b}",
            opcode.op_mode(),
            opcode.reg()
        );
    }

    pub(crate) fn execute_bgnd(&mut self) -> Result<u8, M68kError> {
        // BGND is a no-op that can be used to synchronize with the video beam.
        // It may have special behavior in some emulators, but for now we'll just treat it as a NOP.
        todo!("BGND instruction");
    }

    pub(crate) fn execute_line_f(&mut self, instruction: u16) -> Result<u8, M68kError> {
        // read the first parameter word
        let param = self.read_sized_value(self.registers.pc, &Size::Word)? as u16;
        // point to the next param or instruction; skip this instruction and the param we just read
        self.advance_pc_by_words(1);
        match (instruction, param) {
            (LPSTOP_HIGH, LPSTOP_LOW) => {
                // Execute LPSTOP with the parameter
                todo!("LPSTOP instruction with param {param:#06X}");
            }
            (_, _) => Err(M68kError::UnsupportedOpCode(instruction)),
        }
    }
}
