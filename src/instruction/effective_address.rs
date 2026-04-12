use bitfield_struct::bitfield;

use crate::M68kError;

#[bitfield(u8, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct EffectiveAddress {
    _unused0: bool,
    _unused: bool,
    #[bits(3)]
    pub mode: u8,
    #[bits(3)]
    pub reg: u8,
}

impl EffectiveAddress {
    pub fn address_mode(&self) -> Result<AddressMode, M68kError> {
        match (self.mode(), self.reg()) {
            (0b000, reg) => Ok(AddressMode::DataRegister(reg)),
            (0b001, reg) => Ok(AddressMode::AddressRegister(reg)),
            (0b010, reg) => Ok(AddressMode::Address(reg)),
            (0b011, reg) => Ok(AddressMode::AddressWithPostIncrement(reg)),
            (0b100, reg) => Ok(AddressMode::AddressWithPreDecrement(reg)),
            (0b101, reg) => Ok(AddressMode::AddressWithDisplacement(reg)),
            (0b110, reg) => Ok(AddressMode::AddressWithIndex(reg)),
            (0b111, 0b000) => Ok(AddressMode::AbsoluteShort),
            (0b111, 0b001) => Ok(AddressMode::AbsoluteLong),
            (0b111, 0b010) => Ok(AddressMode::PCWithDisplacement),
            (0b111, 0b011) => Ok(AddressMode::PCWithIndex),
            (0b111, 0b100) => Ok(AddressMode::Immediate),
            _ => Err(M68kError::InvalidAddressMode),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressMode {
    DataRegister(u8),
    AddressRegister(u8),
    Address(u8),
    AddressWithPostIncrement(u8),
    AddressWithPreDecrement(u8),
    AddressWithDisplacement(u8),
    AddressWithIndex(u8),
    PCWithDisplacement,
    PCWithIndex,
    AbsoluteShort,
    AbsoluteLong,
    Immediate,
}

impl AddressMode {
    pub fn extension_word_count(&self) -> u32 {
        match self {
            Self::AddressWithDisplacement(_) | Self::AddressWithIndex(_) | Self::AbsoluteShort => 1,
            Self::AbsoluteLong => 2,
            _ => 0,
        }
    }
}
