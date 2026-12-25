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
    /// Whether this mode can hold any data, which excludes address registers.
    pub const fn is_data(&self) -> bool {
        !matches!(self, Self::AddressRegister(_))
    }

    /// Whether this mode refers to memory, including immediate data.
    pub const fn is_memory(&self) -> bool {
        !matches!(self, Self::DataRegister(_) | Self::AddressRegister(_))
    }

    /// Whether this mode names an address without accessing it.
    pub const fn is_control(&self) -> bool {
        self.is_memory()
            && !matches!(
                self,
                Self::AddressWithPostIncrement(_)
                    | Self::AddressWithPreDecrement(_)
                    | Self::Immediate
            )
    }

    /// Whether this mode can be written to.
    pub const fn is_alterable(&self) -> bool {
        !matches!(
            self,
            Self::PCWithDisplacement | Self::PCWithIndex | Self::Immediate
        )
    }

    pub fn extension_word_count(&self) -> u32 {
        match self {
            Self::AddressWithDisplacement(_) | Self::AddressWithIndex(_) | Self::AbsoluteShort => 1,
            Self::AbsoluteLong => 2,
            _ => 0,
        }
    }
}
