# Contributing

Keep the emulator core dependency-free and platform-independent where practical. Use Rust for implementation and tests. Separate guest virtual time from host time. Specify CHIP-8 dialect and compatibility behavior before implementing ambiguous opcodes.

Every semantic change needs a focused regression test. Run cargo fmt --check, cargo clippy --all-targets -- -D warnings, and cargo test before review. Do not add commercial ROMs or third-party code without license and provenance review. Use original synthetic test programs or appropriately licensed test suites.

Keep kernel mechanisms in Embers Kernel and submit changes there through normal review. Do not assume unimplemented kernel interfaces. Record experimental conditions and negative results; do not present simulated timing as physical-hardware evidence.
