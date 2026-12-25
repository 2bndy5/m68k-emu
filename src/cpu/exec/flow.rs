//! Branches, calls and returns.

use super::transfer::sign_extend;
use crate::{
    M68kDebugger, StatusRegister,
    cpu::{
        ExceptionVector, Exec, Fault, M68k, M68kBus,
        access::{LongOrder, Space},
        address::{has_extension, mode_of},
    },
    instruction::{AddressMode, BranchOpcode, EffectiveAddress, SccDbccOpcode, Size},
};

impl<B: M68kBus, D: M68kDebugger> M68k<B, D> {
    /// The target of a branch, and whether it has an extension word.
    ///
    /// Only 0 selects an extension word. `$FF` is a displacement of -1 here,
    /// although later chips use it for a long displacement.
    fn branch_target(&self, opcode: BranchOpcode) -> (u32, bool) {
        let (displacement, is_word) = match opcode.displacement() {
            0 => (sign_extend(self.queued.into(), Size::Word), true),
            byte => (sign_extend(byte.into(), Size::Byte), false),
        };
        (self.following_address().wrapping_add(displacement), is_word)
    }

    /// `Bcc` and `BRA`.
    pub(super) fn branch(&mut self, opcode: BranchOpcode) -> Exec<()> {
        let (target, is_word) = self.branch_target(opcode);
        if self.is_true(opcode.condition()) {
            self.idle(2);
            return self.jump(target);
        }
        self.idle(4);
        if is_word {
            self.next_word()?;
        }
        self.prefetch()
    }

    pub(super) fn bsr(&mut self, opcode: BranchOpcode) -> Exec<()> {
        let (target, is_word) = self.branch_target(opcode);
        let return_address = self
            .following_address()
            .wrapping_add(if is_word { 2 } else { 0 });
        self.idle(2);
        self.push_long(return_address)?;
        self.jump(target).map_err(|fault| Fault {
            saved_pc: target,
            ..fault
        })
    }

    pub(super) fn dbcc(&mut self, opcode: SccDbccOpcode) -> Exec<()> {
        if self.is_true(opcode.condition()) {
            self.idle(4);
            self.next_word()?;
            return self.prefetch();
        }
        let extension_address = self.following_address();
        let displacement = sign_extend(self.queued.into(), Size::Word);
        self.idle(2);
        self.start_jump(extension_address.wrapping_add(displacement))
            .map_err(|fault| fault.with_pc_offset(2))?;
        let register = opcode.ea().reg();
        let count = (self.data_register(register) as u16).wrapping_sub(1);
        self.set_data_register(register, count.into(), Size::Word);
        if count == u16::MAX {
            // The chip has already fetched from the target, in vain.
            return self.jump(extension_address.wrapping_add(2));
        }
        self.prefetch()
    }

    /// Calculates the target of `JMP` or `JSR`.
    fn jump_target(&mut self, mode: AddressMode) -> Exec<u32> {
        let target = self.control_address(mode)?;
        self.idle(match mode {
            AddressMode::AddressWithDisplacement(_)
            | AddressMode::PCWithDisplacement
            | AddressMode::AbsoluteShort => 2,
            AddressMode::AddressWithIndex(_) | AddressMode::PCWithIndex => 4,
            _ => 0,
        });
        Ok(target)
    }

    pub(super) fn jmp(&mut self, ea: EffectiveAddress) -> Exec<()> {
        let mode = mode_of(ea);
        let target = self.jump_target(mode)?;
        let offset = if mode == AddressMode::AbsoluteLong {
            -2
        } else {
            0
        };
        self.jump(target)
            .map_err(|fault| fault.with_pc_offset(offset))
    }

    pub(super) fn jsr(&mut self, ea: EffectiveAddress) -> Exec<()> {
        let mode = mode_of(ea);
        let target = self.jump_target(mode)?;
        // The last extension word is still in the queue.
        let queued_extension = if has_extension(mode) { 2 } else { 0 };
        let return_address = self
            .following_address()
            .wrapping_add_signed(queued_extension);
        self.start_jump(target)
            .map_err(|fault| fault.with_pc_offset(queued_extension))?;
        self.push_long(return_address)?;
        self.prefetch()
    }

    fn push_long(&mut self, value: u32) -> Exec<()> {
        let stack = self.predecrement(7, Size::Long);
        self.write_data(stack, value, Size::Long, LongOrder::HighFirst)
    }

    fn pop(&mut self, size: Size) -> Exec<u32> {
        let stack = self.address_register(7);
        let value = self.read(stack, size, Space::Data)?;
        self.set_address_register(7, stack.wrapping_add(size.as_bytes()));
        Ok(value)
    }

    pub(super) fn rts(&mut self) -> Exec<()> {
        let target = self.pop(Size::Long)?;
        self.jump(target)
    }

    pub(super) fn rtr(&mut self) -> Exec<()> {
        let status = self.pop(Size::Word)?;
        let target = self.pop(Size::Long)?;
        self.set_ccr(StatusRegister::from_bits_68000(status as u16).ccr());
        self.jump(target)
    }

    pub(super) fn rte(&mut self) -> Exec<()> {
        let status = self.pop(Size::Word)?;
        // The whole frame is popped before the PC is read. This shows if the
        // read fails.
        let stack = self.registers.ssp;
        self.registers.ssp = stack.wrapping_add(4);
        let target = self.read_data(stack, Size::Long)?;
        self.set_status(status as u16);
        self.jump(target)
    }

    pub(super) fn trapv(&mut self) -> Exec<()> {
        if !self.registers.status.ccr().overflow() {
            return self.prefetch();
        }
        let next_instruction = self.following_address();
        // The chip is already in supervisor mode when it fetches this.
        let status = self.enter_supervisor_mode();
        self.prefetch()?;
        self.stack_exception(ExceptionVector::Trapv as u8, status, next_instruction)
    }
}
