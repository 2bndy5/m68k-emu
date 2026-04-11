pub mod constants;
pub mod decode;
pub mod executor;

mod operands;
pub use operands::{BriefExtensionWord, FullExtensionWord, OuterDisplacementSize, ScaleFactor};

mod effective_address;
pub use effective_address::{AddressMode, EffectiveAddress};

mod opcode;
pub use opcode::*;

#[cfg(test)]
pub mod tests {
    extern crate std;
    use std::collections::HashMap;

    use crate::{M68kBus, M68kBusError};

    #[derive(Default)]
    pub struct TestBus {
        mem: HashMap<u32, u8>,
    }

    impl TestBus {
        pub fn write_u16_be(&mut self, addr: u32, value: u16) {
            let [b0, b1] = value.to_be_bytes();
            self.mem.insert(addr, b0);
            self.mem.insert(addr.wrapping_add(1), b1);
        }

        pub fn write_u32_be(&mut self, addr: u32, value: u32) {
            let [b0, b1, b2, b3] = value.to_be_bytes();
            self.mem.insert(addr, b0);
            self.mem.insert(addr.wrapping_add(1), b1);
            self.mem.insert(addr.wrapping_add(2), b2);
            self.mem.insert(addr.wrapping_add(3), b3);
        }

        pub fn read_u8(&self, addr: u32) -> u8 {
            self.mem.get(&addr).copied().unwrap_or(0)
        }
    }

    impl M68kBus for TestBus {
        fn read_8(&self, addr: u32) -> Result<u8, M68kBusError> {
            Ok(self.read_u8(addr))
        }

        fn read_16(&self, addr: u32) -> Result<u16, M68kBusError> {
            let hi = self.read_u8(addr) as u16;
            let lo = self.read_u8(addr.wrapping_add(1)) as u16;
            Ok((hi << 8) | lo)
        }

        fn read_32(&self, addr: u32) -> Result<u32, M68kBusError> {
            let b0 = self.read_u8(addr) as u32;
            let b1 = self.read_u8(addr.wrapping_add(1)) as u32;
            let b2 = self.read_u8(addr.wrapping_add(2)) as u32;
            let b3 = self.read_u8(addr.wrapping_add(3)) as u32;
            Ok((b0 << 24) | (b1 << 16) | (b2 << 8) | b3)
        }

        fn write_8(&mut self, addr: u32, value: u8) -> Result<(), M68kBusError> {
            self.mem.insert(addr, value);
            Ok(())
        }

        fn write_16(&mut self, addr: u32, value: u16) -> Result<(), M68kBusError> {
            self.write_u16_be(addr, value);
            Ok(())
        }

        fn write_32(&mut self, addr: u32, value: u32) -> Result<(), M68kBusError> {
            self.write_u32_be(addr, value);
            Ok(())
        }
    }
}
