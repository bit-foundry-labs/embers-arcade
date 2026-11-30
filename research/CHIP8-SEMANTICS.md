# EA-001: CHIP-8 semantics and execution contract (proposed)

## Scope and evidence
Target a portable CHIP-8 interpreter inspired by the RCA COSMAC VIP, not cycle-accurate CDP1802 hardware emulation. Later CHIP-48/SUPER-CHIP/XO-CHIP profiles are out of scope. Historical behavior is distinguished below from deliberate research-model choices.

Sources:
- RCA, *COSMAC VIP Instruction Manual* (1978), chapter III, table I and appendix C: https://bitsavers.trailing-edge.com/components/rca/cosmac/COSMAC_VIP_Instruction_Manual_1978.pdf
- Laurence Scotford, original interpreter analysis: https://laurencescotford.net/2020/07/25/chip-8-on-the-cosmac-vip-instruction-index/
- CHIP-8 extensions reference, historical behavior and undocumented instructions: https://chip-8.github.io/extensions/
- Timendus conformance tests (validation reference, not imported): https://github.com/Timendus/chip8-test-suite

## State and instruction contract
Project model: 4096-byte memory, program entry 0x200, sixteen u8 registers, u16 PC and I, 12-entry return stack, 64x32 monochrome framebuffer, sixteen keys, delay and sound counters. Registers and display are separate from guest RAM (unlike VIP hardware). Reset/load clears state and installs a documented font below 0x200. Reject oversized loads before mutation. A fetch needs two available bytes; do not silently mask out-of-range addresses. Check jump/return destinations and all data spans before committing writes. Invalid opcodes, stack overflow/underflow, invalid memory accesses return typed faults without partial state mutation. This safety policy is a project choice, not a historical hardware guarantee.

Instruction implementation groups (hex notation; x and y register indices, n nibble, nn byte, nnn address):
- Control: 00E0 clear; 00EE return; 1nnn jump; 2nnn call (push following PC); 3xnn/4xnn skip equal/not equal immediate; 5xy0/9xy0 skip equal/not equal registers. Require final zero on 5/9 forms. Bnnn jumps relative to V0. Other 0nnn machine-code calls explicitly unsupported.
- Arithmetic: 6xnn load; 7xnn add modulo 256 without separately writing carry; 8xy0 copy; 8xy1/2/3 bitwise OR/AND/XOR; 8xy4 sum with carry; 8xy5 and 8xy7 differences with no-borrow flag; 8xy6 and 8xyE shift. Snapshot operands before writes, then write result before any flag so aliases of VF are well-defined.
- Data: Annn sets I; Cxnn masks supplied random byte; Fx1E adds Vx to I without changing VF (checked u16 addition, data access separately checked); Fx29 selects digit font (low nibble in proposed model); Fx33 writes three decimal digits; Fx55/Fx65 transfer inclusive V0..Vx.
- Video/input/time: Dxyn XOR sprite with collision flag; Ex9E/ExA1 test held key using low nibble; Fx0A waits for a press and release; Fx07 reads delay; Fx15/Fx18 set delay/sound. Dxy0 is deferred/unsupported, not a 16x16 extension.

## Compatibility decisions and regression vectors
| Feature | VIP-inspired target | Test |
| --- | --- | --- |
| Shift | source Vy; VF receives shifted-out bit | V1=0x80,V2=3; 8126 gives V1=1,VF=1 |
| Logic flag | clear VF for OR/AND/XOR | seed VF=1 then 8121; VF=0 |
| Memory transfer | I advances by x+1 | I=0x300, F255 ends at 0x303 |
| Offset jump | use V0 | V0=4,V2=8,B210 targets 0x214 |
| Sprite edge | reduce origin modulo dimensions, clip spill | x=63,y=31, two rows of 0xff affect one pixel |
| Collision | XOR erases set pixels, VF=1 if any erased | draw identical sprite twice |
| Display wait | one virtual vblank per draw; no host sleep | blocked step then tick permits pending draw |
| Key wait | press/release state, timers continue | key events while blocked; release resumes |
| Borrow | equality is no borrow | V1=V2=7,8125 gives V1=0,VF=1 |

Sources differ from later variants especially for shifts, logic flags, I advancement, offset jumps, display timing. Preserve these differences as explicit decisions, not accidental host behavior. For Fx0A exact pre-held/multi-key edge behavior and sound timer value 1, verify against original interpreter analysis before implementation. Do not claim full VIP compatibility.

## Deterministic clock and event interface
Separate step execution from virtual time. The implemented step result distinguishes retired instructions, blocked on vblank, blocked on key and blocked on random input from faults. Virtual 60 Hz tick decreases each nonzero timer and supplies a draw opportunity; blocked steps consume neither instruction retirement nor time. Host chooses when to deliver ticks; do not call wall clocks, sleep, entropy or OS APIs from the core. Inject deterministic random bytes and ordered input events from harness; record seed/trace, instruction budget and tick schedule. Use bounded execution budgets even for malformed guest loops. Define tie ordering (tick, input, then step) for a replay harness. These are proposed model choices, not original cycle timing.

## Implemented display model
- Framebuffer is 32 rows of 64 bits; bit x in row y represents pixel (x,y). The host can inspect rows read-only; no host graphics library is required.
- The 16 hexadecimal 4x5 glyphs occupy 0x050..0x09f, five bytes per glyph, with the leftmost pixel in bit 7. This is a portable font layout, not a claim of identical original VIP font data or address placement.
- Reset/load clears the framebuffer and removes draw permission. Each virtual tick supplies one draw opportunity; consecutive ticks coalesce rather than accumulating credits. A valid Dxyn (n>0) consumes permission; if no permission is available, it returns BlockedOnVblank without mutating state. An invalid sprite span or next PC faults before consuming permission. 00E0 clears without consuming permission or changing VF.
- Starting coordinates are reduced modulo 64 and 32; sprites are clipped beyond the right and bottom edges. VF is 1 iff any pixel was erased. Operand values are captured before VF changes.
- This virtual synchronization contract is deliberately reproducible; it is not a claim of cycle-accurate VIP display timing.

## Implemented input and randomness model
- Key levels are stored in a 16-bit mask. Host events use set_key(key, pressed); key values outside 0..15 fault without mutation, and repeated levels do not create edges. Ex9E/ExA1 use the low nibble of Vx.
- Fx0A arms a wait on its first valid attempt. Only a new press edge after arming selects a key; pre-held keys do not satisfy the wait. The first selected key must be released, after which a subsequent step retires with its value in Vx. Press/release events between steps are retained. Other keys cannot replace the selection. The PC and guest register are unchanged until retirement, but the internal wait state is armed/updated. Ticks continue independently. A successful load resets levels and wait state.
- These are explicit portable semantics, not exact VIP keyboard scanning/debounce behavior. See Laurence Scotford, [Keyboard Input](https://laurencescotford.net/2020/07/19/chip-8-on-the-cosmac-vip-keyboard-input/). Historical beep behavior and pre-held-key differences require separate fidelity research.
- Cxnn returns BlockedOnRandom until the host supplies a byte using step_with_random(byte). The instruction masks it with nn. No entropy source or hidden PRNG is used; bytes supplied to other instructions are ignored, not stored. A host should request a byte only in response to BlockedOnRandom and record it for replay.
- Host event ordering is part of the experimental trace; host code should not directly alter public CPU registers or PC while a guest instruction is blocked. The current API assumes exclusive mutable access, not concurrent callbacks.

## Acceptance gates
1. Unit tests covering each opcode, aliases involving VF, malformed decode, stack and address boundaries, fault atomicity and timer saturation.
2. Reproduce identical final state and framebuffer for identical initial state and event trace.
3. Independently check historical quirks using conformance ROMs after license/provenance review; record revisions and expected results.
4. Run fmt, clippy and test in CI. Do not claim game compatibility until verified.
5. Only then build Linux host benchmarks; no kernel changes in EA-001.

Open questions: precise original sound/key timing and font layout; I overflow compatibility; exact display-wait edge ordering; whether to offer a separate legacy memory layout later. Resolve and record before claiming hardware-level fidelity.
