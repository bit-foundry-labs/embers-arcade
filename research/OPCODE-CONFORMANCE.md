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

Status: independent opcode and flags reference comparisons passed; strict gates added, awaiting CI. The core remains unchanged. No claim of full CHIP-8 conformance, historical fidelity, or physical scheduling performance.

## Independent reference comparison

Diagnostic head 7e510f79d0e149a452bb8e0d8d46719ff66dae9d; run 46423140340, job 141863177182. Both external ROM checksums and the 600/1200-tick comparisons passed. Rust validation run 46423140423 also succeeded.

| Test | 600-tick attempts / retired | 1200-tick attempts / retired | Terminal PC | Lit pixels | Reference mismatch count |
| --- | --- | --- | --- | ---: | ---: |
| Corax+ | 21692 / 21625 | 45692 / 45625 | 049c | 503 | 0 / 2048 |
| Flags | 21909 / 21831 | 45909 / 45831 | 0542 | 495 | 0 / 2048 |

Decoded v4.2 reference PNGs independently from the upstream repository. Both are 768x384 RGBA; sampled the center of each 12x12 pixel block. The two sampled colors are (153,102,1,255) and (255,204,1,255); classified red > 200 as set. Compared all 2048 samples per reference against the exact 32 ASCII rows from the CI log. Both matched without any exceptions. All displayed result markers agree with the upstream passing references. Reference Git blobs: corax+.png 72e525665eaecf850335d0baed1c8483a482e2f7; flags.png 6e4ca50033b85f250fdc8bfc51d5ded74889c4ea.

Verified the pinned ROM bytes at the reported final PCs encode self-jumps: 149c and 1542 respectively, consistent with the source's final loop. Both runs report no key wait or random input. The canonical PBM hashes from CI, now justified by independent reference comparison, are e8008d358533cebb07563967e33c9ae704bdb970fe2f3ad430d62627ce5673d1 (Corax+) and 6937aaa134782e1b20b44a220c2eb4092a76ee511a420de55a8b9505c2f89f2b (Flags). The new workflow asserts these hashes and terminal PCs; final-head CI remains pending.

Scope: these fixtures pass their documented checks; this is not exhaustive instruction-space coverage or proof of precise VIP timing. Quirks, keypad, audio and platform benchmarking remain open. No interpreter changes were necessary.
