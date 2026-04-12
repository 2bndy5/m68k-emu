/// Errors that can occur during M68k emulation.
#[derive(Debug, thiserror::Error, PartialEq, Eq, Clone)]
pub enum M68kError {
    /// An error propagated from the M68kBus implementation.
    #[error(transparent)]
    BusError(#[from] M68kBusError),

    /// An error indicating that the CPU is halted.
    #[error("CPU is halted")]
    CPUHalted,

    /// An error indicating that an unsupported opcode was encountered.
    ///
    /// Typically, this would be an opcode the begins with 0xF (aka "LineF opcodes"),
    /// which were reserved for interacting with external hardware peripherals ICs.
    #[error("Unsupported opcode: {0:#06X}")]
    UnsupportedOpCode(u16),

    /// An error indicating that an invalid address mode was given as part of an instruction.
    ///
    /// This is rare and is likely due to memory corruption or assembler error.
    #[error("Invalid addressing mode")]
    InvalidAddressMode,
}

/// Errors that can occur during M68kBus read/write operations.
#[derive(Debug, thiserror::Error, PartialEq, Eq, Clone)]
pub enum M68kBusError {
    /// An error indicating a failure to read from the given address.
    #[error("Bus read error at address {0:#010X}")]
    ReadError(u32),

    /// An error indicating a failure to write to the given address.
    #[error("Bus write error at address {0:#010X}")]
    WriteError(u32),

    /// An error indicating an attempt to write to a read-only memory region at the given address.
    #[error("mem region is read-only at address {0:#010x}")]
    ReadOnlyRegion(u32),

    /// An error indicating a specified address is out of bounds.
    #[error("mem address {0:#010x} is out of bounds")]
    AddressOutOfRange(u32),
}
