//! Saving the CPU and restoring it.

mod common;

use common::machine::*;
use m68k_emu::{
    M68kDebugger, Registers, StatusRegister,
    cpu::{CpuState, M68k, RunState, SNAPSHOT_LENGTH, SnapshotError},
};

const NOP: u16 = 0x4E71;

fn distinct_state() -> CpuState {
    CpuState {
        registers: Registers::new(
            std::array::from_fn(|index| 0xD000_0001 + index as u32),
            std::array::from_fn(|index| 0xA000_0001 + index as u32),
            0x0BAD_0002,
            0x0BAD_0003,
            StatusRegister::from_bits(0xA51F),
            0x0BAD_0004,
        )
        .with_vector_base(0x0BAD_0005),
        prefetch: [0x1234, 0x5678],
        run_state: RunState::Stopped,
        trace_pending: true,
        interrupt_level: 6,
        clock: 0x0102_0304_0506_0708,
    }
}

#[test]
fn snapshot_round_trips() {
    let state = distinct_state();
    let bytes = state.to_bytes();
    assert_eq!(bytes[0], 1, "version");
    assert_eq!(CpuState::from_bytes(&bytes), Ok(state));

    for run_state in [
        RunState::Reset,
        RunState::Running,
        RunState::Stopped,
        RunState::Halted,
    ] {
        let state = CpuState {
            run_state,
            ..distinct_state()
        };
        assert_eq!(CpuState::from_bytes(&state.to_bytes()), Ok(state));
    }
}

#[test]
fn snapshot_layout_is_stable() {
    let bytes = distinct_state().to_bytes();
    assert_eq!(bytes.len(), 94);
    assert_eq!(bytes[..8], [1, 2, 1, 6, 0xD0, 0, 0, 1]);
    assert_eq!(bytes[36..40], [0xA0, 0, 0, 1], "A0");
    assert_eq!(bytes[64..68], [0x0B, 0xAD, 0, 2], "USP");
    assert_eq!(bytes[80..86], [0xA5, 0x1F, 0x12, 0x34, 0x56, 0x78]);
    assert_eq!(bytes[86..], [1, 2, 3, 4, 5, 6, 7, 8]);
}

#[test]
fn snapshot_rejects_bad_input() {
    let good = distinct_state().to_bytes();
    let mut bytes = good;
    bytes[0] = 2;
    assert_eq!(
        CpuState::from_bytes(&bytes),
        Err(SnapshotError::UnsupportedVersion(2))
    );
    let mut bytes = good;
    bytes[1] = 9;
    assert_eq!(
        CpuState::from_bytes(&bytes),
        Err(SnapshotError::InvalidRunState(9))
    );
}

#[test]
fn snapshot_clears_bits_that_do_not_exist() {
    let mut bytes = [0xFF; SNAPSHOT_LENGTH];
    (bytes[0], bytes[1]) = (1, 1);
    let state = CpuState::from_bytes(&bytes).unwrap();
    assert_eq!(state.registers.status().into_bits(), 0xA71F);
    assert_eq!(state.interrupt_level, 7);
}

#[test]
fn restored_run_is_identical() {
    // ADDQ.L #1,D0 / MOVE.L D0,-(A7) / ADD.L (A7)+,D1 / LSL.L #1,D1 / BRA
    let code = [0x5280, 0x2F00, 0xD29F, 0xE389, 0x60F6, NOP];
    let mut original = running_at(0x1000, &code);
    let mut restored = running_at(0x1000, &code);
    for _ in 0..20 {
        original.step();
        restored.step();
        let bytes = restored.state().to_bytes();
        let mut fresh = running_at(0x1000, &code);
        for address in (0x7F00..0x8000).step_by(2) {
            fresh.bus.set_word(address, restored.bus.word(address));
        }
        fresh.set_state(CpuState::from_bytes(&bytes).unwrap());
        restored = fresh;
        assert_eq!(restored.state(), original.state());
    }
    assert_eq!(d(&original, 0), 4);
}

struct SilentDebugger;

impl M68kDebugger for SilentDebugger {}

#[test]
fn stopped_snapshot_wakes_after_restore() {
    let code = [0x4E72, 0x2300, NOP, NOP]; // STOP #$2300
    let mut cpu = running_at(0x1000, &code);
    cpu.step();
    let bytes = cpu.state().to_bytes();

    let bus = running_at(0x1000, &code).bus;
    let mut cpu = M68k::with_debugger(bus, SilentDebugger);
    cpu.set_state(CpuState::from_bytes(&bytes).unwrap());
    cpu.bus.interrupt_level = 4;
    cpu.step();
    assert_eq!(pc(&cpu), handler(28));
    assert_eq!(cpu.bus.long(0x7FFC), 0x1004, "saved PC");
}
