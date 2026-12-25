//! Tests of CPU behaviour that the single-step fixtures do not cover.

mod common;

use common::{fixture::Activity, machine::*};
use m68k_emu::{
    Access, Acknowledge, BusFault, CpuState, FunctionCode, Lanes, M68k, M68kBus, Registers, Reply,
    RunState, StatusRegister, TestAndSetFault, Wait,
};

const NOP: u16 = 0x4E71;
const STOP: u16 = 0x4E72;
const TRAP_0: u16 = 0x4E40;

fn addresses(cpu: &M68k<Machine>) -> Vec<u32> {
    let accesses = cpu.bus.log.iter().filter_map(|item| match item {
        Activity::Access { address, .. } => Some(*address),
        _ => None,
    });
    accesses.collect()
}

fn run_state(cpu: &M68k<Machine>) -> RunState {
    cpu.state().run_state
}

#[test]
fn wait_states_extend_an_access() {
    let mut cpu = running_at(0x1000, &[0x4E71, 0x4E71, 0x4E71]);
    cpu.bus.wait = 3;
    assert_eq!(cpu.step(), 7);
    cpu.step();
    assert_eq!(cpu.bus.clocks, [0, 7]);
}

#[test]
fn illegal_opcode_uses_vector_4() {
    let mut cpu = running_at(0x1000, &[0x4E7B, 0x0801]);
    assert_eq!(cpu.step(), 34);
    assert_eq!(pc(&cpu), handler(4));
    assert_eq!(cpu.bus.long(0x7FFC), 0x1000, "saved PC");
    assert_eq!(cpu.bus.word(0x7FFA), 0x2700, "saved SR");
}

#[test]
fn user_mode_uses_user_function_codes() {
    let mut cpu = running_at(0x1000, &[0x4E71, 0x4E71, 0x4E71]);
    set_sr(&mut cpu, 0);
    cpu.step();
    assert!(matches!(
        cpu.bus.log[..],
        [Activity::Access {
            function_code: 2,
            ..
        }]
    ));
}

#[test]
fn modified_next_instruction_runs_from_prefetch() {
    // $1000: MOVE.W D0,(A0)   A0 = $1002, D0 = $7201 (MOVEQ #1,D1)
    // $1002: MOVEQ #2,D1      overwritten in RAM after it was prefetched
    let mut cpu = running_at(0x1000, &[0x3080, 0x7202, 0x4E71]);
    set_d(&mut cpu, 0, 0x7201);
    set_a(&mut cpu, 0, 0x1002);
    cpu.step();
    cpu.step();
    assert_eq!(cpu.bus.word(0x1002), 0x7201);
    assert_eq!(d(&cpu, 1), 2);
}

#[test]
fn addq_to_a7_uses_the_active_stack() {
    let mut cpu = running_at(0x1000, &[0x508F, 0x508F]); // ADDQ.L #8,A7
    cpu.step();
    let registers = cpu.state().registers;
    assert_eq!((registers.usp(), registers.ssp()), (0x7000, 0x8008));

    set_sr(&mut cpu, 0);
    cpu.step();
    let registers = cpu.state().registers;
    assert_eq!((registers.usp(), registers.ssp()), (0x7008, 0x8008));
}

#[test]
fn tas_write_can_be_dropped() {
    let mut cpu = running_at(0x1000, &[0x4AD0, 0x4E71, 0x4E71]); // TAS (A0)
    set_a(&mut cpu, 0, 0x3000);
    set_sr(&mut cpu, 0x271F);
    cpu.bus.drop_tas_write = true;
    assert_eq!(cpu.step(), 14);
    assert_eq!(cpu.bus.word(0x3000), 0);
    assert_eq!(sr(&cpu) & 0x1F, 0b10100, "Z comes from the value read");

    let mut cpu = running_at(0x1000, &[0x4AD0, 0x4E71, 0x4E71]);
    set_a(&mut cpu, 0, 0x3001);
    assert_eq!(cpu.step(), 14);
    assert_eq!(cpu.bus.word(0x3000), 0x0080);
}

#[test]
fn divide_by_zero_uses_vector_5() {
    // DIVU D1,D0 and DIVS D1,D0
    for opcode in [0x80C1, 0x81C1] {
        let mut cpu = running_at(0x1000, &[opcode, 0x4E71, 0x4E71]);
        set_d(&mut cpu, 0, 0x1234_5678);
        assert_eq!(cpu.step(), 38);
        assert_eq!(pc(&cpu), handler(5));
        assert_eq!(d(&cpu, 0), 0x1234_5678);
        assert_eq!(cpu.bus.long(0x7FFC), 0x1002, "saved PC");
    }
}

#[test]
fn expired_dbcc_also_fetches_from_the_target() {
    // DBF D0,$0F00 with D0 = 0. No fixture covers this. The manual gives 14
    // clocks and 3 reads.
    let mut cpu = running_at(0x1000, &[0x51C8, 0xFEFE, 0x4E71, 0x4E71]);
    assert_eq!(cpu.step(), 14);
    assert_eq!(pc(&cpu), 0x1004);
    assert_eq!(d(&cpu, 0), 0xFFFF);
    assert_eq!(addresses(&cpu), [0x0F00, 0x1004, 0x1006]);
}

#[test]
fn reset_instruction_resets_devices() {
    let mut cpu = running_at(0x1000, &[0x4E70, 0x4E71, 0x4E71]);
    assert_eq!(cpu.step(), 132);
    assert_eq!(cpu.bus.device_resets, 1);

    set_sr(&mut cpu, 0);
    let mut cpu = running_at(0x1000, &[0x4E70, 0x4E71, 0x4E71]);
    set_sr(&mut cpu, 0);
    cpu.step();
    assert_eq!(cpu.bus.device_resets, 0, "privileged");
}

#[test]
fn reset_reads_vectors() {
    let mut machine = Machine::default();
    machine.set_long(0, 0x0012_3456);
    machine.set_long(4, 0x0000_1000);
    machine.set_word(0x1000, NOP);
    let mut cpu = M68k::new(machine);
    assert_eq!(cpu.step(), 40);
    assert_eq!(cpu.state().registers.ssp(), 0x0012_3456);
    assert_eq!(pc(&cpu), 0x1000);
    assert_eq!(sr(&cpu), 0x2700);
    assert_eq!(run_state(&cpu), RunState::Running);
    assert_eq!(addresses(&cpu), [0, 2, 4, 6, 0x1000, 0x1002]);
    let is_program = |item: &Activity| match item {
        Activity::Access { function_code, .. } => *function_code == 6,
        _ => true,
    };
    assert!(cpu.bus.log.iter().all(is_program));

    cpu.reset();
    assert_eq!(run_state(&cpu), RunState::Reset);
    assert_eq!(cpu.step(), 40);
    assert_eq!(cpu.state().clock, 80);
}

#[test]
fn interrupt_autovector() {
    let mut cpu = running_at(0x1000, &[NOP; 3]);
    set_sr(&mut cpu, 0x8315); // T set, S clear, mask 3
    cpu.bus.interrupt_level = 4;
    assert_eq!(cpu.step(), 44);
    assert_eq!(pc(&cpu), handler(28));
    assert_eq!(sr(&cpu), 0x2415);
    assert_eq!(cpu.bus.acknowledged, [4]);
    assert_eq!(cpu.bus.word(0x7FFA), 0x8315, "saved SR");
    assert_eq!(cpu.bus.long(0x7FFC), 0x1000, "saved PC");
    let target = handler(28);
    assert_eq!(
        addresses(&cpu),
        [0x7FFE, 0x7FFA, 0x7FFC, 0x70, 0x72, target, target + 2]
    );
    // The acknowledge cycle and 4 idle clocks follow the first write.
    assert_eq!(cpu.bus.clocks, [6, 18, 22, 26, 30, 34, 40]);
}

#[test]
fn interrupt_vector_and_spurious() {
    for (acknowledge, vector) in [(Acknowledge::Vector(0x40), 64), (Acknowledge::Spurious, 24)] {
        let mut cpu = running_at(0x1000, &[NOP; 3]);
        set_sr(&mut cpu, 0x2000);
        cpu.bus.interrupt_level = 1;
        cpu.bus.acknowledge = Some(acknowledge);
        cpu.step();
        assert_eq!(pc(&cpu), handler(vector));
        assert_eq!(sr(&cpu), 0x2100);
    }
}

#[test]
fn interrupt_at_or_below_mask_waits() {
    let mut cpu = running_at(0x1000, &[NOP; 3]);
    set_sr(&mut cpu, 0x2300);
    cpu.bus.interrupt_level = 3;
    assert_eq!(cpu.step(), 4);
    assert_eq!(pc(&cpu), 0x1002);
    assert!(cpu.bus.acknowledged.is_empty());
}

#[test]
fn level_7_is_edge_triggered() {
    let mut cpu = running_at(0x1000, &[NOP; 3]);
    cpu.bus.interrupt_level = 7;
    cpu.step();
    assert_eq!(pc(&cpu), handler(31));
    cpu.step();
    assert_eq!(pc(&cpu), 0x1000, "the held level is not taken again");
    cpu.bus.interrupt_level = 0;
    cpu.step();
    cpu.bus.interrupt_level = 7;
    cpu.step();
    assert_eq!(cpu.bus.acknowledged, [7, 7]);
}

#[test]
fn stop_wakes_on_interrupt() {
    let mut cpu = running_at(0x1000, &[STOP, 0x2300, NOP]);
    assert_eq!(cpu.step(), 4);
    assert_eq!(run_state(&cpu), RunState::Stopped);
    assert_eq!(pc(&cpu), 0x1004);
    cpu.bus.interrupt_level = 3;
    assert_eq!(cpu.step(), 4);
    assert_eq!(run_state(&cpu), RunState::Stopped);
    cpu.bus.interrupt_level = 4;
    assert_eq!(cpu.step(), 44);
    assert_eq!(run_state(&cpu), RunState::Running);
    assert_eq!(pc(&cpu), handler(28));
    assert_eq!(cpu.bus.long(0x7FFC), 0x1004, "saved PC");
}

#[test]
fn stop_into_user_mode_is_a_privilege_violation() {
    let mut cpu = running_at(0x1000, &[STOP, 0x0000, NOP]);
    cpu.step();
    cpu.step();
    assert_eq!(pc(&cpu), handler(8));
    assert_eq!(cpu.bus.word(0x7FFA), 0x0000, "saved SR");
    assert_eq!(cpu.bus.long(0x7FFC), 0x1004, "saved PC");
}

#[test]
fn trace_after_each_instruction() {
    let mut cpu = running_at(0x1000, &[NOP; 3]);
    set_sr(&mut cpu, 0xA700);
    assert_eq!(cpu.step(), 4);
    assert!(cpu.state().trace_pending);
    assert_eq!(cpu.step(), 34);
    assert!(!cpu.state().trace_pending);
    assert_eq!(pc(&cpu), handler(9));
    assert_eq!(sr(&cpu), 0x2700);
    assert_eq!(cpu.bus.long(0x7FFC), 0x1002, "saved PC");
    assert_eq!(cpu.bus.word(0x7FFA), 0xA700, "saved SR");
}

#[test]
fn trace_ends_stop() {
    let mut cpu = running_at(0x1000, &[STOP, 0x2700, NOP]);
    set_sr(&mut cpu, 0xA700);
    cpu.step();
    cpu.step();
    assert_eq!(pc(&cpu), handler(9));
    assert_eq!(run_state(&cpu), RunState::Running);
    assert_eq!(cpu.bus.long(0x7FFC), 0x1004, "saved PC");
}

#[test]
fn rejected_and_faulted_instructions_are_not_traced() {
    // ILLEGAL, line A, line F, RESET in user mode, and MOVE.W (A0),D0 with an
    // odd address
    for (code, status) in [
        (0x4AFC, 0xA700),
        (0xA000, 0xA700),
        (0xF000, 0xA700),
        (0x4E70, 0x8700),
        (0x3010, 0xA700),
    ] {
        let mut cpu = running_at(0x1000, &[code, NOP, NOP]);
        set_a(&mut cpu, 0, 0x3001);
        set_sr(&mut cpu, status);
        cpu.step();
        assert!(!cpu.state().trace_pending, "{code:04X}");
    }
}

#[test]
fn trap_trace_interrupt_nest() {
    let mut cpu = running_at(0x1000, &[TRAP_0, NOP, NOP]);
    set_sr(&mut cpu, 0xA300);
    cpu.step();
    assert_eq!(pc(&cpu), handler(32));
    cpu.bus.interrupt_level = 4;
    cpu.step();
    assert_eq!(pc(&cpu), handler(9));
    cpu.step();
    assert_eq!(pc(&cpu), handler(28));
    cpu.bus.interrupt_level = 0;
    // Each handler is an RTE.
    cpu.step();
    assert_eq!(pc(&cpu), handler(9));
    cpu.step();
    assert_eq!(pc(&cpu), handler(32));
    cpu.step();
    assert_eq!(pc(&cpu), 0x1002);
}

#[test]
fn bus_error_frame() {
    let mut cpu = running_at(0x1000, &[0x3010, NOP, NOP]); // MOVE.W (A0),D0
    set_a(&mut cpu, 0, 0x0012_3456);
    cpu.bus.faults.insert(0x12_3456);
    assert_eq!(cpu.step(), 4 + 12 + 28 + 8 + 10);
    assert_eq!(pc(&cpu), handler(2));
    let frame = cpu.state().registers.ssp();
    assert_eq!(frame, 0x7FF2);
    assert_eq!(
        cpu.bus.word(frame),
        0x3015,
        "status: read, data, instruction"
    );
    assert_eq!(cpu.bus.long(frame + 2), 0x0012_3456, "fault address");
    assert_eq!(cpu.bus.word(frame + 6), 0x3010, "instruction");
    assert_eq!(cpu.bus.word(frame + 8), 0x2700, "SR");
    assert_eq!(cpu.bus.long(frame + 10), 0x1002, "PC");
}

#[test]
fn bus_error_on_write_clears_the_read_bit() {
    let mut cpu = running_at(0x1000, &[0x3080, NOP, NOP]); // MOVE.W D0,(A0)
    set_a(&mut cpu, 0, 0x3000);
    cpu.bus.faults.insert(0x3000);
    cpu.step();
    assert_eq!(pc(&cpu), handler(2));
    assert_eq!(cpu.bus.word(0x7FF2) & 0x1F, 0b00101);
}

#[test]
fn bus_fault_on_prefetch() {
    let mut cpu = running_at(0x1000, &[NOP, NOP]);
    cpu.bus.faults.insert(0x1004);
    cpu.step();
    assert_eq!(pc(&cpu), handler(2));
    assert_eq!(cpu.bus.word(0x7FF2) & 0x1F, 0b10110);
    assert_eq!(cpu.bus.long(0x7FF4), 0x1004, "fault address");
}

#[test]
fn fault_during_vector_fetch_halts() {
    let mut cpu = running_at(0x1000, &[NOP, NOP]);
    cpu.bus.faults.extend([0x1004, 0x0008]);
    cpu.step();
    assert_eq!(run_state(&cpu), RunState::Halted);
    let clock = cpu.state().clock;
    assert_eq!(cpu.step(), 4);
    assert_eq!(cpu.state().clock, clock + 4);
}

#[test]
fn fault_during_reset_halts() {
    let mut machine = Machine::default();
    machine.set_long(4, 0x1001);
    let mut cpu = M68k::new(machine);
    cpu.step();
    assert_eq!(run_state(&cpu), RunState::Halted);
}

#[test]
fn odd_stack_during_address_error_halts() {
    let mut cpu = running_at(0x1000, &[0x3010, NOP, NOP]); // MOVE.W (A0),D0
    set_a(&mut cpu, 0, 0x3001);
    let mut state: CpuState = cpu.state();
    state.registers = m68k_emu::Registers::new(
        [0; 8],
        [0x3001; 7],
        0,
        0x8001,
        state.registers.status(),
        0x1000,
    );
    cpu.set_state(state);
    cpu.step();
    assert_eq!(run_state(&cpu), RunState::Halted);
}

#[test]
fn odd_vector_raises_address_error() {
    let mut cpu = running_at(0x1000, &[TRAP_0, NOP, NOP]);
    cpu.bus.set_long(32 * 4, 0x5001);
    cpu.step();
    assert_eq!(pc(&cpu), handler(3));
    let frame = cpu.state().registers.ssp();
    assert_eq!(cpu.bus.long(frame + 2), 0x5001, "fault address");
    assert_eq!(cpu.bus.word(frame) & 0x1F, 0b11110, "not an instruction");
    assert_eq!(
        cpu.bus.long(frame + 10),
        32 * 4,
        "PC is the vector's address"
    );
}

#[test]
fn run_until_returns_when_halted_or_stopped() {
    let mut cpu = running_at(0x1000, &[STOP, 0x2700, NOP]);
    cpu.run_until(1_001);
    assert_eq!(run_state(&cpu), RunState::Stopped);
    assert!((1_001..1_005).contains(&cpu.state().clock));

    let mut cpu = running_at(0x1000, &[NOP, NOP]);
    cpu.bus.faults.extend([0x1004, 0x0008]);
    cpu.run_until(1_001);
    assert_eq!(run_state(&cpu), RunState::Halted);
    assert!((1_001..1_005).contains(&cpu.state().clock));
}

/// A bus with one word that relies on the default `test_and_set`.
struct OneWord {
    word: u16,
    log: Vec<(bool, u64)>,
    read_only: bool,
}

impl M68kBus for OneWord {
    fn read(&mut self, access: Access) -> Result<Reply, BusFault> {
        self.log.push((false, access.clock));
        Ok(Reply {
            data: self.word,
            wait: 1,
        })
    }

    fn write(&mut self, access: Access, data: u16) -> Result<Wait, BusFault> {
        self.log.push((true, access.clock));
        if self.read_only {
            return Err(BusFault);
        }
        match access.lanes {
            Lanes::Lower => self.word = self.word & 0xFF00 | data & 0x00FF,
            _ => self.word = self.word & 0x00FF | data & 0xFF00,
        }
        Ok(Wait(2))
    }
}

#[test]
fn default_test_and_set_is_a_read_and_a_write() {
    for (lanes, expected) in [(Lanes::Upper, 0x9234), (Lanes::Lower, 0x12B4)] {
        let mut bus = OneWord {
            word: 0x1234,
            log: Vec::new(),
            read_only: false,
        };
        let access = Access {
            address: 0,
            lanes,
            function_code: FunctionCode::UserData,
            clock: 100,
        };
        let reply = bus.test_and_set(access).unwrap();
        assert_eq!((reply.data, reply.wait), (0x1234, 3));
        assert_eq!(bus.word, expected);
        assert_eq!(bus.log, [(false, 100), (true, 107)]);

        bus.read_only = true;
        assert_eq!(
            bus.test_and_set(access),
            Err(TestAndSetFault::Write { wait: 1 })
        );
    }
}

#[test]
fn tas_bus_error_tells_which_half_failed() {
    // Start of TAS, exception, and the clocks before the fault.
    const ENTRY: u32 = 12 + 28 + 8 + 10;
    let failing = |write: bool| {
        let mut cpu = running_at(0x1000, &[0x4AD0, NOP, NOP]); // TAS (A0)
        set_a(&mut cpu, 0, 0x3000);
        let faults = if write {
            &mut cpu.bus.write_faults
        } else {
            &mut cpu.bus.faults
        };
        faults.insert(0x3000);
        cpu
    };

    let mut cpu = failing(false);
    assert_eq!(cpu.step(), 4 + ENTRY);
    assert_eq!(pc(&cpu), handler(2));
    assert_eq!(cpu.bus.word(0x7FF2) & 0x1F, 0b10101, "a read");

    let mut cpu = failing(true);
    assert_eq!(cpu.step(), 10 + ENTRY);
    assert_eq!(pc(&cpu), handler(2));
    assert_eq!(cpu.bus.word(0x7FF2) & 0x1F, 0b00101, "a write");

    // The wait states of the read count too, and those of the 11 accesses of
    // the exception that follows.
    let mut cpu = failing(true);
    cpu.bus.wait = 3;
    assert_eq!(cpu.step(), 10 + 3 + ENTRY + 11 * 3);
}

#[test]
fn machine_can_delay_the_interrupt_acknowledge() {
    let mut cpu = running_at(0x1000, &[NOP; 3]);
    set_sr(&mut cpu, 0x2000);
    cpu.bus.interrupt_level = 4;
    cpu.bus.acknowledge_wait = 5;
    assert_eq!(cpu.step(), 44 + 5);
    assert_eq!(cpu.bus.clocks, [6, 23, 27, 31, 35, 39, 45]);
}

#[test]
fn byte_writes_drive_both_halves_of_the_bus() {
    for address in [0x3000, 0x3001] {
        let mut cpu = running_at(0x1000, &[0x1080, NOP, NOP]); // MOVE.B D0,(A0)
        set_d(&mut cpu, 0, 0xFFFF_FF5A);
        set_a(&mut cpu, 0, address);
        cpu.step();
        let written = cpu.bus.log.iter().find_map(|activity| match activity {
            Activity::Access {
                write: true, data, ..
            } => Some(*data),
            _ => None,
        });
        assert_eq!(written, Some(0x5A5A));
        let stored = if address & 1 == 0 { 0x5A00 } else { 0x005A };
        assert_eq!(cpu.bus.word(0x3000), stored);
    }
}

#[test]
fn bus_fault_on_vector_fetch() {
    // TRAP #0 and an interrupt of level 4
    for (level, vector) in [(0, 32), (4, 28)] {
        let mut cpu = running_at(0x1000, &[0x4E40, NOP, NOP]);
        set_sr(&mut cpu, 0x2000);
        cpu.bus.interrupt_level = level;
        cpu.bus.faults.insert(vector * 4);
        cpu.step();
        assert_eq!(pc(&cpu), handler(2));
        let frame = cpu.state().registers.ssp();
        assert_eq!(frame, 0x8000 - 6 - 14);
        assert_eq!(cpu.bus.word(frame) & 0x1F, 0b11101);
        assert_eq!(cpu.bus.long(frame + 2), vector * 4);
    }
}

#[test]
fn rte_fault_on_the_return_address_has_popped_the_frame() {
    for fault in [0x7F02, 0x7F04] {
        let mut cpu = running_at(0x1000, &[0x4E73, NOP, NOP]);
        let mut state = cpu.state();
        state.registers.set_ssp(0x7F00);
        cpu.set_state(state);
        cpu.bus.set_word(0x7F00, 0x2700);
        // The new frame is written over the same words.
        cpu.bus.read_faults.insert(fault);
        cpu.step();
        assert_eq!(pc(&cpu), handler(2));
        assert_eq!(cpu.state().registers.ssp(), 0x7F06 - 14);
        assert_eq!(cpu.bus.long(0x7F06 - 14 + 2), fault, "fault address");
    }
}

#[test]
fn new_cpu_has_the_default_state() {
    assert_eq!(M68k::new(Machine::default()).state(), CpuState::default());
}

#[test]
fn registers_can_be_changed_one_by_one() {
    let mut registers = Registers::default();
    *registers.data_mut(3).unwrap() = 0x33;
    *registers.addr_mut(6).unwrap() = 0x66;
    registers.set_usp(0x100);
    registers.set_ssp(0x200);
    registers.set_status(StatusRegister::from_bits(0x2704));
    registers.set_pc(0x300);
    let mut data = [0; 8];
    let mut addr = [0; 7];
    data[3] = 0x33;
    addr[6] = 0x66;
    let status = StatusRegister::from_bits(0x2704);
    let expected = Registers::new(data, addr, 0x100, 0x200, status, 0x300);
    assert_eq!(registers, expected);
    assert!(registers.data_mut(8).is_none());
    assert!(registers.addr_mut(7).is_none(), "A7 is the USP or the SSP");
}

#[test]
fn jump_to_starts_a_program() {
    let mut machine = Machine::default();
    machine.set_word(0x1000, 0x702A); // MOVEQ #42,D0
    machine.set_word(0x1002, NOP);
    let mut cpu = M68k::new(machine);
    let mut state = cpu.state();
    state
        .registers
        .set_status(StatusRegister::from_bits(0x2700));
    state.registers.set_ssp(0x8000);
    cpu.set_state(state);
    assert_eq!(cpu.jump_to(0x1000), 8);
    assert_eq!(cpu.state().prefetch, [0x702A, NOP]);
    assert_eq!((pc(&cpu), run_state(&cpu)), (0x1000, RunState::Running));
    cpu.step();
    assert_eq!(d(&cpu, 0), 42);
}

#[test]
fn jump_to_a_bad_address_is_a_guest_exception() {
    let mut cpu = running_at(0x1000, &[STOP, 0x2700, NOP]);
    cpu.step();
    cpu.jump_to(0x3001);
    assert_eq!((pc(&cpu), run_state(&cpu)), (handler(3), RunState::Running));

    let mut cpu = running_at(0x1000, &[NOP; 3]);
    cpu.bus.faults.insert(0x3000);
    cpu.jump_to(0x3000);
    assert_eq!(pc(&cpu), handler(2));
}
