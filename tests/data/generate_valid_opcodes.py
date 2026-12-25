#!/usr/bin/env python3
"""Writes 68000-valid-opcodes.bin: one bit per opcode, set when a 68000 runs it.

Bit `op & 7` of byte `op >> 3` belongs to opcode `op`. Lines A and F and $4AFC
(ILLEGAL) are left clear, because they always raise an exception.

The opcode tables of WinUAE and Musashi are read separately. If they disagree
about an opcode that is not settled in OVERRIDES, the script fails.

Give it clones of both emulators. The file was made from these commits:

- https://github.com/tonioni/WinUAE at 0e2f35e4a537d8aef54dde50ab65952be4f4eb47
- https://github.com/kstenerud/Musashi at 313ebf1bd9f4d0d93341eb5ce21fd8a119e9dbdd

    python generate_valid_opcodes.py path/to/WinUAE path/to/Musashi
"""

import itertools
import re
import sys
from pathlib import Path

OUTPUT = Path(__file__).with_name("68000-valid-opcodes.bin")

# Opcodes on which the tables disagree: opcode -> valid, settled with M68000PM.
OVERRIDES: dict[int, bool] = {}

# WinUAE's names of the addressing modes, as (mode, registers).
MODES = {
    "Dreg": (0, range(8)),
    "Areg": (1, range(8)),
    "Aind": (2, range(8)),
    "Aipi": (3, range(8)),
    "Apdi": (4, range(8)),
    "Ad16": (5, range(8)),
    "Ad8r": (6, range(8)),
    "absw": (7, [0]),
    "absl": (7, [1]),
    "PC16": (7, [2]),
    "PC8r": (7, [3]),
    "Immd": (7, [4]),
}


def fields(names):
    return {MODES[name][0] << 3 | reg for name in names for reg in MODES[name][1]}


def winuae(clone):
    valid = set()
    row = re.compile(r"^([01a-zA-Z ]{19}):(\d)\d\d:[^:]*:[^:]*:[^:]*:[^:]*:\s*(\S+)\s*(.*)$")
    for line in (clone / "table68k").read_text("latin-1").splitlines():
        match = row.match(line)
        if not match or match[2] != "0":
            continue
        pattern = match[1].replace(" ", "")
        is_destination = "d" in pattern
        allowed = {name for name in MODES if not (is_destination and name in ("PC16", "PC8r", "Immd"))}
        # `[!A,B]` excludes modes. `[A,B]` lists them, and `[A-B]` is A read as B.
        if filters := re.search(r"[sd]\[([^\]]*)\]", match[4]):
            names = {name.split("-")[0] for name in filters[1].lstrip("!").split(",")}
            allowed = allowed - names if filters[1].startswith("!") else names
        ea = fields(allowed)
        for op in expand(pattern):
            letters = {}
            for bit, letter in enumerate(reversed(pattern)):
                letters[letter] = letters.get(letter, 0) | (op >> bit & 1) << pattern[::-1][:bit].count(letter)
            size = letters.get("z")
            # `C` is any condition except "false", whose encoding is BSR.
            if size == 3 or letters.get("C") == 1:
                continue
            if "I" in letters and letters["I"] in (0, 0xFF):
                continue
            if letters.keys() & set("sd"):
                # A MOVE's `DDDddd` destination has its register first.
                if pattern[4:10] == "DDDddd":
                    source = op & 0x3F
                    target = (op >> 6 & 7) << 3 | op >> 9 & 7
                    if target not in ea or source not in fields(MODES):
                        continue
                    if op >> 12 == 1 and source >> 3 == 1:
                        continue
                else:
                    mode = op & 0x3F
                    if mode not in ea:
                        continue
                    # Address registers have no byte form.
                    if size == 0 and mode >> 3 == 1 and "-" not in match[4]:
                        continue
            valid.add(op)
    return valid


def expand(pattern):
    options = [(char,) if char in "01" else "01" for char in pattern]
    for bits in itertools.product(*options):
        yield int("".join(bits), 2)


def musashi(clone):
    letters = dict(zip("A+-DXWLdxI", ["Aind", "Aipi", "Apdi", "Ad16", "Ad8r", "absw", "absl", "PC16", "PC8r", "Immd"]))
    valid = set()
    text = (clone / "m68k_in.c").read_text("latin-1")
    table = text.split("M68KMAKE_TABLE_START")[1].split("M68KMAKE_TABLE_END")[0]
    for line in table.splitlines():
        parts = line.split()
        if len(parts) < 7 or not re.fullmatch(r"[01.]{16}", parts[4]) or parts[6] == ".":
            continue
        allowed = fields(letters[char] for char in parts[5] if char in letters)
        for op in expand(parts[4]):
            if not allowed or op & 0x3F in allowed:
                valid.add(op)
    return valid


def main():
    if len(sys.argv) != 3:
        sys.exit(__doc__)
    winuae_clone, musashi_clone = map(Path, sys.argv[1:])
    always_trap = set(range(0xA000, 0xB000)) | set(range(0xF000, 0x10000)) | {0x4AFC}
    first, second = winuae(winuae_clone) - always_trap, musashi(musashi_clone) - always_trap
    disputed = sorted((first ^ second) - OVERRIDES.keys())
    print(f"WinUAE {len(first)}, Musashi {len(second)}, disputed {len(disputed)}")
    for op in disputed[:200]:
        print(f"{op:04X} WinUAE={op in first} Musashi={op in second}")
    if disputed:
        sys.exit(1)
    valid = (first & second) | {op for op, is_valid in OVERRIDES.items() if is_valid}
    bits = bytearray(8192)
    for op in valid:
        bits[op >> 3] |= 1 << (op & 7)
    OUTPUT.write_bytes(bits)
    print(f"{len(valid)} valid opcodes")


if __name__ == "__main__":
    main()
