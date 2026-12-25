use bitfield_struct::bitfield;

/// The instruction group, from the highest 4 bits of the first word.
#[derive(Debug, PartialEq, Eq)]
pub enum OpCodeKind {
    /// Bit manipulation, `MOVEP` and immediate operations.
    BitOps,
    /// `MOVE.B`.
    MoveByte,
    /// `MOVE.L` and `MOVEA.L`.
    MoveLong,
    /// `MOVE.W` and `MOVEA.W`.
    MoveWord,
    /// Miscellaneous.
    Misc,
    /// `ADDQ`, `SUBQ`, `Scc` and `DBcc`.
    AddSubQ,
    /// `Bcc`, `BRA` and `BSR`.
    Branch,
    /// `MOVEQ`.
    MoveQ,
    /// `OR`, `DIVU`, `DIVS` and `SBCD`.
    DivOr,
    /// `SUB`, `SUBA` and `SUBX`.
    Sub,
    /// Line A, which is unassigned.
    ALine,
    /// `CMP`, `CMPA`, `CMPM` and `EOR`.
    CmpEor,
    /// `AND`, `MULU`, `MULS`, `ABCD` and `EXG`.
    MulAnd,
    /// `ADD`, `ADDA` and `ADDX`.
    Add,
    /// Shifts and rotates.
    Shift,
    /// Line F, for coprocessors.
    FLine,
}

impl OpCodeKind {
    /// The group of an instruction.
    pub const fn of(instruction: u16) -> Self {
        match instruction >> 12 {
            0x0 => Self::BitOps,
            0x1 => Self::MoveByte,
            0x2 => Self::MoveLong,
            0x3 => Self::MoveWord,
            0x4 => Self::Misc,
            0x5 => Self::AddSubQ,
            0x6 => Self::Branch,
            0x7 => Self::MoveQ,
            0x8 => Self::DivOr,
            0x9 => Self::Sub,
            0xA => Self::ALine,
            0xB => Self::CmpEor,
            0xC => Self::MulAnd,
            0xD => Self::Add,
            0xE => Self::Shift,
            _ => Self::FLine,
        }
    }
}

/// The second word of the table instructions `TBLU` and `TBLS` of the CPU32.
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
    #[bits(2, from = Size::about_operand, into = Size::operand_bits)]
    size: Size,
    #[bits(3)]
    _unused: u8,
    #[bits(3)]
    data_reg: u8,
}

/// The size of an operand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Size {
    /// 8 bits.
    Byte,
    /// 16 bits.
    Word,
    /// 32 bits.
    Long,
}

impl Size {
    /// Converts from the bit in an instruction.
    pub const fn from_flag(value: u8) -> Self {
        if value == 1 { Self::Long } else { Self::Word }
    }

    /// Converts to the bit in an instruction.
    pub const fn as_flag(self) -> u8 {
        match self {
            Self::Long => 1,
            _ => 0,
        }
    }

    /// Converts from the size field that most instructions have.
    pub const fn about_operand(value: u8) -> Self {
        match value & 0b11 {
            0b01 => Self::Word,
            0b10 => Self::Long,
            _ => Self::Byte,
        }
    }

    /// Converts to the size field that most instructions have.
    pub const fn operand_bits(self) -> u8 {
        match self {
            Self::Byte => 0b00,
            Self::Word => 0b01,
            Self::Long => 0b10,
        }
    }

    /// Converts from the size field of `MOVE`, `MOVEA` and `CHK`.
    pub const fn about_operation(value: u8) -> Self {
        match value & 0b11 {
            0b11 => Self::Word,
            0b10 => Self::Long,
            _ => Self::Byte,
        }
    }

    /// Converts to the size field of `MOVE`, `MOVEA` and `CHK`.
    pub const fn operation_bits(self) -> u8 {
        match self {
            Self::Byte => 0b00,
            Self::Word => 0b11,
            Self::Long => 0b10,
        }
    }

    /// The number of bytes.
    pub fn as_bytes(&self) -> u32 {
        match self {
            Size::Byte => 1,
            Size::Word => 2,
            Size::Long => 4,
        }
    }

    /// A mask of all bits of this size.
    pub fn mask(&self) -> u32 {
        match self {
            Size::Byte => 0xFF,
            Size::Word => 0xFFFF,
            Size::Long => u32::MAX,
        }
    }

    /// A mask of the highest bit of this size.
    pub fn sign_bit_mask(&self) -> u32 {
        match self {
            Size::Byte => 0x80,
            Size::Word => 0x8000,
            Size::Long => 0x8000_0000,
        }
    }

    /// Clears the bits of `value` outside this size.
    pub fn mask_value(&self, value: u32) -> u32 {
        value & self.mask()
    }

    /// Merges `new_value` into `original` for this operand size,
    /// preserving the upper bits of `original` that are outside the size.
    pub fn merge_value(&self, original: u32, new_value: u32) -> u32 {
        original & !self.mask() | new_value & self.mask()
    }

    /// Extends the sign of a value of this size to 32 bits.
    pub const fn sign_extend(self, value: u32) -> u32 {
        match self {
            Size::Byte => value as i8 as u32,
            Size::Word => value as i16 as u32,
            Size::Long => value,
        }
    }

    /// How far a predecrement or postincrement moves an address register.
    ///
    /// The stack pointer stays even, so a byte moves it by 2.
    pub fn address_offset(&self, register: u8) -> u32 {
        if register == 7 && matches!(self, Size::Byte) {
            2
        } else {
            self.as_bytes()
        }
    }
}

/// The direction of a shift or rotate.
#[derive(Debug, PartialEq, Eq)]
pub enum RotateDirection {
    /// Towards the highest bit.
    Left,
    /// Towards the lowest bit.
    Right,
}

impl RotateDirection {
    /// Converts from the bit in an instruction.
    pub const fn from_flag(value: u8) -> Self {
        if value == 1 { Self::Left } else { Self::Right }
    }

    /// Converts to the bit in an instruction.
    pub const fn as_flag(self) -> u8 {
        match self {
            Self::Left => 1,
            Self::Right => 0,
        }
    }
}

/// Where a shift or rotate takes its count from.
#[derive(Debug, PartialEq, Eq)]
pub enum RotateMode {
    /// From a data register.
    Register,
    /// From the instruction.
    Immediate,
}

impl RotateMode {
    /// Converts from the bit in an instruction.
    pub const fn from_flag(value: u8) -> Self {
        if value == 1 {
            Self::Register
        } else {
            Self::Immediate
        }
    }

    /// Converts to the bit in an instruction.
    pub const fn as_flag(self) -> u8 {
        match self {
            Self::Register => 1,
            Self::Immediate => 0,
        }
    }
}

/// The direction of a move between a register and memory.
#[derive(Debug, PartialEq, Eq)]
pub enum MoveDirection {
    /// From a register to memory.
    RegisterToMemory,
    /// From memory to a register.
    MemoryToRegister,
}

impl MoveDirection {
    /// Converts from the bit in an instruction.
    pub const fn from_flag(value: u8) -> Self {
        if value == 1 {
            Self::MemoryToRegister
        } else {
            Self::RegisterToMemory
        }
    }

    /// Converts to the bit in an instruction.
    pub const fn as_flag(self) -> u8 {
        match self {
            Self::MemoryToRegister => 1,
            Self::RegisterToMemory => 0,
        }
    }

    /// Converts from the bit in an instruction that has the opposite meaning.
    pub const fn from_flag_inverted(value: u8) -> Self {
        if value == 1 {
            Self::RegisterToMemory
        } else {
            Self::MemoryToRegister
        }
    }

    /// Converts to the bit in an instruction that has the opposite meaning.
    pub const fn as_flag_inverted(self) -> u8 {
        match self {
            Self::MemoryToRegister => 0,
            Self::RegisterToMemory => 1,
        }
    }
}

/// Which operand receives the result.
#[derive(Debug, PartialEq, Eq)]
pub enum OperationOrder {
    /// The operand at the effective address.
    DnToEa,
    /// The data register.
    EaToDn,
}

impl OperationOrder {
    /// Converts from the bit in an instruction.
    pub const fn from_flag(value: u8) -> Self {
        if value == 1 {
            Self::DnToEa
        } else {
            Self::EaToDn
        }
    }

    /// Converts to the bit in an instruction.
    pub const fn as_flag(self) -> u8 {
        match self {
            Self::EaToDn => 0,
            Self::DnToEa => 1,
        }
    }
}

/// A condition of `Bcc`, `DBcc` and `Scc`.
#[derive(Debug, PartialEq, Eq)]
pub enum Condition {
    /// `T`: always.
    True,
    /// `F`: never.
    False,
    /// `HI`: higher, unsigned.
    Higher,
    /// `LS`: lower or the same, unsigned.
    LowerOrSame,
    /// `CC`: C is clear.
    CarryClear,
    /// `CS`: C is set.
    CarrySet,
    /// `NE`: not equal.
    NotEqual,
    /// `EQ`: equal.
    Equal,
    /// `VC`: V is clear.
    OverflowClear,
    /// `VS`: V is set.
    OverflowSet,
    /// `PL`: N is clear.
    Plus,
    /// `MI`: N is set.
    Minus,
    /// `GE`: greater or equal, signed.
    GreaterOrEqual,
    /// `LT`: less, signed.
    LessThan,
    /// `GT`: greater, signed.
    GreaterThan,
    /// `LE`: less or equal, signed.
    LesserOrEqual,
}

impl Condition {
    /// Converts from the 4 bits in an instruction.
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

    /// Converts to the 4 bits in an instruction.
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

/// The operands of `ADDX`, `SUBX`, `ABCD` and `SBCD`.
#[derive(Debug, PartialEq, Eq)]
pub enum ArithmeticExtendMode {
    /// Data registers.
    DataRegister,
    /// Memory, through predecremented address registers.
    PreDecrementAddressRegister,
}

impl ArithmeticExtendMode {
    /// Converts from the bit in an instruction.
    pub const fn from_flag(value: u8) -> Self {
        if value == 1 {
            Self::PreDecrementAddressRegister
        } else {
            Self::DataRegister
        }
    }

    /// Converts to the bit in an instruction.
    pub const fn as_flag(self) -> u8 {
        match self {
            Self::DataRegister => 0,
            Self::PreDecrementAddressRegister => 1,
        }
    }
}
