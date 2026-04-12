use crate::M68kBusError;

/// A trait to extend m68k memory access through a data bus.
///
/// This allows the application to adjust how much memory is allocated and
/// prevent any undesirable write operations.
///
/// Note, all models of the m68k family used big-endian byte ordering.
pub trait M68kBus {
    /// Read an 8 bit byte at the given `addr`.
    fn read_8(&self, addr: u32) -> Result<u8, M68kBusError>;
    /// Read a 16 bit (big-endian) word at the given `addr`.
    fn read_16(&self, addr: u32) -> Result<u16, M68kBusError>;
    /// Read a 32 bit (big-endian) long word at the given `addr`.
    fn read_32(&self, addr: u32) -> Result<u32, M68kBusError>;

    /// Write an 8 bit byte at the given `addr`.
    fn write_8(&mut self, addr: u32, value: u8) -> Result<(), M68kBusError>;
    /// Write a 16 bit (big-endian) word at the given `addr`.
    fn write_16(&mut self, addr: u32, value: u16) -> Result<(), M68kBusError>;
    /// Write a 32 bit (big-endian) long word at the given `addr`.
    fn write_32(&mut self, addr: u32, value: u32) -> Result<(), M68kBusError>;
}
