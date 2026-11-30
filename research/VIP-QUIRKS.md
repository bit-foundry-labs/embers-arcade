# EA-001: CHIP-8 profile quirks validation

## Baseline and provenance
PR #4 merged at 96d5cd7b355175e9edd7aaaec3e3788d399320f1. The 44 internal tests and four external graphics/arithmetic fixtures had passed. This phase adds an optional boot parameter, two unit tests and a diagnostic workflow; it does not modify instruction semantics.

External test: Timendus v4.2, bin/5-quirks.ch8 (3232 bytes), Git blob 1c87f6cde015ad494756a8252f027de0f23e1ffa, SHA-256 d839350268a3e73c7a16562b3d23c85aa1b92a567f5f61bd6727b1ea44635679. The GPLv3 ROM is fetched as a guest input, not committed, redistributed or linked. Source: https://github.com/Timendus/chip8-test-suite/blob/v4.2/src/tests/5-quirks.8o. Reference: pictures/quirks.png, Git blob 0cd0df7cebf9c1cdfa66a78f5695883e29bce2e3.

## Expected CHIP-8 results
| Quirk | Expected |
| --- | --- |
| VF reset | ON |
| Memory index increment | ON |
| Display wait | ON |
| Clipping | ON |
| VX-only shifting | OFF |
| VX-based offset jump | OFF |

All six checkmarks should appear. The upstream README describes SLOW as an inconclusive display-wait test at insufficient cycles per frame. Inspect the actual results rather than changing semantics based on a diagnostic mismatch.

## Protocol
The upstream ROM documents selection value 1 at guest address 0x1FF. The new load_with_boot_byte API initializes this byte only after successful normal load; ordinary loads still reset it to zero. The trace CLI accepts it as the optional positional argument after seed. No generic memory-write interface or ROM-specific dispatch is introduced.

Run twice at 1200 virtual ticks and 100 step slots per tick, and again at 2400 ticks; use seed 42 and boot byte 1 throughout. These are experimental bounds, not physical CPU rates. Compare frames and reports across runs. The source ends its results screen in a key wait; verify the reported PC corresponds to the final Fx0A, and compare the complete 64x32 guest framebuffer against the upstream passing reference, accounting for screenshot color normalization. A blocked key alone is not proof of completion. If any marker disagrees, isolate the relevant execution path and distinguish scheduler/adapter behavior from core semantics.

Status: proposed diagnostic workflow, no execution evidence yet. Promote independently verified results to strict regression gates after review. No support for SUPER-CHIP, XO-CHIP, exact historical hardware timing, or complete keypad/audio validation is claimed.
