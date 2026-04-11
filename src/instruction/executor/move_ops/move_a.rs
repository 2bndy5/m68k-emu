use crate::{M68k, M68kBus, M68kError, instruction::MoveAOpcode};

use super::common::{MoveAddressErrorProfile, MoveExecFlow, sign_extend_word};

impl<B, D> M68k<B, D>
where
    B: M68kBus,
    D: crate::M68kDebugger,
{
    pub(crate) fn execute_move_a(&mut self, opcode: MoveAOpcode) -> Result<u8, M68kError> {
        let opcode_bits = opcode.into_bits();
        let size = opcode.size();
        if matches!(size, crate::instruction::Size::Byte) {
            return Err(M68kError::UnsupportedOpCode(opcode_bits));
        }

        let (source, extension_words) = match self.read_move_source(
            opcode.ea(),
            &size,
            opcode_bits,
            0,
            MoveAddressErrorProfile::MoveA,
        )? {
            MoveExecFlow::Completed(v) => v,
            MoveExecFlow::AddressError(cycles) => return Ok(cycles),
        };
        let result = if matches!(size, crate::instruction::Size::Word) {
            sign_extend_word(source)
        } else {
            source
        };

        self.write_address_register(opcode.addr_reg() as usize, result);
        self.advance_pc_by_words(extension_words);

        Ok(4)
    }
}
