#[derive(Debug, thiserror::Error, PartialEq, Eq, Clone)]
pub enum M68kError {
    #[error(transparent)]
    BusError(#[from] M68kBusError),

    #[error("CPU is halted")]
    CPUHalted,

    #[error("Unsupported opcode: {0:#06X}")]
    UnsupportedOpCode(u16),
}

#[derive(Debug, thiserror::Error, PartialEq, Eq, Clone)]
pub enum M68kBusError {
    #[error("Bus read error at address {0:#010X}")]
    ReadError(u32),

    #[error("Bus write error at address {0:#010X}")]
    WriteError(u32),

    #[error("mem region is read-only at address {0:#010x}")]
    ReadOnlyRegion(u32),

    #[error("mem address {0:#010x} is out of bounds")]
    AddressOutOfRange(u32),
}
