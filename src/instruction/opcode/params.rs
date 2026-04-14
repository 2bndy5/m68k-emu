use bitfield_struct::bitfield;

#[derive(Debug, PartialEq, Eq)]
pub enum OpCodeKind {
    BitOps,
    MoveByte,
    MoveLong,
    MoveWord,
    Misc,
    AddSubQ,
    Branch,
    MoveQ,
    DivOr,
    Sub,
    ALine,
    CmpEor,
    MulAnd,
    Add,
    Shift,
    Cpu32CoProcIo,
}

impl OpCodeKind {
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0x0 => Some(Self::BitOps),
            0x1 => Some(Self::MoveByte),
            0x2 => Some(Self::MoveLong),
            0x3 => Some(Self::MoveWord),
            0x4 => Some(Self::Misc),
            0x5 => Some(Self::AddSubQ),
            0x6 => Some(Self::Branch),
            0x7 => Some(Self::MoveQ),
            0x8 => Some(Self::DivOr),
            0x9 => Some(Self::Sub),
            0xA => Some(Self::ALine),
            0xB => Some(Self::CmpEor),
            0xC => Some(Self::MulAnd),
            0xD => Some(Self::Add),
            0xE => Some(Self::Shift),
            0xF => Some(Self::Cpu32CoProcIo),
            _ => None,
        }
    }
}

#[bitfield(u16, order = Msb)]
#[derive(PartialEq, Eq)]
pub struct InterpolateParam {
    _unused_bit: bool,
    #[bits(3)]
    reg_index: u8,
    signed: bool,
    rounding_disabled: bool,
    #[bits(2)]
    _fixed_bits: u8,
    #[bits(1, from = Size::about_operand, into = Size::operand_bits)]
    size: Size,
    #[bits(4)]
    _unused: u8,
    #[bits(3)]
    data_reg: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    Byte,
    Word,
    Long,
}

impl Size {
    pub const fn from_flag(value: u8) -> Self {
        if value == 1 { Self::Long } else { Self::Word }
    }

    pub const fn as_flag(self) -> u8 {
        match self {
            Self::Long => 1,
            _ => 0,
        }
    }

    /// Convert from binary digit used in instruction.
    pub const fn about_operand(value: u8) -> Self {
        match value & 0b11 {
            0b01 => Self::Word,
            0b10 => Self::Long,
            _ => Self::Byte,
        }
    }

    /// Convert to binary digit used in instruction.
    pub const fn operand_bits(self) -> u8 {
        match self {
            Self::Byte => 0b00,
            Self::Word => 0b01,
            Self::Long => 0b10,
        }
    }

    /// Convert from binary digit used in instruction.
    pub const fn about_operation(value: u8) -> Self {
        match value & 0b11 {
            0b11 => Self::Word,
            0b10 => Self::Long,
            _ => Self::Byte,
        }
    }

    /// Convert to binary digit used in instruction.
    pub const fn operation_bits(self) -> u8 {
        match self {
            Self::Byte => 0b00,
            Self::Word => 0b11,
            Self::Long => 0b10,
        }
    }

    pub fn as_bytes(&self) -> u32 {
        match self {
            Size::Byte => 1,
            Size::Word => 2,
            Size::Long => 4,
        }
    }

    pub fn mask(&self) -> u32 {
        match self {
            Size::Byte => 0xFF,
            Size::Word => 0xFFFF,
            Size::Long => u32::MAX,
        }
    }

    pub fn sign_bit_mask(&self) -> u32 {
        match self {
            Size::Byte => 0x80,
            Size::Word => 0x8000,
            Size::Long => 0x8000_0000,
        }
    }

    /// Number of extension words used by an immediate operand for this size.
    pub fn immediate_extension_words(&self) -> u32 {
        match self {
            Size::Long => 2,
            Size::Byte | Size::Word => 1,
        }
    }

    pub fn mask_value(&self, value: u32) -> u32 {
        value & self.mask()
    }

    /// Merges `new_value` into `original` for this operand size,
    /// preserving the upper bits of `original` that are outside the size.
    pub fn merge_value(&self, original: u32, new_value: u32) -> u32 {
        match self {
            Size::Byte => (original & !0xFF) | (new_value & 0xFF),
            Size::Word => (original & !0xFFFF) | (new_value & 0xFFFF),
            Size::Long => new_value,
        }
    }

    /// Used for predecrement/post-increment address calculations.
    pub fn address_offset(&self, register: u8) -> u32 {
        if register == 7 && matches!(self, Size::Byte) {
            2
        } else {
            self.as_bytes()
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum RotateDirection {
    Left,
    Right,
}

impl RotateDirection {
    pub const fn from_flag(value: u8) -> Self {
        if value == 1 { Self::Left } else { Self::Right }
    }

    pub const fn as_flag(self) -> u8 {
        match self {
            Self::Left => 1,
            Self::Right => 0,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum RotateMode {
    Register,
    Immediate,
}

impl RotateMode {
    pub const fn from_flag(value: u8) -> Self {
        if value == 1 {
            Self::Register
        } else {
            Self::Immediate
        }
    }

    pub const fn as_flag(self) -> u8 {
        match self {
            Self::Register => 1,
            Self::Immediate => 0,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum MoveDirection {
    RegisterToMemory,
    MemoryToRegister,
}

impl MoveDirection {
    pub const fn from_flag(value: u8) -> Self {
        if value == 1 {
            Self::MemoryToRegister
        } else {
            Self::RegisterToMemory
        }
    }

    pub const fn as_flag(self) -> u8 {
        match self {
            Self::MemoryToRegister => 1,
            Self::RegisterToMemory => 0,
        }
    }

    pub const fn from_flag_inverted(value: u8) -> Self {
        if value == 1 {
            Self::RegisterToMemory
        } else {
            Self::MemoryToRegister
        }
    }

    pub const fn as_flag_inverted(self) -> u8 {
        match self {
            Self::MemoryToRegister => 0,
            Self::RegisterToMemory => 1,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum OperationOrder {
    DnToEa,
    EaToDn,
}

impl OperationOrder {
    pub const fn from_flag(value: u8) -> Self {
        if value == 1 {
            Self::DnToEa
        } else {
            Self::EaToDn
        }
    }

    pub const fn as_flag(self) -> u8 {
        match self {
            Self::EaToDn => 0,
            Self::DnToEa => 1,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Condition {
    True,
    False,
    Higher,
    LowerOrSame,
    CarryClear,
    CarrySet,
    NotEqual,
    Equal,
    OverflowClear,
    OverflowSet,
    Plus,
    Minus,
    GreaterOrEqual,
    LessThan,
    GreaterThan,
    LesserOrEqual,
}

impl Condition {
    pub const fn from_u8(value: u8) -> Self {
        match value {
            0b0001 => Self::False,
            0b0010 => Self::Higher,
            0b0011 => Self::LowerOrSame,
            0b0100 => Self::CarryClear,
            0b0101 => Self::CarrySet,
            0b0110 => Self::NotEqual,
            0b0111 => Self::Equal,
            0b1000 => Self::OverflowClear,
            0b1001 => Self::OverflowSet,
            0b1010 => Self::Plus,
            0b1011 => Self::Minus,
            0b1100 => Self::GreaterOrEqual,
            0b1101 => Self::LessThan,
            0b1110 => Self::GreaterThan,
            0b1111 => Self::LesserOrEqual,
            _ => Self::True,
        }
    }

    pub const fn as_u8(self) -> u8 {
        match self {
            Self::True => 0b0000,
            Self::False => 0b0001,
            Self::Higher => 0b0010,
            Self::LowerOrSame => 0b0011,
            Self::CarryClear => 0b0100,
            Self::CarrySet => 0b0101,
            Self::NotEqual => 0b0110,
            Self::Equal => 0b0111,
            Self::OverflowClear => 0b1000,
            Self::OverflowSet => 0b1001,
            Self::Plus => 0b1010,
            Self::Minus => 0b1011,
            Self::GreaterOrEqual => 0b1100,
            Self::LessThan => 0b1101,
            Self::GreaterThan => 0b1110,
            Self::LesserOrEqual => 0b1111,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum ArithmeticExtendMode {
    DataRegister,
    PreDecrementAddressRegister,
}

impl ArithmeticExtendMode {
    pub const fn from_flag(value: u8) -> Self {
        if value == 1 {
            Self::PreDecrementAddressRegister
        } else {
            Self::DataRegister
        }
    }

    pub const fn as_flag(self) -> u8 {
        match self {
            Self::DataRegister => 0,
            Self::PreDecrementAddressRegister => 1,
        }
    }
}
