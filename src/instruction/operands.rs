use super::opcode::Size;
use bitfield_struct::bitfield;

/// The extension word of the addressing modes with an index register.
#[bitfield(u16, order = Msb)]
pub struct BriefExtensionWord {
    pub is_addr_reg: bool,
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
    /// Adds the index and the displacement to `base`.
    ///
    /// `register` is the value of the index register.
    pub fn indexed_address(&self, base: u32, register: u32) -> u32 {
        base.wrapping_add(self.size().sign_extend(register))
            .wrapping_add(Size::Byte.sign_extend(self.displacement().into()))
    }
}

/// The longer form of this word, which the 68020 introduced.
#[bitfield(u16, order = Msb)]
pub struct FullExtensionWord {
    pub is_addr_reg: bool,
    #[bits(3)]
    pub reg: u8,
    #[bits(1, from = Size::from_flag, into = Size::as_flag)]
    pub size: Size,
    #[bits(2, from = ScaleFactor::from_u8, into = ScaleFactor::as_u8)]
    pub scale: ScaleFactor,
    _unused: bool,
    pub base_reg_suppress: bool,
    index_suppress: bool,
    #[bits(2)]
    pub base_displacement_size: u8,
    _unused1: bool,
    /// Only means something together with `index_suppress`.
    #[bits(3)]
    index_indirect_selection: u8,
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

/// The size of the displacement that is added after the extra memory access.
#[derive(Debug, PartialEq, Eq)]
pub enum OuterDisplacementSize {
    /// There is none.
    Null,
    /// A word.
    Word,
    /// A long.
    Long,
}

/// The extra memory access of an addressing mode with a [`FullExtensionWord`].
#[derive(Debug, PartialEq, Eq)]
pub enum MemoryAction {
    /// There is none.
    None,
    /// The index is added before the access.
    IndirectPreIndexed(OuterDisplacementSize),
    /// The index is added after the access.
    IndirectPostIndexed(OuterDisplacementSize),
    /// There is no index.
    MemoryIndirect(OuterDisplacementSize),
}

impl FullExtensionWord {
    /// The extra memory access, or [`None`] if the bits are reserved.
    pub fn memory_action(&self) -> Option<MemoryAction> {
        let selection = self.index_indirect_selection();
        let size = match selection & 0b11 {
            0b00 if selection == 0 => return Some(MemoryAction::None),
            0b00 => return None,
            0b01 => OuterDisplacementSize::Null,
            0b10 => OuterDisplacementSize::Word,
            _ => OuterDisplacementSize::Long,
        };
        let is_post_indexed = selection & 0b100 != 0;
        match (self.index_suppress(), is_post_indexed) {
            (true, true) => None,
            (true, false) => Some(MemoryAction::MemoryIndirect(size)),
            (false, true) => Some(MemoryAction::IndirectPostIndexed(size)),
            (false, false) => Some(MemoryAction::IndirectPreIndexed(size)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{FullExtensionWord, MemoryAction, OuterDisplacementSize};

    /// Table 2-2 of the programmer's reference manual.
    #[test]
    fn memory_action_follows_the_manual() {
        use MemoryAction::{IndirectPostIndexed, IndirectPreIndexed, MemoryIndirect};
        use OuterDisplacementSize::{Long, Null, Word};
        let actions = |index_suppress: u16| {
            [0, 1, 2, 3, 4, 5, 6, 7].map(|selection| {
                FullExtensionWord::from_bits(0x0100 | index_suppress << 6 | selection)
                    .memory_action()
            })
        };
        assert_eq!(
            actions(0),
            [
                Some(MemoryAction::None),
                Some(IndirectPreIndexed(Null)),
                Some(IndirectPreIndexed(Word)),
                Some(IndirectPreIndexed(Long)),
                None,
                Some(IndirectPostIndexed(Null)),
                Some(IndirectPostIndexed(Word)),
                Some(IndirectPostIndexed(Long)),
            ]
        );
        assert_eq!(
            actions(1),
            [
                Some(MemoryAction::None),
                Some(MemoryIndirect(Null)),
                Some(MemoryIndirect(Word)),
                Some(MemoryIndirect(Long)),
                None,
                None,
                None,
                None,
            ]
        );
    }
}
