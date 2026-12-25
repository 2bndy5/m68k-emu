//! Runs every single-step fixture and compares everything it records.

mod common;

use common::{
    fixture::{Activity, Case, State, all_file_stems, load},
    machine::Machine,
};
use m68k_emu::{
    Registers, StatusRegister,
    cpu::{CpuState, M68k, RunState},
};

/// Cases that are allowed to differ, as (case name, reason).
const KNOWN_MISMATCHES: &[(&str, &str)] = &[];

macro_rules! fixture {
    ($($name:ident: $stem:literal;)*) => {
        const TESTED: &[&str] = &[$($stem),*];
        $(#[test] fn $name() { run_file($stem); })*
    };
}

fixture! {
    nop: "NOP";
    line_a: "ILLEGAL_LINEA";
    line_f: "ILLEGAL_LINEF";
    trap: "TRAP";
    move_b: "MOVE.b";
    move_w: "MOVE.w";
    move_l: "MOVE.l";
    move_q: "MOVE.q";
    movea_w: "MOVEA.w";
    movea_l: "MOVEA.l";
    lea: "LEA";
    pea: "PEA";
    movem_w: "MOVEM.w";
    movem_l: "MOVEM.l";
    movep_w: "MOVEP.w";
    movep_l: "MOVEP.l";
    exg: "EXG";
    swap: "SWAP";
    link: "LINK";
    unlink: "UNLINK";
    add_b: "ADD.b";
    add_w: "ADD.w";
    add_l: "ADD.l";
    adda_w: "ADDA.w";
    adda_l: "ADDA.l";
    addx_b: "ADDX.b";
    addx_w: "ADDX.w";
    addx_l: "ADDX.l";
    sub_b: "SUB.b";
    sub_w: "SUB.w";
    sub_l: "SUB.l";
    suba_w: "SUBA.w";
    suba_l: "SUBA.l";
    subx_b: "SUBX.b";
    subx_w: "SUBX.w";
    subx_l: "SUBX.l";
    cmp_b: "CMP.b";
    cmp_w: "CMP.w";
    cmp_l: "CMP.l";
    cmpa_w: "CMPA.w";
    cmpa_l: "CMPA.l";
    neg_b: "NEG.b";
    neg_w: "NEG.w";
    neg_l: "NEG.l";
    negx_b: "NEGX.b";
    negx_w: "NEGX.w";
    negx_l: "NEGX.l";
    clr_b: "CLR.b";
    clr_w: "CLR.w";
    clr_l: "CLR.l";
    tst_b: "TST.b";
    tst_w: "TST.w";
    tst_l: "TST.l";
    ext_w: "EXT.w";
    ext_l: "EXT.l";
    and_b: "AND.b";
    and_w: "AND.w";
    and_l: "AND.l";
    or_b: "OR.b";
    or_w: "OR.w";
    or_l: "OR.l";
    eor_b: "EOR.b";
    eor_w: "EOR.w";
    eor_l: "EOR.l";
    not_b: "NOT.b";
    not_w: "NOT.w";
    not_l: "NOT.l";
    abcd: "ABCD";
    sbcd: "SBCD";
    nbcd: "NBCD";
    scc: "Scc";
    tas: "TAS";
    asl_b: "ASL.b";
    asl_w: "ASL.w";
    asl_l: "ASL.l";
    asr_b: "ASR.b";
    asr_w: "ASR.w";
    asr_l: "ASR.l";
    lsl_b: "LSL.b";
    lsl_w: "LSL.w";
    lsl_l: "LSL.l";
    lsr_b: "LSR.b";
    lsr_w: "LSR.w";
    lsr_l: "LSR.l";
    rol_b: "ROL.b";
    rol_w: "ROL.w";
    rol_l: "ROL.l";
    ror_b: "ROR.b";
    ror_w: "ROR.w";
    ror_l: "ROR.l";
    roxl_b: "ROXL.b";
    roxl_w: "ROXL.w";
    roxl_l: "ROXL.l";
    roxr_b: "ROXR.b";
    roxr_w: "ROXR.w";
    roxr_l: "ROXR.l";
    btst: "BTST";
    bchg: "BCHG";
    bclr: "BCLR";
    bset: "BSET";
    mulu: "MULU";
    muls: "MULS";
    divu: "DIVU";
    divs: "DIVS";
    chk: "CHK";
    bcc: "Bcc";
    bsr: "BSR";
    dbcc: "DBcc";
    jmp: "JMP";
    jsr: "JSR";
    rts: "RTS";
    rtr: "RTR";
    rte: "RTE";
    trapv: "TRAPV";
    stop: "STOP";
    reset: "RESET";
    move_fromsr: "MOVEfromSR";
    move_tosr: "MOVEtoSR";
    move_toccr: "MOVEtoCCR";
    move_fromusp: "MOVEfromUSP";
    move_tousp: "MOVEtoUSP";
    andi_toccr: "ANDItoCCR";
    andi_tosr: "ANDItoSR";
    ori_toccr: "ORItoCCR";
    ori_tosr: "ORItoSR";
    eori_toccr: "EORItoCCR";
    eori_tosr: "EORItoSR";
}

#[test]
fn every_file_is_tested() {
    let mut tested = TESTED.to_vec();
    tested.sort();
    assert_eq!(tested, all_file_stems());
}

fn run_file(stem: &str) {
    let cases = load(stem);
    let mut failures = Vec::new();
    for case in &cases {
        let differences = run_case(case);
        let is_known = KNOWN_MISMATCHES.iter().any(|(name, _)| *name == case.name);
        if differences.is_empty() == is_known {
            let differences = if is_known {
                "listed in KNOWN_MISMATCHES, but it matches".to_owned()
            } else {
                differences.join("\n    ")
            };
            failures.push(format!("{}\n    {differences}", case.name));
        }
    }
    assert!(
        failures.is_empty(),
        "{stem}: {} of {} cases pass\n{}",
        cases.len() - failures.len(),
        cases.len(),
        failures[..failures.len().min(3)].join("\n")
    );
}

/// Runs one case and describes every difference from the recording.
fn run_case(case: &Case) -> Vec<String> {
    let mut machine = Machine::default();
    for (address, value) in &case.initial.ram {
        machine.set_word(*address, *value);
    }
    let mut cpu = M68k::new(machine);
    cpu.set_state(initial_state(&case.initial));
    let clocks = cpu.step();

    let state = cpu.state();
    let registers = state.registers;
    // A stopped CPU has not refilled its queue, so it is one instruction behind.
    let prefetch_address = match state.run_state {
        RunState::Stopped => registers.pc(),
        _ => registers.pc().wrapping_add(4),
    };
    let expected = &case.last;
    let mut differences = Vec::new();
    let mut compare = |what: String, got: u32, want: u32| {
        if got != want {
            differences.push(format!("{what}: got {got:08X}, expected {want:08X}"));
        }
    };
    for (index, want) in expected.data.iter().enumerate() {
        compare(format!("D{index}"), registers.data(index).unwrap(), *want);
    }
    for (index, want) in expected.addr.iter().enumerate() {
        compare(format!("A{index}"), registers.addr(index).unwrap(), *want);
    }
    compare("USP".into(), registers.usp(), expected.usp);
    compare("SSP".into(), registers.ssp(), expected.ssp);
    let sr = registers.status().into_bits();
    compare("SR".into(), sr.into(), expected.sr.into());
    compare(
        "prefetch address".into(),
        prefetch_address,
        expected.prefetch_address,
    );
    for index in 0..2 {
        compare(
            format!("prefetch {index}"),
            state.prefetch[index].into(),
            expected.prefetch[index].into(),
        );
    }
    for (address, value) in &expected.ram {
        let got = cpu.bus.word(*address);
        compare(format!("RAM {address:06X}"), got.into(), (*value).into());
    }
    compare("clocks".into(), clocks, case.clocks);
    compare("clock".into(), state.clock as u32, case.clocks);

    let got = normalize(&cpu.bus.log);
    let want = normalize(&case.activity);
    if got != want {
        differences.push(format!(
            "activity\n      got      {}\n      expected {}",
            describe(&got),
            describe(&want)
        ));
    }
    differences
}

fn initial_state(state: &State) -> CpuState {
    CpuState {
        registers: Registers::new(
            state.data,
            state.addr,
            state.usp,
            state.ssp,
            StatusRegister::from_bits(state.sr),
            state.prefetch_address.wrapping_sub(4),
        ),
        prefetch: state.prefetch,
        run_state: RunState::Running,
        trace_pending: false,
        interrupt_level: 0,
        clock: 0,
    }
}

/// Makes activity comparable: odd accesses never reach the bus, so they count
/// as idle time, and only the active byte lanes carry data.
fn normalize(activity: &[Activity]) -> Vec<Activity> {
    let mut result: Vec<Activity> = Vec::new();
    for item in activity {
        let mut item = item.clone();
        if let Activity::FaultedAccess { .. } = item {
            item = Activity::Idle(4);
        }
        if let Activity::Access {
            upper, lower, data, ..
        } = &mut item
        {
            *data &= if *upper { 0xFF00 } else { 0 } | if *lower { 0x00FF } else { 0 };
        }
        match (result.last_mut(), &item) {
            (Some(Activity::Idle(total)), Activity::Idle(clocks)) => *total += clocks,
            _ => result.push(item),
        }
    }
    result
}

fn describe(activity: &[Activity]) -> String {
    let items = activity.iter().map(|item| match item {
        Activity::Idle(clocks) => format!("n{clocks}"),
        Activity::Access {
            write,
            address,
            function_code,
            upper,
            lower,
            data,
        } => {
            let kind = if *write { 'w' } else { 'r' };
            let lanes = match (upper, lower) {
                (true, true) => "",
                (true, false) => "U",
                _ => "L",
            };
            format!("{kind}{lanes}{function_code}[{address:06X}]={data:04X}")
        }
        Activity::FaultedAccess { address, .. } => format!("fault[{address:06X}]"),
    });
    items.collect::<Vec<_>>().join(" ")
}
