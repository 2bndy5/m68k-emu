//! Tests of CPU behaviour that the single-step fixtures do not cover.

mod common;

use common::{fixture::Activity, machine::*};
use m68k_emu::cpu::{
    Access, Acknowledge, BusFault, CpuState, FunctionCode, Lanes, M68k, M68kBus, Reply, RunState,
    Wait,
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
struct OneWord(u16, Vec<(bool, u64)>);

impl M68kBus for OneWord {
    fn read(&mut self, access: Access) -> Result<Reply, BusFault> {
        self.1.push((false, access.clock));
        Ok(Reply {
            data: self.0,
            wait: 1,
        })
    }

    fn write(&mut self, access: Access, data: u16) -> Result<Wait, BusFault> {
        self.1.push((true, access.clock));
        match access.lanes {
            Lanes::Lower => self.0 = self.0 & 0xFF00 | data,
            _ => self.0 = self.0 & 0x00FF | data,
        }
        Ok(Wait(2))
    }
}

#[test]
fn default_test_and_set_is_a_read_and_a_write() {
    for (lanes, expected) in [(Lanes::Upper, 0x9234), (Lanes::Lower, 0x12B4)] {
        let mut bus = OneWord(0x1234, Vec::new());
        let access = Access {
            address: 0,
            lanes,
            function_code: FunctionCode::UserData,
            clock: 100,
        };
        let reply = bus.test_and_set(access).unwrap();
        assert_eq!((reply.data, reply.wait), (0x1234, 3));
        assert_eq!(bus.0, expected);
        assert_eq!(bus.1, [(false, 100), (true, 107)]);
    }
}
