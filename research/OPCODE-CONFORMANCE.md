# EA-001: Independent opcode and flag conformance

## Baseline
PR #3 merged at 7e45262ffd9fcfa7d51e46a4d8dae1b08edf508a after all 44 internal tests and exact reference framebuffer/terminal-PC checks for the two graphics fixtures passed. See CI runs 46422083610 and 46422083648. This phase changes only diagnostics/documentation, not guest semantics.

## External fixtures
Timendus v4.2: https://github.com/Timendus/chip8-test-suite/tree/v4.2#available-tests. Upstream GPLv3 suite; test ROMs are fetched as guest inputs, not vendored, linked, or redistributed. No ROMs committed. Hashes computed from fetched binary content; SHA-256 implementation checked against the standard abc vector.

| File | Bytes | Git blob SHA | SHA-256 |
| --- | ---: | --- | --- |
| bin/3-corax+.ch8 | 761 | 9fc874c917a5a6957c4affe5ac285211abb749b2 | 1c7e14eae14d6d5e1e47693804110354cbc4081defe4e6e5d9167c25ffc7b4b0 |
| bin/4-flags.ch8 | 1041 | 0698a105430952f06ce10f3d24c9286088f92277 | f00ddadd37bc878473de0c8f16faecf9985dea39036a3a796d551bc9fec47cfa |

## Evaluation protocol
- Profile: portable VIP-inspired; no keyboard events. Seed 42, 40 step slots per virtual tick, 600 ticks. Compare exact repeat, then extend to 1200 ticks and compare stable frame and final PC. Budgets are experimental limits, not hardware performance measurements.
- Corax+: inspect each of the 22 result markers (21 opcode families plus register width) against upstream README and pictures/corax+.png. Checkmarks indicate exercised happy-path behavior, not exhaustive correctness.
- Flags: inspect HAPPY, CARRY and OTHER groups against README and pictures/flags.png; check result and flag values plus VF as both operand positions where applicable. Do not misclassify a profile-dependent test as failure without checking upstream source and the project's VIP-inspired contract.
- Both sources end in a loop; derive exact terminal PCs from the pinned binary/control flow, then require the runner's reported PC to match. A stable framebuffer alone does not prove completion.
- Normalize screenshot colors using the actual palette and guest pixel centers, not exact equality with a single background RGB value. If pixels differ, inspect each marker and independently decode the relevant guest path before changing interpreter semantics.
- After explicit review of all expected markers, promote verified output hashes and expected PCs into strict CI gates. Never bless an observed hash simply because output is reproducible.

Status: diagnostic workflow added; execution and independent reference comparison pending. The core remains unchanged. No claim of full CHIP-8 conformance, historical fidelity, or physical scheduling performance.
