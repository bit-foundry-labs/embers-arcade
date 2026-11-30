# Embers Arcade

Independent Rust-first emulation and real-time systems research. Embers Kernel remains upstream; no fork or kernel changes are required.

## EA-001: portable interpreter

The portable core implements CHIP-8 arithmetic, conditional skips, jumps, checked subroutine calls/returns, index and memory transfer operations, BCD, and externally driven virtual timers. The core also supports font lookup, monochrome XOR sprite drawing and virtual vblank synchronization. The core supports ordered keypad events and explicitly supplied random bytes. Actual sound output and independent conformance validation are pending. It is not yet a playable emulator. No external dependencies or commercial ROMs.

Run `cargo test`, `cargo fmt --check`, and `cargo clippy --all-targets -- -D warnings`.

The core has 40 passing internal tests at the merged baseline, including deterministic replay. Next: independently validate compatibility. Then add Linux and eventually Embers host adapters. See [research charter](research/CHARTER.md).

## Bounded host test runner

Run a separately acquired, appropriately licensed CHIP-8 ROM with a fixed virtual tick budget and seeded random stream:

```sh
cargo run --bin trace -- path/to/test.ch8 600 20 42 > frame.pbm
```

The positional parameters are ROM path, virtual ticks, step slots per tick, and optional u32 seed (default 1). Each tick is delivered before guest steps; a blocked draw yields until the next tick. Random bytes come from a wrapping LCG (state = state * 1664525 + 1013904223 modulo 2^32; high byte used), consumed only when requested. One step slot includes at most one random retry. Key wait stops the run; scripted keypad traces are not implemented yet. Guest faults exit nonzero. Input is limited to 3584 bytes and the run to 10 million step slots (at most 20 million core calls). Stdout is a P1 PBM framebuffer; stderr reports seed, ticks, slots, retired instructions, consumed bytes and key-wait status. PBM 1 denotes a set guest pixel (black in standard PBM viewers). Reaching the budget or key wait is not proof of conformance. No wall-clock or performance measurements are produced. Keep external ROMs outside version control and record their provenance and SHA-256 separately.
