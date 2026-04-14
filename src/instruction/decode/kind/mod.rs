use core::ops::BitAnd;

pub mod add;
pub mod add_sub_q;
pub mod bit_ops;
pub mod branch;
pub mod cmp_eor;
pub mod div_or;
pub mod line_f;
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
