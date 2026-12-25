//! Instructions that move data without calculating.

use crate::{
    ControlCodeRegister, M68kDebugger,
    cpu::{
        Exec, M68k, M68kBus,
        access::LongOrder,
        address::{has_extension, is_indexed, mode_of},
    },
    instruction::{
        AddressMode, EffectiveAddress, LeaChkOpcode, MoveAOpcode, MoveOpcode, MoveQOpcode, Size,
    },
};

impl<B: M68kBus, D: M68kDebugger> M68k<B, D> {
    /// Sets N and Z from a result, clears V and C, and keeps X.
    pub(super) fn set_logic_flags(&mut self, result: u32, size: Size) {
        let ccr = ControlCodeRegister::for_logic(self.registers.status.ccr(), result, &size);
        self.set_ccr(ccr);
    }

    pub(super) fn set_ccr(&mut self, ccr: ControlCodeRegister) {
        self.registers.status = self.registers.status.with_ccr(ccr);
    }

    pub(super) fn move_(&mut self, opcode: MoveOpcode) -> Exec<()> {
        let size = opcode.size();
        let source_mode = mode_of(opcode.ea());
        let value = self.read_source(opcode.ea(), size)?;
        let destination = EffectiveAddress::new()
            .with_mode(opcode.dst_mode())
            .with_reg(opcode.dst_reg());

        match mode_of(destination) {
            AddressMode::DataRegister(register) => {
                self.set_data_register(register, value, size);
                self.set_logic_flags(value, size);
                self.prefetch()
            }
            // Unlike elsewhere, there is no pause before a predecrement, and
            // the next instruction is fetched before the write.
            AddressMode::AddressWithPreDecrement(register) => {
                let old_address = self.address_register(register);
                let instruction = self.instruction;
                let address = self.predecrement(register, size);
                self.set_logic_flags(value, size);
                self.prefetch()?;
                let result = self.write_data(address, value, size, LongOrder::LowFirst);
                if result.is_err() && size == Size::Long {
                    // The chip commits these only after writing a long.
                    self.set_address_register(register, old_address);
                    self.instruction = instruction;
                }
                result
            }
            mode => {
                let address = self.control_address(mode)?;
                // After a memory source, the write overtakes the refill for
                // the low half of an absolute long address.
                let is_memory_source =
                    source_mode.is_memory() && source_mode != AddressMode::Immediate;
                let refill_late = mode == AddressMode::AbsoluteLong && is_memory_source;
                if has_extension(mode) && !refill_late {
                    self.next_word()?;
                }
                let old_ccr = self.registers.status.ccr();
                self.set_logic_flags(value, size);
                if let Err(fault) = self.write_data(address, value, size, LongOrder::HighFirst) {
                    if size == Size::Long {
                        self.set_partial_move_flags(mode, is_memory_source, value, old_ccr);
                    }
                    let is_indirect = !has_extension(mode);
                    return Err(fault.with_pc_offset(if is_indirect { 2 } else { 0 }));
                }
                if let AddressMode::AddressWithPostIncrement(register) = mode {
                    let step = size.address_offset(register);
                    self.set_address_register(register, address.wrapping_add(step));
                }
                if refill_late {
                    self.next_word()?;
                }
                self.prefetch()
            }
        }
    }

    /// Sets the flags that `MOVE.l` leaves behind when its write fails.
    ///
    /// The chip calculates them in steps, and the write comes in between.
    fn set_partial_move_flags(
        &mut self,
        destination: AddressMode,
        is_memory_source: bool,
        value: u32,
        old_ccr: ControlCodeRegister,
    ) {
        let is_indirect = !has_extension(destination);
        match destination {
            _ if is_indirect && !is_memory_source => self.set_ccr(old_ccr),
            _ if is_indirect || is_memory_source && destination == AddressMode::AbsoluteLong => {
                self.set_logic_flags(value & 0xFFFF, Size::Word);
            }
            AddressMode::AddressWithDisplacement(_) | AddressMode::AddressWithIndex(_)
                if !is_memory_source =>
            {
                let ccr = self.registers.status.ccr();
                self.set_ccr(
                    ccr.with_overflow(old_ccr.overflow())
                        .with_carry(old_ccr.carry()),
                );
            }
            _ => {}
        }
    }

    pub(super) fn movea(&mut self, opcode: MoveAOpcode) -> Exec<()> {
        let value = self.read_source(opcode.ea(), opcode.size())?;
        self.set_address_register(opcode.addr_reg(), sign_extend(value, opcode.size()));
        self.prefetch()
    }

    pub(super) fn moveq(&mut self, opcode: MoveQOpcode) -> Exec<()> {
        let value = opcode.data() as i8 as u32;
        self.set_data_register(opcode.dst_reg(), value, Size::Long);
        self.set_logic_flags(value, Size::Long);
        self.prefetch()
    }

    /// Calculates an address as an operand of its own.
    fn load_address(&mut self, ea: EffectiveAddress) -> Exec<u32> {
        let mode = mode_of(ea);
        let address = self.control_address(mode)?;
        if is_indexed(mode) {
            self.next_word()?;
            self.idle(2);
        }
        Ok(address)
    }

    pub(super) fn lea(&mut self, opcode: LeaChkOpcode) -> Exec<()> {
        let mode = mode_of(opcode.ea());
        let address = self.load_address(opcode.ea())?;
        if has_extension(mode) && !is_indexed(mode) {
            self.next_word()?;
        }
        self.set_address_register(opcode.reg(), address);
        self.prefetch()
    }

    pub(super) fn pea(&mut self, ea: EffectiveAddress) -> Exec<()> {
        let mode = mode_of(ea);
        let address = self.load_address(ea)?;
        let is_absolute = matches!(mode, AddressMode::AbsoluteShort | AddressMode::AbsoluteLong);
        if has_extension(mode) && !is_indexed(mode) {
            self.next_word()?;
        }
        if !is_absolute {
            self.prefetch()?;
        }
        let stack = self.address_register(7).wrapping_sub(4);
        self.set_address_register(7, stack);
        self.write_data(stack, address, Size::Long, LongOrder::HighFirst)?;
        if is_absolute {
            self.prefetch()?;
        }
        Ok(())
    }
}

pub(super) fn sign_extend(value: u32, size: Size) -> u32 {
    match size {
        Size::Byte => value as i8 as u32,
        Size::Word => value as i16 as u32,
        Size::Long => value,
    }
}
