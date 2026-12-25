/// The machine around the CPU: memory and devices.
///
/// The CPU reports everything it does on the bus, in order and with the clock
/// at which it starts. Before answering an access, a machine can run its other
/// devices up to that clock, and then delay the CPU with wait states.
///
/// All transfers are 8 or 16 bits wide, as on the real chip. A long is
/// transferred as two words.
pub trait M68kBus {
    /// Reads the lanes selected by `access`.
    fn read(&mut self, access: Access) -> Result<Reply, BusFault>;

    /// Writes the lanes selected by `access`. Lanes that are not selected are
    /// zero in `data`, and must stay unchanged in memory.
    fn write(&mut self, access: Access, data: u16) -> Result<Wait, BusFault>;

    /// Reads a byte and writes it back with bit 7 set, as one indivisible
    /// operation. Only `TAS` uses this.
    ///
    /// The read, a pause of 2 clocks and the write take 10 clocks, plus the
    /// wait states of the reply. A machine that does not support this cycle
    /// can override this method, for example to drop the write.
    fn test_and_set(&mut self, access: Access) -> Result<Reply, BusFault> {
        let reply = self.read(access)?;
        let data = match access.lanes {
            Lanes::Lower => (reply.data | 0x0080) & 0x00FF,
            _ => (reply.data | 0x8000) & 0xFF00,
        };
        let write = Access {
            clock: access.clock + 6 + u64::from(reply.wait),
            ..access
        };
        let Wait(wait) = self.write(write, data)?;
        Ok(Reply {
            data: reply.data,
            wait: reply.wait.saturating_add(wait),
        })
    }

    /// The CPU does not use the bus for a number of clocks.
    fn idle(&mut self, clock: u64, clocks: u32) {
        let _ = (clock, clocks);
    }

    /// The interrupt level requested by devices, from 0 (none) to 7.
    fn interrupt_level(&mut self, clock: u64) -> u8 {
        let _ = clock;
        0
    }

    /// The CPU accepts the interrupt of the given level.
    fn acknowledge_interrupt(&mut self, level: u8, clock: u64) -> Acknowledge {
        let _ = (level, clock);
        Acknowledge::Autovector
    }

    /// The `RESET` instruction resets all devices, but not the CPU.
    fn reset_devices(&mut self, clock: u64) {
        let _ = clock;
    }
}

/// One use of the bus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Access {
    /// The 24-bit address of the word. It is always even.
    pub address: u32,
    /// Which bytes of the word are transferred.
    pub lanes: Lanes,
    /// What the CPU uses the access for.
    pub function_code: FunctionCode,
    /// The clock at which the access starts.
    pub clock: u64,
}

/// The bytes of a word that take part in an access.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lanes {
    /// Both bytes.
    Word,
    /// The byte at the even address, in bits 8-15.
    Upper,
    /// The byte at the odd address, in bits 0-7.
    Lower,
}

/// The address space of an access.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FunctionCode {
    /// Data in user mode.
    UserData = 1,
    /// Instructions and PC-relative operands in user mode.
    UserProgram = 2,
    /// Data in supervisor mode.
    SupervisorData = 5,
    /// Instructions and PC-relative operands in supervisor mode.
    SupervisorProgram = 6,
}

/// The answer to a read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Reply {
    /// The word on the bus. Lanes that were not selected are ignored.
    pub data: u16,
    /// Clocks to add to the 4 clocks of an access.
    pub wait: u32,
}

/// The answer to a write: clocks to add to the 4 clocks of an access.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Wait(pub u32);

/// The machine asserts `BERR` instead of completing an access.
///
/// The CPU then raises a bus error exception.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BusFault;

/// How a machine answers an interrupt acknowledge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Acknowledge {
    /// Use the vector that belongs to the interrupt level.
    Autovector,
    /// Use the vector supplied by the device.
    Vector(u8),
    /// No device answers.
    Spurious,
}
