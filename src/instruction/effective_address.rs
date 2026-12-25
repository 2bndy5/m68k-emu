use bitfield_struct::bitfield;

/// The six bits that select an addressing mode.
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
    /// The addressing mode, or [`None`] if these bits do not stand for one.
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

/// How an instruction finds an operand. The number selects a register.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressMode {
    /// `Dn`.
    DataRegister(u8),
    /// `An`.
    AddressRegister(u8),
    /// `(An)`.
    Address(u8),
    /// `(An)+`.
    AddressWithPostIncrement(u8),
    /// `-(An)`.
    AddressWithPreDecrement(u8),
    /// `(d16,An)`.
    AddressWithDisplacement(u8),
    /// `(d8,An,Xn)`.
    AddressWithIndex(u8),
    /// `(d16,PC)`.
    PCWithDisplacement,
    /// `(d8,PC,Xn)`.
    PCWithIndex,
    /// `(xxx).W`.
    AbsoluteShort,
    /// `(xxx).L`.
    AbsoluteLong,
    /// `#<data>`.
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
}
