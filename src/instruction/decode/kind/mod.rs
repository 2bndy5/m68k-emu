use crate::instruction::{AddressMode, EffectiveAddress};

pub mod add_sub;
pub mod add_sub_q;
pub mod and_or;
pub mod bit_ops;
pub mod branch;
pub mod cmp_eor;
pub mod misc;
pub mod move_;
pub mod move_q;
pub mod shift;

/// Whether the bits in `mask` are those of `magic`.
fn is_magic_mask(instruction: u16, magic: u16, mask: u16) -> bool {
    instruction & mask == magic
}

/// The addressing mode in the low 6 bits, or [`None`] if there is no such mode.
fn address_mode(instruction: u16) -> Option<AddressMode> {
    EffectiveAddress::from_bits(instruction as u8).address_mode()
}

/// The size field in bits 6-7, where `0b11` is not a size.
fn size_bits(instruction: u16) -> u16 {
    (instruction >> 6) & 0b11
}

/// Whether `mode` can be read with the size in bits 6-7.
///
/// Address registers have no byte form.
fn is_readable(instruction: u16, mode: &AddressMode) -> bool {
    mode.is_data() || size_bits(instruction) != 0
}

fn is_data_alterable(mode: &AddressMode) -> bool {
    mode.is_data() && mode.is_alterable()
}

fn is_memory_alterable(mode: &AddressMode) -> bool {
    mode.is_memory() && mode.is_alterable()
}
