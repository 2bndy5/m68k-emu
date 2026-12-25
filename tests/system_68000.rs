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
