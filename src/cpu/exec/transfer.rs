//! Instructions that move data without calculating.

use crate::{
    ControlCodeRegister, M68kDebugger,
    cpu::{
        Exec, M68k, M68kBus,
        access::LongOrder,
        address::{has_extension, is_indexed, mode_of, space_of},
    },
    instruction::{
        AddressMode, AddressOpCode, EffectiveAddress, ExgOpcode, LeaChkOpcode, MoveAOpcode,
        MoveDirection, MoveMOpcode, MoveOpcode, MovePOpcode, MoveQOpcode, Size,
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

    pub(super) fn movem(&mut self, opcode: MoveMOpcode) -> Exec<()> {
        let mask = self.next_word()?;
        let result = match opcode.direction() {
            MoveDirection::RegisterToMemory => self.store_registers(opcode, mask),
            MoveDirection::MemoryToRegister => self.load_registers(opcode, mask),
        };
        result.map_err(|fault| fault.with_pc_offset(2))?;
        self.prefetch()
    }

    fn store_registers(&mut self, opcode: MoveMOpcode, mask: u16) -> Exec<()> {
        let size = opcode.size();
        let mode = mode_of(opcode.ea());
        if let AddressMode::AddressWithPreDecrement(register) = mode {
            // Here the lowest bit stands for A7. The base register changes
            // last, so its old value is stored.
            let mut address = self.address_register(register);
            for index in selected(mask) {
                address = address.wrapping_sub(size.as_bytes());
                let value = self.any_register(15 - index);
                self.write_data(address, value, size, LongOrder::LowFirst)?;
            }
            self.set_address_register(register, address);
            return Ok(());
        }
        let mut address = self.address_and_extension(mode)?;
        for index in selected(mask) {
            let value = self.any_register(index);
            self.write_data(address, value, size, LongOrder::HighFirst)?;
            address = address.wrapping_add(size.as_bytes());
        }
        Ok(())
    }

    fn load_registers(&mut self, opcode: MoveMOpcode, mask: u16) -> Exec<()> {
        let size = opcode.size();
        let mode = mode_of(opcode.ea());
        let space = space_of(mode);
        let mut address = self.address_and_extension(mode)?;
        for index in selected(mask) {
            let value = self.read(address, size, space)?;
            self.set_any_register(index, sign_extend(value, size));
            address = address.wrapping_add(size.as_bytes());
        }
        // The chip reads one word too many.
        self.read(address, Size::Word, space)?;
        if let AddressMode::AddressWithPostIncrement(register) = mode {
            self.set_address_register(register, address);
        }
        Ok(())
    }

    /// Reads D0 to D7 as 0 to 7, and A0 to A7 as 8 to 15.
    fn any_register(&self, index: u8) -> u32 {
        match index {
            0..8 => self.data_register(index),
            _ => self.address_register(index - 8),
        }
    }

    fn set_any_register(&mut self, index: u8, value: u32) {
        match index {
            0..8 => self.set_data_register(index, value, Size::Long),
            _ => self.set_address_register(index - 8, value),
        }
    }

    /// Moves a value to or from every other byte of memory.
    pub(super) fn movep(&mut self, opcode: MovePOpcode) -> Exec<()> {
        let size = opcode.size();
        let register = opcode.data_reg();
        let mut address =
            self.control_address(AddressMode::AddressWithDisplacement(opcode.addr_reg()))?;
        self.next_word()?;
        let shifts = (0..size.as_bytes()).rev().map(|byte| byte * 8);
        match opcode.direction() {
            MoveDirection::RegisterToMemory => {
                let value = self.data_register(register);
                for shift in shifts {
                    self.write_data(address, value >> shift, Size::Byte, LongOrder::HighFirst)?;
                    address = address.wrapping_add(2);
                }
            }
            MoveDirection::MemoryToRegister => {
                let mut value = 0;
                for _ in shifts {
                    value = value << 8 | self.read_data(address, Size::Byte)?;
                    address = address.wrapping_add(2);
                }
                self.set_data_register(register, value, size);
            }
        }
        self.prefetch()
    }

    pub(super) fn exg(&mut self, opcode: ExgOpcode) -> Exec<()> {
        const DATA: u8 = 0b01;
        let (x, y) = match (opcode.op_mode(), opcode.mode_flag()) {
            (DATA, false) => (opcode.reg_x(), opcode.reg_y()),
            (DATA, true) => (opcode.reg_x() + 8, opcode.reg_y() + 8),
            _ => (opcode.reg_x(), opcode.reg_y() + 8),
        };
        let (old_x, old_y) = (self.any_register(x), self.any_register(y));
        self.set_any_register(x, old_y);
        self.set_any_register(y, old_x);
        self.prefetch()?;
        self.idle(2);
        Ok(())
    }

    pub(super) fn swap(&mut self, opcode: AddressOpCode) -> Exec<()> {
        let value = self.data_register(opcode.reg()).rotate_left(16);
        self.set_data_register(opcode.reg(), value, Size::Long);
        self.set_logic_flags(value, Size::Long);
        self.prefetch()
    }

    pub(super) fn link(&mut self, opcode: AddressOpCode) -> Exec<()> {
        let displacement = sign_extend(self.next_word()?.into(), Size::Word);
        // LINK A7 stores the stack pointer from before the decrement. Only the
        // 68040 stores the decremented one, although Musashi always does.
        let value = self.address_register(opcode.reg());
        let stack = self.predecrement(7, Size::Long);
        self.write_data(stack, value, Size::Long, LongOrder::HighFirst)?;
        self.set_address_register(opcode.reg(), stack);
        self.set_address_register(7, stack.wrapping_add(displacement));
        self.prefetch()
    }

    pub(super) fn unlink(&mut self, opcode: AddressOpCode) -> Exec<()> {
        let stack = self.address_register(opcode.reg());
        let value = self
            .read_data(stack, Size::Long)
            .map_err(|fault| fault.with_pc_offset(2))?;
        self.set_address_register(7, stack.wrapping_add(4));
        self.set_address_register(opcode.reg(), value);
        self.prefetch()
    }
}

/// The numbers of the bits that are set, from low to high.
fn selected(mask: u16) -> impl Iterator<Item = u8> {
    (0..16).filter(move |index| mask >> index & 1 != 0)
}

pub(super) fn sign_extend(value: u32, size: Size) -> u32 {
    match size {
        Size::Byte => value as i8 as u32,
        Size::Word => value as i16 as u32,
        Size::Long => value,
    }
}
