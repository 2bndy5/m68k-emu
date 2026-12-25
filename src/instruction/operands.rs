use super::opcode::{ArithmeticExtendMode, Size};
use bitfield_struct::bitfield;

/// This word sometimes accompanies an instruction to describe its operands.
#[bitfield(u16, order = Msb)]
pub struct BriefExtensionWord {
    #[bits(1, from = ArithmeticExtendMode::from_flag, into = ArithmeticExtendMode::as_flag)]
    pub mode: ArithmeticExtendMode,
    #[bits(3)]
    pub reg: u8,
    #[bits(1, from = Size::from_flag, into = Size::as_flag)]
    pub size: Size,
    #[bits(2)]
    pub scale: u8,
    _unused: bool,
    pub displacement: u8,
}

impl BriefExtensionWord {
    /// Signed 8-bit displacement from a brief extension word.
    pub fn displacement_u32(&self) -> u32 {
        self.displacement() as i8 as u32
    }

    /// Applies word/long index sizing to a raw index register value.
    pub fn index_value_from_register(&self, register_value: u32) -> u32 {
        match self.size() {
            Size::Word => (register_value as i16) as u32,
            Size::Long | Size::Byte => register_value,
        }
    }

    /// Resolves the effective index value by selecting Dn/An according to `mode`.
    pub fn index_value_with<F>(
        &self,
        data_registers: &[u32; 8],
        mut read_address_register: F,
    ) -> u32
    where
        F: FnMut(usize) -> u32,
    {
        let register_index = self.reg() as usize;
        let register_value = match self.mode() {
            ArithmeticExtendMode::DataRegister => data_registers[register_index],
            ArithmeticExtendMode::PreDecrementAddressRegister => {
                read_address_register(register_index)
            }
        };

        self.index_value_from_register(register_value)
    }

    /// Combines `base + index + displacement` using this extension word.
    pub fn indexed_address_with<F>(
        &self,
        base: u32,
        data_registers: &[u32; 8],
        read_address_register: F,
    ) -> u32
    where
        F: FnMut(usize) -> u32,
    {
        base.wrapping_add(self.index_value_with(data_registers, read_address_register))
            .wrapping_add(self.displacement_u32())
    }
}

/// For M68020
#[bitfield(u16, order = Msb)]
pub struct FullExtensionWord {
    pub is_addr_reg: bool,
    #[bits(3)]
    pub reg: u8,
    #[bits(1, from = Size::from_flag, into = Size::as_flag)]
    pub size: Size,
    #[bits(2, from = ScaleFactor::from_u8, into = ScaleFactor::as_u8)]
    scale: ScaleFactor,
    _unused: bool,
    pub base_reg_suppress: bool,
    index_suppress: bool,
    #[bits(2)]
    pub base_displacement_size: u8,
    _unused1: bool,
    index_indirect_selection: bool,
    #[bits(2, from = OuterDisplacementSize::from_u8, into = OuterDisplacementSize::as_u8)]
    outer_displacement_size: OuterDisplacementSize,
}

/// The scale factor for index registers in a full extension word.
#[derive(Debug, PartialEq, Eq)]
pub struct ScaleFactor(pub u8);

impl ScaleFactor {
    /// Convert into the binary representation used in the opcode.
    pub const fn as_u8(self) -> u8 {
        match self.0 {
            1 => 0,
            8 => 0b11,
            _ => self.0 >> 1,
        }
    }

    /// Convert from the binary representation used in the opcode.
    pub const fn from_u8(value: u8) -> Self {
        match value & 0b11 {
            0 => Self(1),
            0b11 => Self(8),
            _ => Self(value << 1),
        }
    }
}

/// The size of an optional outer displacement in a full extension word.
#[derive(Debug, PartialEq, Eq)]
pub enum OuterDisplacementSize {
    /// There is none.
    Null,
    /// A word.
    Word,
    /// A long.
    Long,
}

impl OuterDisplacementSize {
    /// Convert from the binary representation used in the opcode.
    pub const fn from_u8(value: u8) -> Self {
        match value {
            2 => Self::Word,
            3 => Self::Long,
            _ => Self::Null,
        }
    }

    /// Convert into the binary representation used in the opcode.
    pub const fn as_u8(self) -> u8 {
        match self {
            Self::Null => 0,
            Self::Word => 2,
            Self::Long => 3,
        }
    }
}

pub enum MemoryAction {
    None,
    IndirectPreIndexed(OuterDisplacementSize),
    IndirectPostIndexed(OuterDisplacementSize),
    MemoryIndirect(OuterDisplacementSize),
}

impl FullExtensionWord {
    /// Decodes the memory action based on the extension word fields.
    ///
    /// Namely this is affected by the fields:
    ///
    /// - `Self::index_suppress`
    /// - `Self::index_indirect_selection`
    /// - `Self::outer_displacement_size`
    ///
    /// It is an error to interpret the above fields independently from this function.
    ///
    /// Returns `None` if the extension word does not specify a valid memory action,
    /// e.g. outer displacement size is 0
    /// or the binary bits form a "reserved"/unsupported format.
    pub fn decode_memory_action(&self) -> MemoryAction {
        if self.index_suppress() {
            MemoryAction::MemoryIndirect(self.outer_displacement_size())
        } else {
            if self.index_indirect_selection() {
                MemoryAction::IndirectPostIndexed(self.outer_displacement_size())
            } else {
                MemoryAction::IndirectPreIndexed(self.outer_displacement_size())
            }
        }
    }
}
