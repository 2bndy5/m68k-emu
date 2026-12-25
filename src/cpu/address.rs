//! Effective addresses and the operands they refer to.

use super::{Exec, M68k, M68kBus, access::Space};
use crate::{
    M68kDebugger,
    instruction::{AddressMode, BriefExtensionWord, EffectiveAddress, Size},
};

/// An operand whose address is already calculated.
#[derive(Debug, Clone, Copy)]
pub(super) enum Operand {
    Data(u8),
    Address(u8),
    Memory { address: u32, mode: AddressMode },
    Immediate(u32),
}

/// The addressing mode of a decoded instruction.
///
/// The decoder rejects opcodes with an invalid one, so the default is not used.
pub(super) fn mode_of(ea: EffectiveAddress) -> AddressMode {
    ea.address_mode().unwrap_or(AddressMode::Immediate)
}

impl<B: M68kBus, D: M68kDebugger> M68k<B, D> {
    pub(super) fn data_register(&self, index: u8) -> u32 {
        self.registers.data[usize::from(index & 7)]
    }

    /// Replaces the low bits of a data register.
    pub(super) fn set_data_register(&mut self, index: u8, value: u32, size: Size) {
        let register = &mut self.registers.data[usize::from(index & 7)];
        *register = size.merge_value(*register, value);
    }

    /// Reads A0 to A6, or the stack pointer of the current mode as A7.
    pub(super) fn address_register(&self, index: u8) -> u32 {
        match self.registers.addr.get(usize::from(index)) {
            Some(value) => *value,
            None if self.is_supervisor() => self.registers.ssp,
            None => self.registers.usp,
        }
    }

    pub(super) fn set_address_register(&mut self, index: u8, value: u32) {
        let is_supervisor = self.is_supervisor();
        let register = match self.registers.addr.get_mut(usize::from(index)) {
            Some(register) => register,
            None if is_supervisor => &mut self.registers.ssp,
            None => &mut self.registers.usp,
        };
        *register = value;
    }

    /// Calculates the address of an operand and takes its extension words.
    ///
    /// Postincrement and predecrement change their address register.
    pub(super) fn resolve(&mut self, ea: EffectiveAddress, size: Size) -> Exec<Operand> {
        let mode = mode_of(ea);
        let address = match mode {
            AddressMode::DataRegister(register) => return Ok(Operand::Data(register)),
            AddressMode::AddressRegister(register) => return Ok(Operand::Address(register)),
            AddressMode::Immediate => return Ok(Operand::Immediate(self.immediate(size)?)),
            AddressMode::AddressWithPostIncrement(register) => {
                let address = self.address_register(register);
                let step = size.address_offset(register);
                self.set_address_register(register, address.wrapping_add(step));
                address
            }
            AddressMode::AddressWithPreDecrement(register) => {
                self.idle(2);
                self.predecrement(register, size)
            }
            _ => self.address_and_extension(mode)?,
        };
        Ok(Operand::Memory { address, mode })
    }

    pub(super) fn predecrement(&mut self, register: u8, size: Size) -> u32 {
        let step = size.address_offset(register);
        let address = self.address_register(register).wrapping_sub(step);
        self.set_address_register(register, address);
        address
    }

    /// Calculates the address of a mode that has one without side effects.
    ///
    /// This leaves the last extension word in the queue, because a jump does
    /// not refill it. Others have to take it with [`next_word`](Self::next_word).
    pub(super) fn control_address(&mut self, mode: AddressMode) -> Exec<u32> {
        let extension_address = self.following_address();
        let displacement = self.queued as i16 as u32;
        Ok(match mode {
            AddressMode::AddressWithDisplacement(register) => {
                self.address_register(register).wrapping_add(displacement)
            }
            AddressMode::AddressWithIndex(register) => {
                self.idle(2);
                self.indexed(self.address_register(register))
            }
            AddressMode::PCWithDisplacement => extension_address.wrapping_add(displacement),
            AddressMode::PCWithIndex => {
                self.idle(2);
                self.indexed(extension_address)
            }
            AddressMode::AbsoluteShort => displacement,
            AddressMode::AbsoluteLong => {
                let high = u32::from(self.next_word()?);
                high << 16 | u32::from(self.queued)
            }
            // The decoder allows only register indirect among the rest.
            AddressMode::Address(register)
            | AddressMode::DataRegister(register)
            | AddressMode::AddressRegister(register)
            | AddressMode::AddressWithPostIncrement(register)
            | AddressMode::AddressWithPreDecrement(register) => self.address_register(register),
            AddressMode::Immediate => extension_address,
        })
    }

    /// Calculates an address and takes all its extension words.
    pub(super) fn address_and_extension(&mut self, mode: AddressMode) -> Exec<u32> {
        let address = self.control_address(mode)?;
        if has_extension(mode) {
            self.next_word()?;
        }
        Ok(address)
    }

    /// Adds the index and displacement of the queued extension word.
    fn indexed(&self, base: u32) -> u32 {
        let extension = BriefExtensionWord::from_bits(self.queued);
        let index = if extension.is_addr_reg() {
            self.address_register(extension.reg())
        } else {
            self.data_register(extension.reg())
        };
        extension.indexed_address(base, index)
    }

    /// Takes immediate data. A byte is the low half of its word.
    pub(super) fn immediate(&mut self, size: Size) -> Exec<u32> {
        let word = u32::from(self.next_word()?);
        match size {
            Size::Byte => Ok(word & 0xFF),
            Size::Word => Ok(word),
            Size::Long => Ok(word << 16 | u32::from(self.next_word()?)),
        }
    }

    pub(super) fn read_operand(&mut self, operand: Operand, size: Size) -> Exec<u32> {
        match operand {
            Operand::Data(register) => Ok(size.mask_value(self.data_register(register))),
            Operand::Address(register) => Ok(size.mask_value(self.address_register(register))),
            Operand::Immediate(value) => Ok(value),
            Operand::Memory { address, mode } => self.read_memory_operand(address, mode, size),
        }
    }

    fn read_memory_operand(&mut self, address: u32, mode: AddressMode, size: Size) -> Exec<u32> {
        self.read(address, size, space_of(mode)).map_err(|fault| {
            if let AddressMode::AddressWithPostIncrement(register) = mode
                && size == Size::Long
            {
                // The chip increments only after reading a long.
                self.set_address_register(register, address);
            }
            fault.with_pc_offset(read_pc_offset(mode, size))
        })
    }

    /// Resolves and reads an operand.
    pub(super) fn read_source(&mut self, ea: EffectiveAddress, size: Size) -> Exec<u32> {
        let operand = self.resolve(ea, size)?;
        self.read_operand(operand, size)
    }
}

/// Whether a mode with an address has at least one extension word.
pub(super) fn has_extension(mode: AddressMode) -> bool {
    matches!(
        mode,
        AddressMode::AddressWithDisplacement(_)
            | AddressMode::AddressWithIndex(_)
            | AddressMode::PCWithDisplacement
            | AddressMode::PCWithIndex
            | AddressMode::AbsoluteShort
            | AddressMode::AbsoluteLong
    )
}

pub(super) fn is_indexed(mode: AddressMode) -> bool {
    matches!(
        mode,
        AddressMode::AddressWithIndex(_) | AddressMode::PCWithIndex
    )
}

/// The correction of the saved PC when an operand read fails, as measured.
fn read_pc_offset(mode: AddressMode, size: Size) -> i32 {
    match mode {
        AddressMode::AddressWithDisplacement(_)
        | AddressMode::AddressWithIndex(_)
        | AddressMode::PCWithDisplacement
        | AddressMode::PCWithIndex => -2,
        AddressMode::AddressWithPreDecrement(_) if size == Size::Word => 2,
        _ => 0,
    }
}

pub(super) fn space_of(mode: AddressMode) -> Space {
    match mode {
        AddressMode::PCWithDisplacement | AddressMode::PCWithIndex => Space::Program,
        _ => Space::Data,
    }
}
