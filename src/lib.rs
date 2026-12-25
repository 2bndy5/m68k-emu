//! A Motorola 68000 emulator for `no_std` environments.
//!
//! The CPU is accurate to the bus access: a machine learns about every access
//! in order, with the clock at which it starts, and can delay it.
//!
//! To use it, implement [`M68kBus`] for the machine around the CPU. Then call
//! [`M68k::step`] or [`M68k::run_until`].
//!
//! ```
//! use m68k_emu::{Access, BusFault, Lanes, M68k, M68kBus, Reply, Wait};
//!
//! /// 64 KiB of RAM and nothing else.
//! struct FlatMemory([u16; 0x8000]);
//!
//! impl FlatMemory {
//!     fn word(&mut self, access: Access) -> Result<&mut u16, BusFault> {
//!         self.0.get_mut(access.address as usize / 2).ok_or(BusFault)
//!     }
//! }
//!
//! impl M68kBus for FlatMemory {
//!     fn read(&mut self, access: Access) -> Result<Reply, BusFault> {
//!         let data = *self.word(access)?;
//!         Ok(Reply { data, wait: 0 })
//!     }
//!
//!     fn write(&mut self, access: Access, data: u16) -> Result<Wait, BusFault> {
//!         let word = self.word(access)?;
//!         *word = match access.lanes {
//!             Lanes::Word => data,
//!             Lanes::Upper => *word & 0x00FF | data & 0xFF00,
//!             Lanes::Lower => *word & 0xFF00 | data & 0x00FF,
//!         };
//!         Ok(Wait(0))
//!     }
//! }
//!
//! let mut memory = FlatMemory([0; 0x8000]);
//! memory.0[..4].copy_from_slice(&[0x0000, 0x8000, 0x0000, 0x1000]); // SSP, PC
//! memory.0[0x1000 / 2] = 0x702A; // MOVEQ #42,D0
//!
//! let mut cpu = M68k::new(memory);
//! assert_eq!(cpu.step(), 40); // reset
//! assert_eq!(cpu.step(), 4); // MOVEQ
//! assert_eq!(cpu.state().registers.data(0), Some(42));
//! ```
#![no_std]
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![warn(missing_docs)]

mod cpu;
pub use cpu::{
    Access, Acknowledge, BusFault, CpuState, ExceptionVector, FunctionCode, Lanes, M68k, M68kBus,
    Reply, RunState, SNAPSHOT_LENGTH, SnapshotError, TestAndSetFault, Wait,
};

mod debugger;
pub use debugger::{M68kDebugger, NullDebugger};

/// The structure of instructions.
pub mod instruction;
pub use instruction::OpCode;

mod model;
pub use model::Model;

mod register;
pub use register::{ControlCodeRegister, Registers, StatusRegister, SystemByte};
