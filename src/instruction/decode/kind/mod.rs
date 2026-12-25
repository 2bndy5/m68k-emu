use core::ops::BitAnd;

use crate::instruction::{AddressMode, EffectiveAddress};

pub mod add;
pub mod add_sub_q;
pub mod bit_ops;
pub mod branch;
pub mod cmp_eor;
pub mod div_or;
pub mod misc;
pub mod move_;
pub mod move_q;
pub mod mul_and;
pub mod shift;
pub mod sub;

pub(super) fn is_magic_mask<T, M>(instruction: T, magic: M, mask: T) -> bool
where
    T: BitAnd,
    T::Output: PartialEq<M>,
{
    (instruction & mask) == magic
}

/// The addressing mode in the low 6 bits, or [`None`] if there is no such mode.
fn address_mode(instruction: u16) -> Option<AddressMode> {
    EffectiveAddress::from_bits(instruction as u8)
        .address_mode()
        .ok()
}

/// The size field in bits 6-7, where `0b11` is not a size.
fn size_bits(instruction: u16) -> u16 {
    (instruction >> 6) & 0b11
}

fn is_byte(instruction: u16) -> bool {
    size_bits(instruction) == 0
}

/// Whether `mode` can be read with the size in bits 6-7.
///
/// Address registers have no byte form.
fn is_readable(instruction: u16, mode: &AddressMode) -> bool {
    mode.is_data() || !is_byte(instruction)
}

fn is_data_alterable(mode: &AddressMode) -> bool {
    mode.is_data() && mode.is_alterable()
}

fn is_memory_alterable(mode: &AddressMode) -> bool {
    mode.is_memory() && mode.is_alterable()
}
