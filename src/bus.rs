use crate::M68kBusError;

pub trait M68kBus {
    fn read_8(&self, addr: u32) -> Result<u8, M68kBusError>;
    fn read_16(&self, addr: u32) -> Result<u16, M68kBusError>;
    fn read_32(&self, addr: u32) -> Result<u32, M68kBusError>;

    fn write_8(&mut self, addr: u32, value: u8) -> Result<(), M68kBusError>;
    fn write_16(&mut self, addr: u32, value: u16) -> Result<(), M68kBusError>;
    fn write_32(&mut self, addr: u32, value: u32) -> Result<(), M68kBusError>;
}
