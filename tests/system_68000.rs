//! Tests of CPU behaviour that the single-step fixtures do not cover.

mod common;

use common::{fixture::Activity, machine::*};

/// Where the handler of `vector` sits in tests that need one.
fn handler(vector: u32) -> u32 {
    0x2000 + vector * 16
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
    cpu.bus.set_long(4 * 4, handler(4));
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
        cpu.bus.set_long(5 * 4, handler(5));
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
    let addresses: Vec<u32> = cpu
        .bus
        .log
        .iter()
        .filter_map(|item| match item {
            Activity::Access { address, .. } => Some(*address),
            _ => None,
        })
        .collect();
    assert_eq!(addresses, [0x0F00, 0x1004, 0x1006]);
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
