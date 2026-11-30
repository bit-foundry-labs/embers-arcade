# Embers Arcade

Independent Rust-first emulation and real-time systems research. Embers Kernel remains upstream; no fork or kernel changes are required.

## EA-001: portable interpreter

This initial scaffold implements only CHIP-8 jump, immediate load, and wrapping immediate add. It is not yet a playable emulator. No external dependencies or commercial ROMs.

Run `cargo test`, `cargo fmt --check`, and `cargo clippy --all-targets -- -D warnings`.

Next: complete opcode semantics, stack and display, explicit timer ticks, deterministic input and random source, compatibility profiles, and conformance tests. Then add Linux and eventually Embers host adapters. See [research charter](research/CHARTER.md).
