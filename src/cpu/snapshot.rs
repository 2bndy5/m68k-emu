//! Converts a [`CpuState`] to and from bytes.
//!
//! All numbers are big-endian. The layout is:
//!
//! | Bytes | Content |
//! | --- | --- |
//! | 1 | Version, which is 1 |
//! | 1 | Run state, in the order of [`RunState`] |
//! | 1 | Whether a trace exception is pending |
//! | 1 | Interrupt level |
//! | 32 | D0 to D7 |
//! | 28 | A0 to A6 |
//! | 16 | USP, SSP, PC, VBR |
//! | 2 | SR |
//! | 4 | Prefetched words |
//! | 8 | Clock |

use super::{CpuState, RunState};
use crate::{Registers, StatusRegister};

const VERSION: u8 = 1;
const HEADER_LENGTH: usize = 4;
const LONG_COUNT: usize = 8 + 7 + 4;

/// The size of a saved [`CpuState`].
pub const SNAPSHOT_LENGTH: usize = HEADER_LENGTH + 4 * LONG_COUNT + 2 + 4 + 8;

/// Why bytes do not contain a [`CpuState`].
#[non_exhaustive]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SnapshotError {
    /// The bytes have another layout than this version of the crate reads.
    UnsupportedVersion(u8),
    /// The byte for the run state has no meaning.
    InvalidRunState(u8),
}

impl core::fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::UnsupportedVersion(version) => {
                write!(f, "unsupported snapshot version {version}")
            }
            Self::InvalidRunState(value) => write!(f, "invalid run state {value}"),
        }
    }
}

impl core::error::Error for SnapshotError {}

impl RunState {
    const fn to_byte(self) -> u8 {
        match self {
            Self::Reset => 0,
            Self::Running => 1,
            Self::Stopped => 2,
            Self::Halted => 3,
        }
    }

    const fn from_byte(value: u8) -> Result<Self, SnapshotError> {
        match value {
            0 => Ok(Self::Reset),
            1 => Ok(Self::Running),
            2 => Ok(Self::Stopped),
            3 => Ok(Self::Halted),
            _ => Err(SnapshotError::InvalidRunState(value)),
        }
    }
}

/// Fills a buffer from the front.
struct Writer<'a>(&'a mut [u8]);

impl Writer<'_> {
    fn put<const N: usize>(&mut self, value: [u8; N]) {
        if let Some((target, rest)) = core::mem::take(&mut self.0).split_first_chunk_mut() {
            *target = value;
            self.0 = rest;
        }
    }
}

/// Empties a buffer from the front.
struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    /// Returns zeros after the end, which the fixed length rules out.
    fn take<const N: usize>(&mut self) -> [u8; N] {
        match self.0.split_first_chunk() {
            Some((value, rest)) => {
                self.0 = rest;
                *value
            }
            None => [0; N],
        }
    }

    fn byte(&mut self) -> u8 {
        u8::from_be_bytes(self.take())
    }

    fn word(&mut self) -> u16 {
        u16::from_be_bytes(self.take())
    }

    fn long(&mut self) -> u32 {
        u32::from_be_bytes(self.take())
    }
}

impl CpuState {
    /// Saves the state in a stable format.
    ///
    /// This does not include memory and devices.
    pub fn to_bytes(&self) -> [u8; SNAPSHOT_LENGTH] {
        let mut bytes = [0; SNAPSHOT_LENGTH];
        let mut writer = Writer(&mut bytes);
        writer.put([
            VERSION,
            self.run_state.to_byte(),
            self.trace_pending.into(),
            self.interrupt_level,
        ]);
        let registers = &self.registers;
        let pointers = [
            registers.usp,
            registers.ssp,
            registers.pc,
            registers.vector_base,
        ];
        for value in registers
            .data
            .iter()
            .chain(&registers.addr)
            .chain(&pointers)
        {
            writer.put(value.to_be_bytes());
        }
        writer.put(registers.status.into_bits().to_be_bytes());
        for word in self.prefetch {
            writer.put(word.to_be_bytes());
        }
        writer.put(self.clock.to_be_bytes());
        bytes
    }

    /// Restores a state saved with [`to_bytes`](Self::to_bytes).
    ///
    /// Bits that a 68000 does not have are cleared.
    pub fn from_bytes(bytes: &[u8; SNAPSHOT_LENGTH]) -> Result<Self, SnapshotError> {
        let mut reader = Reader(bytes);
        let version = reader.byte();
        if version != VERSION {
            return Err(SnapshotError::UnsupportedVersion(version));
        }
        let run_state = RunState::from_byte(reader.byte())?;
        let trace_pending = reader.byte() != 0;
        let interrupt_level = reader.byte() & 7;
        // The fields are read in the order in which they are written here.
        let registers = Registers {
            data: core::array::from_fn(|_| reader.long()),
            addr: core::array::from_fn(|_| reader.long()),
            usp: reader.long(),
            ssp: reader.long(),
            pc: reader.long(),
            vector_base: reader.long(),
            status: StatusRegister::from_bits_68000(reader.word()),
        };
        Ok(Self {
            registers,
            prefetch: core::array::from_fn(|_| reader.word()),
            run_state,
            trace_pending,
            interrupt_level,
            clock: u64::from_be_bytes(reader.take()),
        })
    }
}
