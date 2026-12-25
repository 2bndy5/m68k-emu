//! Whatever the guest does, the host must not panic.

use m68k_emu::{
    Access, Acknowledge, BusFault, CpuState, Lanes, M68k, M68kBus, Registers, Reply, RunState,
    StatusRegister, Wait,
};

const PROGRAMS: usize = 2_000;
const STEPS: usize = 500;
const RAM_WORDS: usize = 0x8000;

/// A small random number generator, so that failures can be repeated.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn long(&mut self) -> u32 {
        (self.next() >> 16) as u32
    }

    fn one_in(&mut self, count: u64) -> bool {
        self.next().is_multiple_of(count)
    }
}

/// 64 KiB of RAM, repeated over the whole address space.
struct Chaos {
    ram: Vec<u16>,
    random: Random,
}

impl Chaos {
    fn word(&mut self, access: Access) -> Result<&mut u16, BusFault> {
        assert_eq!(access.address & 0xFF00_0001, 0);
        if self.random.one_in(500) {
            return Err(BusFault);
        }
        Ok(&mut self.ram[access.address as usize / 2 % RAM_WORDS])
    }

    fn wait(&mut self) -> u32 {
        if self.random.one_in(8) { 3 } else { 0 }
    }
}

impl M68kBus for Chaos {
    fn read(&mut self, access: Access) -> Result<Reply, BusFault> {
        let data = *self.word(access)?;
        let wait = self.wait();
        Ok(Reply { data, wait })
    }

    fn write(&mut self, access: Access, data: u16) -> Result<Wait, BusFault> {
        let word = self.word(access)?;
        *word = match access.lanes {
            Lanes::Word => data,
            Lanes::Upper => *word & 0x00FF | data & 0xFF00,
            Lanes::Lower => *word & 0xFF00 | data & 0x00FF,
        };
        Ok(Wait(self.wait()))
    }

    fn interrupt_level(&mut self, _clock: u64) -> u8 {
        // Now and then a level that does not exist.
        if self.random.one_in(50) {
            self.random.next() as u8 % 10
        } else {
            0
        }
    }

    fn acknowledge_interrupt(&mut self, _level: u8, _clock: u64) -> (Acknowledge, Wait) {
        let answer = match self.random.next() % 3 {
            0 => Acknowledge::Autovector,
            1 => Acknowledge::Vector(self.random.next() as u8),
            _ => Acknowledge::Spurious,
        };
        (answer, Wait(self.wait()))
    }
}

#[test]
fn random_programs_never_panic() {
    let mut cpu = M68k::new(Chaos {
        ram: vec![0; RAM_WORDS],
        random: Random(0x6800_0680_0068_0000),
    });
    let mut halted = 0;
    for _ in 0..PROGRAMS {
        let random = &mut cpu.bus.random;
        for word in &mut cpu.bus.ram {
            *word = random.next() as u16;
        }
        // Even vectors and stacks, or most programs would halt at once.
        for word in cpu.bus.ram[..512].iter_mut() {
            *word &= !1;
        }
        let state = CpuState {
            registers: Registers::new(
                std::array::from_fn(|_| random.long()),
                std::array::from_fn(|_| random.long()),
                random.long() & !1,
                random.long() & !1,
                StatusRegister::from_bits(random.next() as u16),
                random.long() & !1,
            ),
            prefetch: [random.next() as u16, random.next() as u16],
            run_state: RunState::Running,
            trace_pending: random.one_in(2),
            interrupt_level: 0,
            clock: random.next() >> 1,
        };
        cpu.set_state(state);
        for _ in 0..STEPS {
            let before = cpu.state().clock;
            let clocks = cpu.step();
            assert!(clocks >= 1);
            assert_eq!(cpu.state().clock, before + u64::from(clocks));
            if cpu.state().run_state == RunState::Halted {
                halted += 1;
                break;
            }
        }
    }
    assert!(
        (1..PROGRAMS).contains(&halted),
        "{halted} programs halted, so the test covers too little"
    );
}
