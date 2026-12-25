use std::{
    cell::RefCell,
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
    rc::Rc,
};

use m68k_emu::{
    M68k, M68kBus, M68kBusError, M68kSnapshot, Model, Registers, StatusRegister,
    instruction::{OpCode, decode::decode_instruction},
    state::SNAPSHOT_LENGTH,
};

const MAGIC_FILE_HEADER: u32 = 0x1A3F5D71;
const MAGIC_TEST: u32 = 0xABC1_2367;
const MAGIC_NAME: u32 = 0x89AB_CDEF;
const MAGIC_STATE: u32 = 0x0123_4567;
const MAGIC_TRANSACTIONS: u32 = 0x4567_89AB;

#[derive(Clone, Debug)]
struct FixtureState {
    registers: Registers,
    ram: Vec<(u32, u8)>,
}

#[derive(Clone, Debug)]
struct FixtureCase {
    name: String,
    initial: FixtureState,
    final_state: FixtureState,
    _length: u8,
}

#[derive(Clone, Default)]
struct SharedBus {
    memory: Rc<RefCell<HashMap<u32, u8>>>,
}

impl SharedBus {
    fn with_memory(memory: Rc<RefCell<HashMap<u32, u8>>>) -> Self {
        Self { memory }
    }

    fn read_8_internal(&self, addr: u32) -> u8 {
        self.memory.borrow().get(&addr).copied().unwrap_or(0)
    }

    fn write_8_internal(&mut self, addr: u32, value: u8) {
        self.memory.borrow_mut().insert(addr, value);
    }
}

impl M68kBus for SharedBus {
    fn read_8(&self, addr: u32) -> Result<u8, M68kBusError> {
        Ok(self.read_8_internal(addr))
    }

    fn read_16(&self, addr: u32) -> Result<u16, M68kBusError> {
        let hi = self.read_8_internal(addr) as u16;
        let lo = self.read_8_internal(addr.wrapping_add(1)) as u16;
        Ok((hi << 8) | lo)
    }

    fn read_32(&self, addr: u32) -> Result<u32, M68kBusError> {
        let b0 = self.read_8_internal(addr) as u32;
        let b1 = self.read_8_internal(addr.wrapping_add(1)) as u32;
        let b2 = self.read_8_internal(addr.wrapping_add(2)) as u32;
        let b3 = self.read_8_internal(addr.wrapping_add(3)) as u32;
        Ok((b0 << 24) | (b1 << 16) | (b2 << 8) | b3)
    }

    fn write_8(&mut self, addr: u32, value: u8) -> Result<(), M68kBusError> {
        self.write_8_internal(addr, value);
        Ok(())
    }

    fn write_16(&mut self, addr: u32, value: u16) -> Result<(), M68kBusError> {
        self.write_8_internal(addr, (value >> 8) as u8);
        self.write_8_internal(addr.wrapping_add(1), value as u8);
        Ok(())
    }

    fn write_32(&mut self, addr: u32, value: u32) -> Result<(), M68kBusError> {
        self.write_8_internal(addr, (value >> 24) as u8);
        self.write_8_internal(addr.wrapping_add(1), (value >> 16) as u8);
        self.write_8_internal(addr.wrapping_add(2), (value >> 8) as u8);
        self.write_8_internal(addr.wrapping_add(3), value as u8);
        Ok(())
    }
}

fn fixture_path(file_name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("single-step-assets")
        .join("v1")
        .join(file_name)
}

fn read_u8(bytes: &[u8], ptr: &mut usize) -> u8 {
    let value = bytes[*ptr];
    *ptr += 1;
    value
}

fn read_u16_le(bytes: &[u8], ptr: &mut usize) -> u16 {
    let start = *ptr;
    let end = start + 2;
    let mut raw = [0u8; 2];
    raw.copy_from_slice(&bytes[start..end]);
    *ptr = end;
    u16::from_le_bytes(raw)
}

fn read_u32_le(bytes: &[u8], ptr: &mut usize) -> u32 {
    let start = *ptr;
    let end = start + 4;
    let mut raw = [0u8; 4];
    raw.copy_from_slice(&bytes[start..end]);
    *ptr = end;
    u32::from_le_bytes(raw)
}

fn read_string(bytes: &[u8], ptr: &mut usize) -> String {
    let _num_bytes = read_u32_le(bytes, ptr);
    let magic = read_u32_le(bytes, ptr);
    assert_eq!(magic, MAGIC_NAME, "invalid name block magic");

    let str_len = read_u32_le(bytes, ptr) as usize;
    let start = *ptr;
    let end = start + str_len;
    let value = std::str::from_utf8(&bytes[start..end])
        .expect("fixture name should be valid UTF-8")
        .to_owned();
    *ptr = end;
    value
}

fn read_state(bytes: &[u8], ptr: &mut usize) -> FixtureState {
    let _num_bytes = read_u32_le(bytes, ptr);
    let magic = read_u32_le(bytes, ptr);
    assert_eq!(magic, MAGIC_STATE, "invalid state block magic");
    let mut data = [0u32; 8];
    for reg in &mut data {
        *reg = read_u32_le(bytes, ptr);
    }
    let mut addr = [0u32; 7];
    for reg in &mut addr {
        *reg = read_u32_le(bytes, ptr);
    }

    let usp = read_u32_le(bytes, ptr);
    let ssp = read_u32_le(bytes, ptr);
    let status = StatusRegister::from_bits(read_u32_le(bytes, ptr) as u16);
    let pc = read_u32_le(bytes, ptr);

    let registers = Registers::new(data, addr, usp, ssp, status, pc);

    // Prefetch words are present in fixtures, but not currently asserted by this harness.
    let _prefetch0 = read_u32_le(bytes, ptr);
    let _prefetch1 = read_u32_le(bytes, ptr);

    let num_rams = read_u32_le(bytes, ptr) as usize;
    let mut ram = Vec::with_capacity(num_rams * 2);
    for _ in 0..num_rams {
        let addr_base = read_u32_le(bytes, ptr);
        let data_word = read_u16_le(bytes, ptr);
        assert!(
            addr_base < 0x01_00_00_00,
            "fixture RAM address out of range"
        );

        ram.push((addr_base, (data_word >> 8) as u8));
        ram.push((addr_base | 1, data_word as u8));
    }

    FixtureState { registers, ram }
}

fn skip_transactions_and_get_length(bytes: &[u8], ptr: &mut usize) -> u8 {
    let _num_bytes = read_u32_le(bytes, ptr);
    let magic = read_u32_le(bytes, ptr);
    assert_eq!(magic, MAGIC_TRANSACTIONS, "invalid transaction block magic");

    let num_cycles = read_u32_le(bytes, ptr);
    let num_transactions = read_u32_le(bytes, ptr);
    for _ in 0..num_transactions {
        let cycle_kind = read_u8(bytes, ptr);
        let _cycles = read_u32_le(bytes, ptr);

        if cycle_kind == 0 {
            continue;
        }

        // fc, addr_bus, data_bus, UDS, LDS
        *ptr += 20;
    }

    u8::try_from(num_cycles).expect("cycle count should fit into u8")
}

fn read_case(bytes: &[u8], ptr: &mut usize) -> FixtureCase {
    let _num_bytes = read_u32_le(bytes, ptr);
    let magic = read_u32_le(bytes, ptr);
    assert_eq!(magic, MAGIC_TEST, "invalid test block magic");

    let name = read_string(bytes, ptr);
    let initial = read_state(bytes, ptr);
    let final_state = read_state(bytes, ptr);
    let length = skip_transactions_and_get_length(bytes, ptr);

    FixtureCase {
        name,
        initial,
        final_state,
        _length: length,
    }
}

fn load_fixture_cases(file_name: &str) -> Vec<FixtureCase> {
    let path = fixture_path(file_name);
    let bytes = fs::read(&path).unwrap_or_else(|err| {
        panic!("failed to read fixture file {}: {err}", path.display());
    });

    let mut ptr = 0usize;
    let magic = read_u32_le(&bytes, &mut ptr);
    assert_eq!(magic, MAGIC_FILE_HEADER, "invalid fixture file magic");

    let num_cases = read_u32_le(&bytes, &mut ptr) as usize;
    let mut cases = Vec::with_capacity(num_cases);
    for _ in 0..num_cases {
        cases.push(read_case(&bytes, &mut ptr));
    }

    cases
}

fn make_snapshot(state: &mut FixtureState) -> [u8; SNAPSHOT_LENGTH] {
    // Fixture PC uses m_au (next prefetch address), which is +4 from opcode fetch.
    let registers = state.registers;
    let pc = registers.pc().wrapping_sub(4);
    let result = registers.save();
    let mut data = [0; 8];
    for (r, d) in data.iter_mut().enumerate() {
        *d = registers.data(r).unwrap();
    }
    let mut addr = [0; 7];
    for (r, a) in addr.iter_mut().enumerate() {
        *a = registers.addr(r).unwrap();
    }
    let new_reg = Registers::new(
        data,
        addr,
        registers.usp(),
        registers.ssp(),
        registers.status(),
        pc,
    )
    .with_vector_base(registers.vector_base());
    state.registers = new_reg;
    result
}

fn load_memory(state: &FixtureState) -> Rc<RefCell<HashMap<u32, u8>>> {
    let mut memory = HashMap::<u32, u8>::with_capacity(state.ram.len());
    for (addr, value) in &state.ram {
        memory.insert(*addr, *value);
    }
    Rc::new(RefCell::new(memory))
}

fn write_u32_be_mem(memory: &mut HashMap<u32, u8>, addr: u32, value: u32) {
    let bytes = value.to_be_bytes();
    memory.insert(addr, bytes[0]);
    memory.insert(addr.wrapping_add(1), bytes[1]);
    memory.insert(addr.wrapping_add(2), bytes[2]);
    memory.insert(addr.wrapping_add(3), bytes[3]);
}

fn seed_reset_vectors(memory: &Rc<RefCell<HashMap<u32, u8>>>, ssp: u32, pc: u32) {
    let mut mem = memory.borrow_mut();
    write_u32_be_mem(&mut mem, 0, ssp);
    write_u32_be_mem(&mut mem, 4, pc);
}

fn run_fixture_file_filtered(file_name: &str, predicate: fn(&OpCode) -> bool) {
    let mut cases = load_fixture_cases(file_name);
    for case in &mut cases {
        let instruction = match decode_fixture_instruction(case) {
            InstructionResult::Supported(opcode) => opcode,
            InstructionResult::Unsupported(instruction) => {
                eprintln!(
                    "decoded instruction 0x{instruction:016b} is not valid for case '{}', skipping",
                    case.name
                );
                continue;
            }
            InstructionResult::InsufficientMemory => {
                eprintln!(
                    "{}: insufficient memory in fixture to decode instruction",
                    case.name
                );
                continue;
            }
        };

        if predicate(&instruction) {
            run_fixture_case(case);
        }
    }
}

enum InstructionResult {
    Supported(OpCode),
    Unsupported(u16),
    InsufficientMemory,
}

fn decode_fixture_instruction(case: &FixtureCase) -> InstructionResult {
    let pc = case.initial.registers.pc().wrapping_sub(4);
    let mut memory = HashMap::<u32, u8>::with_capacity(case.initial.ram.len());
    for (addr, value) in &case.initial.ram {
        memory.insert(*addr, *value);
    }
    if let Some(hi) = memory.get(&pc)
        && let Some(lo) = memory.get(&pc.wrapping_add(1))
    {
        let instruction = ((*hi as u16) << 8) | (*lo as u16);
        match decode_instruction(instruction, Model::M68000) {
            Some(opcode) => InstructionResult::Supported(opcode),
            None => InstructionResult::Unsupported(instruction),
        }
    } else {
        InstructionResult::InsufficientMemory
    }
}

fn is_add(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Add(_))
}

fn is_sub(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Sub(_))
}

fn is_and(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::And(_))
}

fn is_or(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Or(_))
}

fn is_eor(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Eor(_))
}

fn is_cmp(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Cmp(_))
}

fn is_cmp_m(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::CmpM(_))
}

fn is_adda(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Adda(_))
}

fn is_suba(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Suba(_))
}

fn is_cmpa(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Cmpa(_))
}

fn is_addx(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Addx(_))
}

fn is_subx(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Subx(_))
}

fn is_abcd(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Abcd(_))
}

fn is_sbcd(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Sbcd(_))
}

fn is_btst(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::BtstStatic(_) | OpCode::BtstDynamic(_))
}

fn is_bchg(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::BchgStatic(_) | OpCode::BchgDynamic(_))
}

fn is_bclr(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::BclrStatic(_) | OpCode::BclrDynamic(_))
}

fn is_bset(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::BsetStatic(_) | OpCode::BsetDynamic(_))
}

fn is_negx(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Negx(_))
}

fn is_clr(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Clr(_))
}

fn is_neg(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Neg(_))
}

fn is_not(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Not(_))
}

fn is_ext(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Ext(_))
}

fn is_tst(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Tst(_))
}

fn is_move(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Move(_))
}

fn is_move_a(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::MoveA(_))
}

fn is_move_q(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::MoveQ(_))
}

fn is_move_m(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::MoveM(_))
}

fn is_move_p(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::MoveP(_))
}

fn is_move_to_ccr(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::MoveToCcr(_))
}

fn is_move_from_sr(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::MoveFromSr(_))
}

fn is_move_to_sr(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::MoveToSr(_))
}

fn is_move_usp(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::MoveUsp(_))
}

fn is_lea(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Lea(_))
}

fn is_exg(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Exg(_))
}

fn is_chk(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Chk(_))
}

fn is_swap(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Swap(_))
}

fn is_link(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Link(_))
}

fn is_unlink(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Unlink(_))
}

fn is_ori_to_ccr(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::OriToCcr)
}

fn is_ori_to_sr(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::OriToSr)
}

fn is_andi_to_ccr(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::AndiToCcr)
}

fn is_andi_to_sr(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::AndiToSr)
}

fn is_eori_to_ccr(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::EoriToCcr)
}

fn is_eori_to_sr(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::EoriToSr)
}

fn is_nbcd(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Nbcd(_))
}

fn is_pea(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Pea(_))
}

fn is_tas(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Tas(_))
}

fn is_jsr(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Jsr(_))
}

fn is_jmp(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Jmp(_))
}

fn is_bra(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Bra(_))
}

fn is_bsr(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Bsr(_))
}

fn is_bcc(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Bcc(_))
}

fn is_scc(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Scc(_))
}

fn is_dbcc(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Dbcc(_))
}

fn is_nop(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Nop)
}

fn is_reset(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Reset)
}

fn is_stop(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Stop)
}

fn is_rte(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Rte)
}

fn is_rts(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Rts)
}

fn is_rtr(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Rtr)
}

fn is_divu(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Divu(_))
}

fn is_divs(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Divs(_))
}

fn is_mulu(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Mulu(_))
}

fn is_muls(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Muls(_))
}

fn is_line_a(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::LineA)
}

fn is_trap(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Trap(_))
}

fn is_trapv(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::Trapv)
}

fn is_as(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::AsReg(_) | OpCode::AsMem(_))
}

fn is_ls(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::LsReg(_) | OpCode::LsMem(_))
}

fn is_rox(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::RoxReg(_) | OpCode::RoxMem(_))
}

fn is_ro(opcode: &OpCode) -> bool {
    matches!(opcode, OpCode::RoReg(_) | OpCode::RoMem(_))
}

fn run_fixture_case(case: &mut FixtureCase) {
    let memory = load_memory(&case.initial);
    seed_reset_vectors(
        &memory,
        case.initial.registers.ssp(),
        case.initial.registers.pc().wrapping_sub(4),
    );

    let bus = SharedBus::with_memory(memory.clone());
    let mut cpu = M68k::new(bus);

    let initial_snapshot = make_snapshot(&mut case.initial);
    cpu.load(&initial_snapshot);

    let init_cycles = cpu
        .step()
        .unwrap_or_else(|err| panic!("{}: init step failed: {err}", case.name));
    assert_eq!(
        init_cycles, 0,
        "{}: init step should be zero cycles",
        case.name
    );

    let cycles = cpu
        .step()
        .unwrap_or_else(|err| panic!("{}: step failed: {err}", case.name));

    assert!(
        cycles > 0,
        "{}: expected non-zero execution cycles",
        case.name
    );

    let final_snapshot = cpu.save();
    let _expected_snapshot = make_snapshot(&mut case.final_state);
    let mut final_registers = Registers::default();
    final_registers.load(final_snapshot);
    let expected_registers = case.final_state.registers;
    for i in 0..8 {
        let actual = final_registers.data(i).unwrap();
        let expected = expected_registers.data(i).unwrap();
        assert_eq!(
            actual, expected,
            "{}: register D{i} mismatch; got 0x{actual:08X}, expected 0x{expected:08X}",
            case.name
        );
    }
    for i in 0..7 {
        let actual = final_registers.addr(i).unwrap();
        let expected = expected_registers.addr(i).unwrap();
        assert_eq!(
            actual, expected,
            "{}: register A{i} mismatch; got 0x{actual:08X}, expected 0x{expected:08X}",
            case.name
        );
    }
    assert_eq!(
        final_registers.usp(),
        expected_registers.usp(),
        "{}: register USP mismatch; got 0x{actual:08X}, expected 0x{expected:08X}",
        case.name,
        actual = final_registers.usp(),
        expected = expected_registers.usp()
    );
    assert_eq!(
        final_registers.ssp(),
        expected_registers.ssp(),
        "{}: register SSP mismatch; got 0x{actual:08X}, expected 0x{expected:08X}",
        case.name,
        actual = final_registers.ssp(),
        expected = expected_registers.ssp()
    );
    assert_eq!(
        final_registers.pc(),
        expected_registers.pc(),
        "{}: register PC mismatch; got 0x{actual:08X}, expected 0x{expected:08X}",
        case.name,
        actual = final_registers.pc(),
        expected = expected_registers.pc()
    );
    assert_eq!(
        final_registers.status().into_bits(),
        expected_registers.status().into_bits(),
        "{}: register SR mismatch; got {actual:0>8b}, expected {expected:0>8b}",
        case.name,
        actual = final_registers.status().into_bits(),
        expected = expected_registers.status().into_bits(),
    );

    let mem = memory.borrow();
    for (addr, expected) in &case.final_state.ram {
        let actual = mem.get(addr).copied().unwrap_or(0);
        assert_eq!(
            actual, *expected,
            "{}: memory mismatch at address 0x{addr:06X}",
            case.name
        );
    }
}

#[test]
fn test_addx_b() {
    run_fixture_file_filtered("ADDX.b.json.bin", is_addx);
}

#[test]
fn test_addx_w() {
    run_fixture_file_filtered("ADDX.w.json.bin", is_addx);
}

#[test]
fn test_addx_l() {
    run_fixture_file_filtered("ADDX.l.json.bin", is_addx);
}

#[test]
fn test_subx_b() {
    run_fixture_file_filtered("SUBX.b.json.bin", is_subx);
}

#[test]
fn test_subx_w() {
    run_fixture_file_filtered("SUBX.w.json.bin", is_subx);
}

#[test]
fn test_subx_l() {
    run_fixture_file_filtered("SUBX.l.json.bin", is_subx);
}

#[test]
fn test_add_b() {
    run_fixture_file_filtered("ADD.b.json.bin", is_add);
}

#[test]
fn test_add_w() {
    run_fixture_file_filtered("ADD.w.json.bin", is_add);
}

#[test]
fn test_add_l() {
    run_fixture_file_filtered("ADD.l.json.bin", is_add);
}

#[test]
fn test_sub_b() {
    run_fixture_file_filtered("SUB.b.json.bin", is_sub);
}

#[test]
fn test_sub_w() {
    run_fixture_file_filtered("SUB.w.json.bin", is_sub);
}

#[test]
fn test_sub_l() {
    run_fixture_file_filtered("SUB.l.json.bin", is_sub);
}

#[test]
fn test_and_b() {
    run_fixture_file_filtered("AND.b.json.bin", is_and);
}

#[test]
fn test_and_w() {
    run_fixture_file_filtered("AND.w.json.bin", is_and);
}

#[test]
fn test_and_l() {
    run_fixture_file_filtered("AND.l.json.bin", is_and);
}

#[test]
fn test_or_b() {
    run_fixture_file_filtered("OR.b.json.bin", is_or);
}

#[test]
fn test_or_w() {
    run_fixture_file_filtered("OR.w.json.bin", is_or);
}

#[test]
fn test_or_l() {
    run_fixture_file_filtered("OR.l.json.bin", is_or);
}

#[test]
fn test_eor_b() {
    run_fixture_file_filtered("EOR.b.json.bin", is_eor);
}

#[test]
fn test_eor_w() {
    run_fixture_file_filtered("EOR.w.json.bin", is_eor);
}

#[test]
fn test_eor_l() {
    run_fixture_file_filtered("EOR.l.json.bin", is_eor);
}

#[test]
fn test_cmp_b() {
    run_fixture_file_filtered("CMP.b.json.bin", is_cmp);
}

#[test]
fn test_cmp_w() {
    run_fixture_file_filtered("CMP.w.json.bin", is_cmp);
}

#[test]
fn test_cmp_l() {
    run_fixture_file_filtered("CMP.l.json.bin", is_cmp);
}

#[test]
fn test_cmpm_b() {
    run_fixture_file_filtered("CMP.b.json.bin", is_cmp_m);
}

#[test]
fn test_cmpm_w() {
    run_fixture_file_filtered("CMP.w.json.bin", is_cmp_m);
}

#[test]
fn test_cmpm_l() {
    run_fixture_file_filtered("CMP.l.json.bin", is_cmp_m);
}

#[test]
fn test_adda_w() {
    run_fixture_file_filtered("ADDA.w.json.bin", is_adda);
}

#[test]
fn test_adda_l() {
    run_fixture_file_filtered("ADDA.l.json.bin", is_adda);
}

#[test]
fn test_suba_w() {
    run_fixture_file_filtered("SUBA.w.json.bin", is_suba);
}

#[test]
fn test_suba_l() {
    run_fixture_file_filtered("SUBA.l.json.bin", is_suba);
}

#[test]
fn test_cmpa_w() {
    run_fixture_file_filtered("CMPA.w.json.bin", is_cmpa);
}

#[test]
fn test_cmpa_l() {
    run_fixture_file_filtered("CMPA.l.json.bin", is_cmpa);
}

#[test]
fn test_btst() {
    run_fixture_file_filtered("BTST.json.bin", is_btst);
}

#[test]
fn test_bchg() {
    run_fixture_file_filtered("BCHG.json.bin", is_bchg);
}

#[test]
fn test_bclr() {
    run_fixture_file_filtered("BCLR.json.bin", is_bclr);
}

#[test]
fn test_bset() {
    run_fixture_file_filtered("BSET.json.bin", is_bset);
}

#[test]
fn test_negx_b() {
    run_fixture_file_filtered("NEGX.b.json.bin", is_negx);
}

#[test]
fn test_negx_w() {
    run_fixture_file_filtered("NEGX.w.json.bin", is_negx);
}

#[test]
fn test_negx_l() {
    run_fixture_file_filtered("NEGX.l.json.bin", is_negx);
}

#[test]
fn test_clr_b() {
    run_fixture_file_filtered("CLR.b.json.bin", is_clr);
}

#[test]
fn test_clr_w() {
    run_fixture_file_filtered("CLR.w.json.bin", is_clr);
}

#[test]
fn test_clr_l() {
    run_fixture_file_filtered("CLR.l.json.bin", is_clr);
}

#[test]
fn test_neg_b() {
    run_fixture_file_filtered("NEG.b.json.bin", is_neg);
}

#[test]
fn test_neg_w() {
    run_fixture_file_filtered("NEG.w.json.bin", is_neg);
}

#[test]
fn test_neg_l() {
    run_fixture_file_filtered("NEG.l.json.bin", is_neg);
}

#[test]
fn test_not_b() {
    run_fixture_file_filtered("NOT.b.json.bin", is_not);
}

#[test]
fn test_not_w() {
    run_fixture_file_filtered("NOT.w.json.bin", is_not);
}

#[test]
fn test_not_l() {
    run_fixture_file_filtered("NOT.l.json.bin", is_not);
}

#[test]
fn test_ext_w() {
    run_fixture_file_filtered("EXT.w.json.bin", is_ext);
}

#[test]
fn test_ext_l() {
    run_fixture_file_filtered("EXT.l.json.bin", is_ext);
}

#[test]
fn test_tst_b() {
    run_fixture_file_filtered("TST.b.json.bin", is_tst);
}

#[test]
fn test_tst_w() {
    run_fixture_file_filtered("TST.w.json.bin", is_tst);
}

#[test]
fn test_tst_l() {
    run_fixture_file_filtered("TST.l.json.bin", is_tst);
}

#[test]
fn test_move_b() {
    run_fixture_file_filtered("MOVE.b.json.bin", is_move);
}

#[test]
fn test_move_w() {
    run_fixture_file_filtered("MOVE.w.json.bin", is_move);
}

#[test]
fn test_move_l() {
    run_fixture_file_filtered("MOVE.l.json.bin", is_move);
}

#[test]
fn test_move_q() {
    run_fixture_file_filtered("MOVE.q.json.bin", is_move_q);
}

#[test]
fn test_movea_w() {
    run_fixture_file_filtered("MOVEA.w.json.bin", is_move_a);
}

#[test]
fn test_movea_l() {
    run_fixture_file_filtered("MOVEA.l.json.bin", is_move_a);
}

#[test]
fn test_lea() {
    run_fixture_file_filtered("LEA.json.bin", is_lea);
}

#[test]
fn test_movem_w() {
    run_fixture_file_filtered("MOVEM.w.json.bin", is_move_m);
}

#[test]
fn test_movem_l() {
    run_fixture_file_filtered("MOVEM.l.json.bin", is_move_m);
}

#[test]
fn test_movep_w() {
    run_fixture_file_filtered("MOVEP.w.json.bin", is_move_p);
}

#[test]
fn test_movep_l() {
    run_fixture_file_filtered("MOVEP.l.json.bin", is_move_p);
}

#[test]
fn test_move_to_ccr() {
    run_fixture_file_filtered("MOVEtoCCR.json.bin", is_move_to_ccr);
}

#[test]
fn test_move_from_sr() {
    run_fixture_file_filtered("MOVEfromSR.json.bin", is_move_from_sr);
}

#[test]
fn test_move_to_sr() {
    run_fixture_file_filtered("MOVEtoSR.json.bin", is_move_to_sr);
}

#[test]
fn test_move_to_usp() {
    run_fixture_file_filtered("MOVEtoUSP.json.bin", is_move_usp);
}

#[test]
fn test_move_from_usp() {
    run_fixture_file_filtered("MOVEfromUSP.json.bin", is_move_usp);
}

#[test]
fn test_swap() {
    run_fixture_file_filtered("SWAP.json.bin", is_swap);
}

#[test]
fn test_link() {
    run_fixture_file_filtered("LINK.json.bin", is_link);
}

#[test]
fn test_unlink() {
    run_fixture_file_filtered("UNLINK.json.bin", is_unlink);
}

#[test]
fn test_ori_to_ccr() {
    run_fixture_file_filtered("ORItoCCR.json.bin", is_ori_to_ccr);
}

#[test]
fn test_ori_to_sr() {
    run_fixture_file_filtered("ORItoSR.json.bin", is_ori_to_sr);
}

#[test]
fn test_andi_to_ccr() {
    run_fixture_file_filtered("ANDItoCCR.json.bin", is_andi_to_ccr);
}

#[test]
fn test_andi_to_sr() {
    run_fixture_file_filtered("ANDItoSR.json.bin", is_andi_to_sr);
}

#[test]
fn test_eori_to_ccr() {
    run_fixture_file_filtered("EORItoCCR.json.bin", is_eori_to_ccr);
}

#[test]
fn test_eori_to_sr() {
    run_fixture_file_filtered("EORItoSR.json.bin", is_eori_to_sr);
}

#[test]
fn test_nbcd() {
    run_fixture_file_filtered("NBCD.json.bin", is_nbcd);
}

#[test]
fn test_abcd() {
    run_fixture_file_filtered("ABCD.json.bin", is_abcd);
}

#[test]
fn test_sbcd() {
    run_fixture_file_filtered("SBCD.json.bin", is_sbcd);
}

#[test]
fn test_exg() {
    run_fixture_file_filtered("EXG.json.bin", is_exg);
}

#[test]
fn test_chk() {
    run_fixture_file_filtered("CHK.json.bin", is_chk);
}

#[test]
fn test_pea() {
    run_fixture_file_filtered("PEA.json.bin", is_pea);
}

#[test]
fn test_tas() {
    run_fixture_file_filtered("TAS.json.bin", is_tas);
}

#[test]
fn test_jsr() {
    run_fixture_file_filtered("JSR.json.bin", is_jsr);
}

#[test]
fn test_jmp() {
    run_fixture_file_filtered("JMP.json.bin", is_jmp);
}

#[test]
fn test_bra() {
    run_fixture_file_filtered("Bcc.json.bin", is_bra);
}

#[test]
fn test_bsr() {
    run_fixture_file_filtered("BSR.json.bin", is_bsr);
}

#[test]
fn test_bcc() {
    run_fixture_file_filtered("Bcc.json.bin", is_bcc);
}

#[test]
fn test_scc() {
    run_fixture_file_filtered("Scc.json.bin", is_scc);
}

#[test]
fn test_dbcc() {
    run_fixture_file_filtered("DBcc.json.bin", is_dbcc);
}

#[test]
fn test_nop() {
    run_fixture_file_filtered("NOP.json.bin", is_nop);
}

#[test]
fn test_reset() {
    run_fixture_file_filtered("RESET.json.bin", is_reset);
}

#[test]
fn test_stop() {
    run_fixture_file_filtered("STOP.json.bin", is_stop);
}

#[test]
fn test_rte() {
    run_fixture_file_filtered("RTE.json.bin", is_rte);
}

#[test]
fn test_rts() {
    run_fixture_file_filtered("RTS.json.bin", is_rts);
}

#[test]
fn test_rtr() {
    run_fixture_file_filtered("RTR.json.bin", is_rtr);
}

#[test]
fn test_divu() {
    run_fixture_file_filtered("DIVU.json.bin", is_divu);
}

#[test]
fn test_divs() {
    run_fixture_file_filtered("DIVS.json.bin", is_divs);
}

#[test]
fn test_mulu() {
    run_fixture_file_filtered("MULU.json.bin", is_mulu);
}

#[test]
fn test_muls() {
    run_fixture_file_filtered("MULS.json.bin", is_muls);
}

#[test]
fn test_line_a() {
    run_fixture_file_filtered("ILLEGAL_LINEA.json.bin", is_line_a);
}

#[test]
fn test_trap() {
    run_fixture_file_filtered("TRAP.json.bin", is_trap);
}

#[test]
fn test_trapv() {
    run_fixture_file_filtered("TRAPV.json.bin", is_trapv);
}

#[test]
fn test_asr_b() {
    run_fixture_file_filtered("ASR.b.json.bin", is_as);
}

#[test]
fn test_asr_w() {
    run_fixture_file_filtered("ASR.w.json.bin", is_as);
}

#[test]
fn test_asr_l() {
    run_fixture_file_filtered("ASR.l.json.bin", is_as);
}

#[test]
fn test_asl_b() {
    run_fixture_file_filtered("ASL.b.json.bin", is_as);
}

#[test]
fn test_asl_w() {
    run_fixture_file_filtered("ASL.w.json.bin", is_as);
}

#[test]
fn test_asl_l() {
    run_fixture_file_filtered("ASL.l.json.bin", is_as);
}

#[test]
fn test_lsr_b() {
    run_fixture_file_filtered("LSR.b.json.bin", is_ls);
}

#[test]
fn test_lsr_w() {
    run_fixture_file_filtered("LSR.w.json.bin", is_ls);
}

#[test]
fn test_lsr_l() {
    run_fixture_file_filtered("LSR.l.json.bin", is_ls);
}

#[test]
fn test_lsl_b() {
    run_fixture_file_filtered("LSL.b.json.bin", is_ls);
}

#[test]
fn test_lsl_w() {
    run_fixture_file_filtered("LSL.w.json.bin", is_ls);
}

#[test]
fn test_lsl_l() {
    run_fixture_file_filtered("LSL.l.json.bin", is_ls);
}

#[test]
fn test_roxr_b() {
    run_fixture_file_filtered("ROXR.b.json.bin", is_rox);
}

#[test]
fn test_roxr_w() {
    run_fixture_file_filtered("ROXR.w.json.bin", is_rox);
}

#[test]
fn test_roxr_l() {
    run_fixture_file_filtered("ROXR.l.json.bin", is_rox);
}

#[test]
fn test_roxl_b() {
    run_fixture_file_filtered("ROXL.b.json.bin", is_rox);
}

#[test]
fn test_roxl_w() {
    run_fixture_file_filtered("ROXL.w.json.bin", is_rox);
}

#[test]
fn test_roxl_l() {
    run_fixture_file_filtered("ROXL.l.json.bin", is_rox);
}

#[test]
fn test_ror_b() {
    run_fixture_file_filtered("ROR.b.json.bin", is_ro);
}

#[test]
fn test_ror_w() {
    run_fixture_file_filtered("ROR.w.json.bin", is_ro);
}

#[test]
fn test_ror_l() {
    run_fixture_file_filtered("ROR.l.json.bin", is_ro);
}

#[test]
fn test_rol_b() {
    run_fixture_file_filtered("ROL.b.json.bin", is_ro);
}

#[test]
fn test_rol_w() {
    run_fixture_file_filtered("ROL.w.json.bin", is_ro);
}

#[test]
fn test_rol_l() {
    run_fixture_file_filtered("ROL.l.json.bin", is_ro);
}
