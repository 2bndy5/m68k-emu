# m68k-emu

An emulator for the Motorola 68000 (aka "M68k") written in rust.

> [!caution]
> AI was used to generate the execution algorithms for the Operation Codes (or "OpCodes" or formally "assembly instructions") and tests.
>
> Although, the generated code was heavily reviewed by me (a mere human) & constantly refactored to remove the initial slopiness.

## Goals

There have been other m68k emulators written in rust, but only few of them went beyond being a proof-of-concept. Still, they didn't fit the needs I had envisioned.

This project aims to satisfy the following goals:

- `no_std` compliant. Designed with embedded Rust in mind.
- Ability save/load a snapshot of the m68k registers
- Customizable storage using a `M68kBus` trait.
- Verified with a (mostly) known-good [single-step test suite](tests/single-step-assets) (generated from MAME implementation). Also uses WinUAE and Musashi as [sources of truth](/truths) beyond the official manuals.
- Optional debugger feature (via `M68kDebugger` trait) to perform special/extra handling at start/end of each instruction's execution.

This project was designed to be used as a driver library. It is not designed to be a standalone executable binary.
