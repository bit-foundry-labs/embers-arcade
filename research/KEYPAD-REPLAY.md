# EA-001: Keypad event replay and external validation

Baseline: PR #5 merged at 5e77f526e13beaaf8d8b9b857e8ba1dac2d4f996. All four final CI workflows passed: 46426448054 (42 core + 4 runner tests), 46426448206 (graphics), 46426448314 (opcode/flags), 46426448446 (quirks). This phase changes the host runner, not interpreter semantics.

## Replay contract
The trace command accepts an optional EVENT_FILE after the seed and boot byte. Each nonblank UTF-8 line has decimal tick, decimal CHIP-8 key (0..15), and down or up. Ticks are one-based, sorted, and within the run budget. Same-tick events preserve file order. Files are capped at 65536 bytes. Each tick advances the virtual timers, then delivers all events for that tick, then attempts guest steps. A blocked key wait yields to future scheduled events rather than terminating early; if no future events remain, it stops as before. No host sleeps or real-time measurements. A trace can specify a boot byte of 0 for ordinary startup. Three new runner tests cover timer progress during waits, same-tick order, and invalid trace inputs.

## External fixtures
Timendus v4.2, bin/6-keypad.ch8, 913 bytes, blob 4d1ecdccdf6968522529fff4a18492cd31032600, SHA-256 558902b0e406bb97dc808c16d55abf493706598246e3c77aea9d9401063169c9. GPLv3 ROM acquired externally; no ROM redistribution or linking. Source: https://github.com/Timendus/chip8-test-suite/blob/v4.2/src/tests/6-keypad.8o. Upstream references: pictures/keypad-down.png, pictures/keypad-up.png, pictures/keypad-getkey.png.

| Mode | Boot byte | Events | Expected |
| --- | ---: | --- | --- |
| Ex9E DOWN | 1 | tick 100: keys 1 and 6 down | only 1 and 6 highlighted |
| ExA1 UP | 2 | same held-key events | all other keys highlighted |
| Fx0A GETKEY | 3 | tick 300: key 6 down; tick 310: key 6 up | ALL GOOD and final key wait |

Seed 42, 100 step slots per virtual tick, repeated at 600 and 1200 ticks. Both held-key modes continuously scan, so their final PCs need not match across different budgets. The GETKEY result must stop on the final wait after the delay timer has expired and the selected key is released. Independently compare all result frames against the upstream screenshots and inspect final PC for GETKEY before adding strict gates. If timing proves insufficient, diagnose trace scheduling rather than changing the core to force a result.

Status: diagnostics proposed, not yet executed. Internal total expected 49 tests, pending CI. No new historical compatibility or performance claims.
