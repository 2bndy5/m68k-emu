use bitfield_struct::bitfield;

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
    pub fn address_mode(&self) -> Option<AddressMode> {
        match (self.mode(), self.reg()) {
            (0b000, reg) => Some(AddressMode::DataRegister(reg)),
            (0b001, reg) => Some(AddressMode::AddressRegister(reg)),
            (0b010, reg) => Some(AddressMode::Address(reg)),
            (0b011, reg) => Some(AddressMode::AddressWithPostIncrement(reg)),
            (0b100, reg) => Some(AddressMode::AddressWithPreDecrement(reg)),
            (0b101, reg) => Some(AddressMode::AddressWithDisplacement(reg)),
            (0b110, reg) => Some(AddressMode::AddressWithIndex(reg)),
            (0b111, 0b000) => Some(AddressMode::AbsoluteShort),
            (0b111, 0b001) => Some(AddressMode::AbsoluteLong),
            (0b111, 0b010) => Some(AddressMode::PCWithDisplacement),
            (0b111, 0b011) => Some(AddressMode::PCWithIndex),
            (0b111, 0b100) => Some(AddressMode::Immediate),
            _ => None,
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
