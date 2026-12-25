/// The chip to emulate. It decides which instructions exist.
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Model {
    /// The original MC68000 (also MC68HC000 and MC68SEC000).
    #[default]
    M68000,
}
