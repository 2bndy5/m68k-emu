use crate::{M68k, M68kBus};

/// The state of the M68k CPU.
#[derive(Debug, PartialEq, Eq, Default)]
pub enum M68kState {
    /// Before the CPU is running, this state instigates initialization.
    #[default]
    Init,
    /// The CPU is running and executing instructions.
    Running,
    /// The CPU is stopped.
    Stopped,
}

/// The required minimum length of a byte array needed to save or load the CPU registers.
pub const SNAPSHOT_LENGTH: usize = 78;

/// A trait to implement saving/loading a snapshot of the M68k registers.
///
/// Saving/loading the state of memory (used by the [`M68kBus`] trait) is
/// separate from this trait.
pub trait M68kSnapshot {
    /// Save the current state of the M68k registers into a byte array.
    fn save(&self) -> [u8; SNAPSHOT_LENGTH];

    /// Load the state of the M68k registers from a byte array.
    fn load(&mut self, data: &[u8; SNAPSHOT_LENGTH]);
}

impl<B> M68kSnapshot for M68k<B>
where
    B: M68kBus,
{
    fn save(&self) -> [u8; SNAPSHOT_LENGTH] {
        self.registers.save()
    }

    fn load(&mut self, data: &[u8; SNAPSHOT_LENGTH]) {
        self.registers.load(*data);
    }
}
