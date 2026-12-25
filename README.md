# m68k-emu

An emulator for the Motorola 68000 (aka "M68k") written in rust.

> [!caution]
> AI was used to generate the execution algorithms for the Operation Codes (or "OpCodes" or formally "assembly instructions") and tests.
>
> Although, the generated code was heavily reviewed by me (a mere human) & constantly refactored to remove the initial sloppiness.

## Goals

There have been other m68k emulators written in rust, but only a few of them went beyond being a proof-of-concept. Still, they didn't fit the needs I had envisioned.

This project aims to satisfy the following goals:

- `no_std` compliant. Designed with embedded Rust in mind.
- Ability to save/load a snapshot of the complete CPU state (`CpuState`).
- Customizable storage, devices, wait states and interrupts using the `M68kBus` trait.
- Verified with a known-good [single-step test suite](tests/single-step-assets) (generated from MAME implementation). Beyond the [official manuals](truths/docs), [WinUAE](https://github.com/tonioni/WinUAE) and [Musashi](https://github.com/kstenerud/Musashi) are used as sources of truth.
- Optional debugger feature (via `M68kDebugger` trait) to perform special/extra handling at start/end of each instruction's execution.

This project was designed to be used as a driver library. It is not designed to be a standalone executable binary.

## Status

Only the 68000 is supported (also the 68HC000 and 68SEC000). Other members of the family are planned.

All 317,500 single-step cases pass. Each one compares the registers, the memory, the prefetch queue, the number of clocks, and every bus access in order with its address, data and function code.

The suite runs one instruction at a time and has no interrupts, traces, bus errors or resets. For those, the hand-written tests follow the manual and WinUAE.

### Usage

```bash
cargo add m68k-emu
```

Implement `M68kBus` for your machine. The CPU reports every access with the clock at which it starts, so the machine can first run its other devices up to that clock, and then answer with wait states. See the crate documentation (`cargo doc --open`) for a complete example.

```rust
let mut cpu = M68k::new(machine);
cpu.run_until(deadline); // in CPU clocks
```

Whatever the emulated program does wrong becomes an exception of the emulated CPU, or halts it. It never becomes a Rust error or panic.

### Known limits

- The emulation cannot pause in the middle of an instruction. A device that takes the bus delays the CPU through wait states.
- Interrupts are sampled between instructions. The real chip samples them at a point near the end of an instruction.
- The number of clocks of a bus error comes from WinUAE, because the manual and the test suite do not settle it.

## Releases

After each merge, [release-plz](https://release-plz.dev) opens or renews a pull request with the next version and changelog. Merging that one publishes the crate on [crates.io](https://crates.io/crates/m68k-emu) and makes a release with a tag such as `v0.2.0`.

## License

[GPL-3.0-or-later](LICENSE).

The number of clocks that `DIVU` takes is calculated with the method of Jorge Cwik (2005), as found in [WinUAE](https://github.com/tonioni/WinUAE). It is under the GPL, version 2 or later.
