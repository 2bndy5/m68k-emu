//! The only code that uses the bus, the clock and the prefetch queue.

use super::{
    Access, Acknowledge, BusFault, Exec, Fault, FaultKind, FunctionCode, Lanes, M68k, M68kBus,
    Reply, TestAndSetFault, Wait,
    bus::{byte_from_lane, on_both_halves},
};
use crate::{M68kDebugger, instruction::Size};

const ADDRESS_MASK: u32 = 0x00FF_FFFF;
/// Clocks of an access without wait states.
const ACCESS_CLOCKS: u32 = 4;
/// Clocks of the read, pause and write of `TAS`.
const TEST_AND_SET_CLOCKS: u32 = 10;

/// Which half of a long is written first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LongOrder {
    HighFirst,
    LowFirst,
}

/// Whether an access reads instructions or data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Space {
    Data,
    Program,
}

impl<B: M68kBus, D: M68kDebugger> M68k<B, D> {
    fn advance(&mut self, clocks: u32) {
        self.clock = self.clock.wrapping_add(u64::from(clocks));
    }

    /// Lets time pass without using the bus.
    pub(super) fn idle(&mut self, clocks: u32) {
        if clocks != 0 {
            self.bus.idle(self.clock, clocks);
            self.advance(clocks);
        }
    }

    /// The interrupt level that devices request now, from 0 to 7.
    pub(super) fn sample_interrupt_level(&mut self) -> u8 {
        self.bus.interrupt_level(self.clock).min(7)
    }

    /// Tells the machine that an interrupt is accepted, and asks for its vector.
    pub(super) fn acknowledge(&mut self, level: u8) -> Acknowledge {
        let (answer, Wait(wait)) = self.bus.acknowledge_interrupt(level, self.clock);
        self.advance(ACCESS_CLOCKS);
        self.advance(wait);
        answer
    }

    /// Tells the machine to reset its devices.
    pub(super) fn assert_reset(&mut self) {
        self.bus.reset_devices(self.clock);
    }

    pub(super) fn function_code(&self, space: Space) -> FunctionCode {
        match (self.is_supervisor(), space) {
            (false, Space::Data) => FunctionCode::UserData,
            (false, Space::Program) => FunctionCode::UserProgram,
            (true, Space::Data) => FunctionCode::SupervisorData,
            (true, Space::Program) => FunctionCode::SupervisorProgram,
        }
    }

    pub(super) fn fault(&self, kind: FaultKind, address: u32, write: bool, space: Space) -> Fault {
        Fault {
            kind,
            address,
            write,
            function_code: self.function_code(space),
            not_instruction: self.in_exception,
            saved_pc: self.next_fetch.wrapping_sub(2),
        }
    }

    /// Fails for an odd address, after the time of the access that is not made.
    fn check_alignment(&mut self, address: u32, write: bool, space: Space) -> Exec<()> {
        if address & 1 == 0 {
            return Ok(());
        }
        self.idle(ACCESS_CLOCKS);
        Err(self.fault(FaultKind::Address, address, write, space))
    }

    fn access(&self, address: u32, lanes: Lanes, space: Space) -> Access {
        Access {
            address: address & ADDRESS_MASK & !1,
            lanes,
            function_code: self.function_code(space),
            clock: self.clock,
        }
    }

    /// Accounts for a completed access, or turns its failure into a [`Fault`].
    fn complete<T>(
        &mut self,
        result: Result<T, BusFault>,
        wait: impl Fn(&T) -> u32,
        fault: Fault,
    ) -> Exec<T> {
        self.advance(ACCESS_CLOCKS);
        let value = result.map_err(|BusFault| fault)?;
        self.advance(wait(&value));
        Ok(value)
    }

    fn read_lanes(&mut self, address: u32, lanes: Lanes, space: Space) -> Exec<u16> {
        let access = self.access(address, lanes, space);
        let fault = self.fault(FaultKind::Bus, address, false, space);
        let result = self.bus.read(access);
        self.complete(result, |reply| reply.wait, fault)
            .map(|reply| reply.data)
    }

    fn write_lanes(&mut self, address: u32, lanes: Lanes, data: u16) -> Exec<()> {
        let access = self.access(address, lanes, Space::Data);
        let fault = self.fault(FaultKind::Bus, address, true, Space::Data);
        let result = self.bus.write(access, data);
        self.complete(result, |wait| wait.0, fault).map(|_| ())
    }

    /// Reads a zero-extended value.
    pub(super) fn read(&mut self, address: u32, size: Size, space: Space) -> Exec<u32> {
        if size == Size::Byte {
            let lanes = byte_lane(address);
            let data = self.read_lanes(address, lanes, space)?;
            return Ok(u32::from(byte_from_lane(data, lanes)));
        }
        self.check_alignment(address, false, space)?;
        let high = u32::from(self.read_lanes(address, Lanes::Word, space)?);
        if size == Size::Word {
            return Ok(high);
        }
        let low = self.read_lanes(address.wrapping_add(2), Lanes::Word, space)?;
        Ok(high << 16 | u32::from(low))
    }

    pub(super) fn read_data(&mut self, address: u32, size: Size) -> Exec<u32> {
        self.read(address, size, Space::Data)
    }

    /// Writes the low bits of `value`.
    pub(super) fn write_data(
        &mut self,
        address: u32,
        value: u32,
        size: Size,
        order: LongOrder,
    ) -> Exec<()> {
        if size == Size::Byte {
            let lanes = byte_lane(address);
            return self.write_lanes(address, lanes, on_both_halves(value as u8));
        }
        // The fault reports the address of the word that comes first.
        let high = (address, (value >> 16) as u16);
        let low = (address.wrapping_add(2), value as u16);
        let (first, second) = match (size, order) {
            (Size::Long, LongOrder::HighFirst) => (high, Some(low)),
            (Size::Long, LongOrder::LowFirst) => (low, Some(high)),
            _ => ((address, value as u16), None),
        };
        self.check_alignment(first.0, true, Space::Data)?;
        self.write_lanes(first.0, Lanes::Word, first.1)?;
        if let Some((address, data)) = second {
            self.write_lanes(address, Lanes::Word, data)?;
        }
        Ok(())
    }

    /// Reads a byte and sets its bit 7 in one indivisible operation.
    pub(super) fn test_and_set(&mut self, address: u32) -> Exec<u8> {
        let lanes = byte_lane(address);
        let access = self.access(address, lanes, Space::Data);
        let (clocks, wait, result) = match self.bus.test_and_set(access) {
            Ok(Reply { data, wait }) => (TEST_AND_SET_CLOCKS, wait, Ok(data)),
            Err(TestAndSetFault::Read) => (ACCESS_CLOCKS, 0, Err(false)),
            Err(TestAndSetFault::Write { wait }) => (TEST_AND_SET_CLOCKS, wait, Err(true)),
        };
        self.advance(clocks);
        self.advance(wait);
        match result {
            Ok(data) => Ok(byte_from_lane(data, lanes)),
            Err(write) => Err(self.fault(FaultKind::Bus, address, write, Space::Data)),
        }
    }

    /// Fetches the word after the ones already in the queue.
    fn fetch(&mut self) -> Exec<u16> {
        self.check_alignment(self.next_fetch, false, Space::Program)?;
        let word = self.read_lanes(self.next_fetch, Lanes::Word, Space::Program)?;
        self.next_fetch = self.next_fetch.wrapping_add(2);
        Ok(word)
    }

    /// Takes an extension word from the queue and refills the queue.
    pub(super) fn next_word(&mut self) -> Exec<u16> {
        let word = self.queued;
        self.queued = self.fetch()?;
        Ok(word)
    }

    /// Moves the next instruction into place. This ends most instructions.
    pub(super) fn prefetch(&mut self) -> Exec<()> {
        self.instruction = self.queued;
        self.queued = self.fetch()?;
        Ok(())
    }

    /// Continues at `target`, but fetches only its first word.
    ///
    /// A [`prefetch`](Self::prefetch) has to follow.
    pub(super) fn start_jump(&mut self, target: u32) -> Exec<()> {
        self.check_alignment(target, false, Space::Program)?;
        self.next_fetch = target;
        self.queued = self.fetch()?;
        Ok(())
    }

    /// Continues at `target`.
    pub(super) fn jump(&mut self, target: u32) -> Exec<()> {
        self.start_jump(target)?;
        self.prefetch()
    }

    /// The address after the words taken from the queue so far.
    pub(super) fn following_address(&self) -> u32 {
        self.next_fetch.wrapping_sub(2)
    }
}

fn byte_lane(address: u32) -> Lanes {
    if address & 1 == 0 {
        Lanes::Upper
    } else {
        Lanes::Lower
    }
}
