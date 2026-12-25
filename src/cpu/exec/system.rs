//! Instructions that work on the status register or the whole system.

use super::arithmetic::Alu;
use crate::{
    M68kDebugger, OpCode, StatusRegister,
    cpu::{Exec, M68k, M68kBus, RunState},
    instruction::{MoveDirection, MoveToFromReg, MoveUspOpcode, Size},
};

/// The part of the status register that an instruction changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StatusPart {
    Conditions,
    All,
}

/// Whether an instruction may only run in supervisor mode.
///
/// On a 68000, `MOVE from SR` is not one of these.
pub(super) fn is_privileged(opcode: &OpCode) -> bool {
    matches!(
        opcode,
        OpCode::AndiToSr
            | OpCode::EoriToSr
            | OpCode::OriToSr
            | OpCode::MoveToSr(_)
            | OpCode::MoveUsp(_)
            | OpCode::Reset
            | OpCode::Rte
            | OpCode::Stop
    )
}

impl<B: M68kBus, D: M68kDebugger> M68k<B, D> {
    pub(super) fn set_status(&mut self, value: u16) {
        self.registers.status = StatusRegister::from_bits_68000(value);
    }

    fn set_status_part(&mut self, part: StatusPart, value: u16) {
        match part {
            StatusPart::All => self.set_status(value),
            StatusPart::Conditions => {
                self.set_ccr(StatusRegister::from_bits_68000(value).ccr());
            }
        }
    }

    /// Fetches the queue again, because the new mode can see other memory.
    fn refetch(&mut self) -> Exec<()> {
        self.jump(self.following_address())
    }

    /// `ANDI`, `ORI` and `EORI` to CCR and SR.
    pub(super) fn change_status(&mut self, operation: Alu, part: StatusPart) -> Exec<()> {
        let source = self.next_word()?;
        let old = self.registers.status.into_bits();
        let new = match operation {
            Alu::And => old & source,
            Alu::Eor => old ^ source,
            _ => old | source,
        };
        self.idle(8);
        self.set_status_part(part, new);
        self.refetch()
    }

    /// `MOVE to CCR` and `MOVE to SR`.
    pub(super) fn move_to_status(&mut self, part: StatusPart, opcode: MoveToFromReg) -> Exec<()> {
        let value = self.read_source(opcode.ea(), Size::Word)? as u16;
        self.idle(4);
        self.set_status_part(part, value);
        self.refetch()
    }

    pub(super) fn move_from_sr(&mut self, opcode: MoveToFromReg) -> Exec<()> {
        let status = self.registers.status.into_bits().into();
        self.modify(opcode.ea(), Size::Word, 2, |_, _| status)
    }

    pub(super) fn move_usp(&mut self, opcode: MoveUspOpcode) -> Exec<()> {
        match opcode.direction() {
            MoveDirection::RegisterToMemory => {
                self.registers.usp = self.address_register(opcode.reg());
            }
            MoveDirection::MemoryToRegister => {
                self.set_address_register(opcode.reg(), self.registers.usp);
            }
        }
        self.prefetch()
    }

    pub(super) fn reset_devices(&mut self) -> Exec<()> {
        self.assert_reset();
        self.idle(128);
        self.prefetch()
    }

    /// Stops without refilling the queue.
    pub(super) fn stop(&mut self) -> Exec<()> {
        self.set_status(self.queued);
        self.idle(4);
        self.run_state = RunState::Stopped;
        Ok(())
    }
}
