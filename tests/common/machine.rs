//! A machine made of RAM that records everything the CPU does on the bus.

use std::collections::{HashMap, HashSet};

use m68k_emu::{
    Access, Acknowledge, BusFault, CpuState, Lanes, M68k, M68kBus, M68kDebugger, Registers, Reply,
    RunState, StatusRegister, TestAndSetFault, Wait,
};

use super::fixture::Activity;

#[derive(Default)]
pub struct Machine {
    ram: HashMap<u32, u16>,
    pub log: Vec<Activity>,
    /// The clock at which each access started.
    pub clocks: Vec<u64>,
    /// Wait states added to every access.
    pub wait: u32,
    /// Accesses to these even addresses fail.
    pub faults: HashSet<u32>,
    /// Writes to these even addresses fail.
    pub write_faults: HashSet<u32>,
    pub interrupt_level: u8,
    pub acknowledge: Option<Acknowledge>,
    pub acknowledged: Vec<u8>,
    /// Wait states of an interrupt acknowledge.
    pub acknowledge_wait: u32,
    /// Ignore the write of a `TAS`, as a Genesis does.
    pub drop_tas_write: bool,
    pub device_resets: usize,
}

impl Machine {
    pub fn word(&self, address: u32) -> u16 {
        self.ram.get(&(address & 0xFF_FFFE)).copied().unwrap_or(0)
    }

    pub fn long(&self, address: u32) -> u32 {
        (self.word(address) as u32) << 16 | self.word(address + 2) as u32
    }

    pub fn set_word(&mut self, address: u32, value: u16) {
        self.ram.insert(address & 0xFF_FFFE, value);
    }

    pub fn set_long(&mut self, address: u32, value: u32) {
        self.set_word(address, (value >> 16) as u16);
        self.set_word(address + 2, value as u16);
    }

    fn record(&mut self, access: Access, write: bool, data: u16) {
        let (upper, lower) = match access.lanes {
            Lanes::Word => (true, true),
            Lanes::Upper => (true, false),
            Lanes::Lower => (false, true),
        };
        assert_eq!(access.address & 0xFF00_0001, 0, "invalid bus address");
        self.clocks.push(access.clock);
        self.log.push(Activity::Access {
            write,
            address: access.address,
            function_code: access.function_code as u8,
            upper,
            lower,
            data,
        });
    }

    fn store(&mut self, access: Access, data: u16) {
        let mask = lane_mask(access.lanes);
        let old = self.word(access.address);
        self.set_word(access.address, old & !mask | data & mask);
    }
}

fn lane_mask(lanes: Lanes) -> u16 {
    match lanes {
        Lanes::Word => 0xFFFF,
        Lanes::Upper => 0xFF00,
        Lanes::Lower => 0x00FF,
    }
}

impl M68kBus for Machine {
    fn read(&mut self, access: Access) -> Result<Reply, BusFault> {
        let data = self.word(access.address);
        self.record(access, false, data);
        if self.faults.contains(&access.address) {
            return Err(BusFault);
        }
        Ok(Reply {
            data,
            wait: self.wait,
        })
    }

    fn write(&mut self, access: Access, data: u16) -> Result<Wait, BusFault> {
        self.record(access, true, data);
        if self.faults.contains(&access.address) || self.write_faults.contains(&access.address) {
            return Err(BusFault);
        }
        self.store(access, data);
        Ok(Wait(self.wait))
    }

    fn test_and_set(&mut self, access: Access) -> Result<Reply, TestAndSetFault> {
        let reply = self.read(access)?;
        self.log.push(Activity::Idle(2));
        let data = reply.data | 0x8080;
        self.record(access, true, data);
        if self.write_faults.contains(&access.address) {
            return Err(TestAndSetFault::Write { wait: reply.wait });
        }
        if !self.drop_tas_write {
            self.store(access, data);
        }
        Ok(reply)
    }

    fn idle(&mut self, _clock: u64, clocks: u32) {
        self.log.push(Activity::Idle(clocks));
    }

    fn interrupt_level(&mut self, _clock: u64) -> u8 {
        self.interrupt_level
    }

    fn acknowledge_interrupt(&mut self, level: u8, _clock: u64) -> (Acknowledge, Wait) {
        self.acknowledged.push(level);
        let answer = self.acknowledge.unwrap_or(Acknowledge::Autovector);
        (answer, Wait(self.acknowledge_wait))
    }

    fn reset_devices(&mut self, _clock: u64) {
        self.device_resets += 1;
    }
}

/// Where the handler of `vector` sits after [`install_handlers`].
pub fn handler(vector: u32) -> u32 {
    0x2000 + vector * 16
}

/// Points every vector at its own handler, which contains `RTE`.
pub fn install_handlers(machine: &mut Machine) {
    for vector in 0..256 {
        machine.set_long(vector * 4, handler(vector));
        machine.set_word(handler(vector), 0x4E73);
    }
}

/// A supervisor-mode CPU about to run `code` at `address`, with SSP = $8000
/// and all handlers installed.
pub fn running_at(address: u32, code: &[u16]) -> M68k<Machine> {
    let mut machine = Machine::default();
    install_handlers(&mut machine);
    for (address, word) in (address..).step_by(2).zip(code) {
        machine.set_word(address, *word);
    }
    let prefetch = [machine.word(address), machine.word(address + 2)];
    let mut cpu = M68k::new(machine);
    cpu.set_state(CpuState {
        registers: Registers::new(
            [0; 8],
            [0; 7],
            0x7000,
            0x8000,
            StatusRegister::from_bits(0x2700),
            address,
        ),
        prefetch,
        run_state: RunState::Running,
        trace_pending: false,
        interrupt_level: 0,
        clock: 0,
    });
    cpu
}

fn change_registers<D: M68kDebugger>(
    cpu: &mut M68k<Machine, D>,
    change: impl FnOnce(&mut [u32; 8], &mut [u32; 7], &mut u16),
) {
    let mut state = cpu.state();
    let old = state.registers;
    let mut data = std::array::from_fn(|index| old.data(index).unwrap());
    let mut addr = std::array::from_fn(|index| old.addr(index).unwrap());
    let mut sr = old.status().into_bits();
    change(&mut data, &mut addr, &mut sr);
    state.registers = Registers::new(
        data,
        addr,
        old.usp(),
        old.ssp(),
        StatusRegister::from_bits(sr),
        old.pc(),
    );
    cpu.set_state(state);
}

pub fn set_d(cpu: &mut M68k<Machine>, index: usize, value: u32) {
    change_registers(cpu, |data, _, _| data[index] = value);
}

pub fn set_a(cpu: &mut M68k<Machine>, index: usize, value: u32) {
    change_registers(cpu, |_, addr, _| addr[index] = value);
}

pub fn set_sr(cpu: &mut M68k<Machine>, value: u16) {
    change_registers(cpu, |_, _, sr| *sr = value);
}

pub fn d(cpu: &M68k<Machine>, index: usize) -> u32 {
    cpu.state().registers.data(index).unwrap()
}

pub fn a(cpu: &M68k<Machine>, index: usize) -> u32 {
    cpu.state().registers.addr(index).unwrap()
}

pub fn pc<D: M68kDebugger>(cpu: &M68k<Machine, D>) -> u32 {
    cpu.state().registers.pc()
}

pub fn sr(cpu: &M68k<Machine>) -> u16 {
    cpu.state().registers.status().into_bits()
}
