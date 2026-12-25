//! Checks the decoder against every possible opcode.

use m68k_emu::{Model, OpCode, instruction::decode::decode_instruction};

/// One bit per opcode, written by `tests/data/generate_valid_opcodes.py`.
static VALID: &[u8; 8192] = include_bytes!("data/68000-valid-opcodes.bin");

#[test]
fn decoder_accepts_exactly_the_68000_opcodes() {
    let wrong: Vec<String> = (0..=0xFFFFu16)
        .filter(|op| {
            let accepted = !matches!(
                decode_instruction(*op, Model::M68000),
                None | Some(OpCode::Illegal | OpCode::LineA | OpCode::LineF)
            );
            let valid = VALID[(op >> 3) as usize] >> (op & 7) & 1 == 1;
            accepted != valid
        })
        .map(|op| format!("{op:04X}"))
        .collect();
    assert!(
        wrong.is_empty(),
        "{} wrong: {:?}",
        wrong.len(),
        &wrong[..wrong.len().min(40)]
    );
}

#[test]
fn lines_a_and_f_are_never_interpreted() {
    for low in 0..=0x0FFF {
        assert_eq!(
            decode_instruction(0xA000 | low, Model::M68000),
            Some(OpCode::LineA)
        );
        assert_eq!(
            decode_instruction(0xF000 | low, Model::M68000),
            Some(OpCode::LineF)
        );
    }
}
