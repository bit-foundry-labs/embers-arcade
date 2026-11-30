#![no_std]
#![forbid(unsafe_code)]
//! Portable CHIP-8 core with virtual timers and a monochrome framebuffer.

const MEMORY_SIZE: usize = 4096;
const ENTRY: u16 = 0x200;
const STACK_DEPTH: usize = 12;
pub const DISPLAY_WIDTH: usize = 64;
pub const DISPLAY_HEIGHT: usize = 32;
const FONT_BASE: u16 = 0x50;
const FONT: [[u8; 5]; 16] = [
    [0xf0, 0x90, 0x90, 0x90, 0xf0],
    [0x20, 0x60, 0x20, 0x20, 0x70],
    [0xf0, 0x10, 0xf0, 0x80, 0xf0],
    [0xf0, 0x10, 0xf0, 0x10, 0xf0],
    [0x90, 0x90, 0xf0, 0x10, 0x10],
    [0xf0, 0x80, 0xf0, 0x10, 0xf0],
    [0xf0, 0x80, 0xf0, 0x90, 0xf0],
    [0xf0, 0x10, 0x20, 0x40, 0x40],
    [0xf0, 0x90, 0xf0, 0x90, 0xf0],
    [0xf0, 0x90, 0xf0, 0x10, 0xf0],
    [0xf0, 0x90, 0xf0, 0x90, 0x90],
    [0xe0, 0x90, 0xe0, 0x90, 0xe0],
    [0xf0, 0x80, 0x80, 0x80, 0xf0],
    [0xe0, 0x90, 0x90, 0x90, 0xe0],
    [0xf0, 0x80, 0xf0, 0x80, 0xf0],
    [0xf0, 0x80, 0xf0, 0x80, 0x80],
];

#[derive(Debug, PartialEq, Eq)]
pub enum StepOutcome {
    Retired,
    BlockedOnVblank,
    BlockedOnKey,
    BlockedOnRandom,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Fault {
    MemoryBounds,
    UnsupportedOpcode(u16),
    StackOverflow,
    StackUnderflow,
    IndexOverflow,
    InvalidKey(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyPhase {
    Press,
    Release(u8),
    Ready(u8),
}

pub struct Machine {
    memory: [u8; MEMORY_SIZE],
    pub v: [u8; 16],
    pub pc: u16,
    pub i: u16,
    delay: u8,
    sound: u8,
    framebuffer: [u64; DISPLAY_HEIGHT],
    draw_ready: bool,
    keys: u16,
    key_wait: Option<(u16, KeyPhase)>,
    stack: [u16; STACK_DEPTH],
    sp: usize,
}

impl Machine {
    pub fn new() -> Self {
        let mut memory = [0; MEMORY_SIZE];
        for (digit, glyph) in FONT.iter().enumerate() {
            let start = usize::from(FONT_BASE) + digit * 5;
            memory[start..start + 5].copy_from_slice(glyph);
        }
        Self {
            memory,
            v: [0; 16],
            pc: ENTRY,
            i: 0,
            delay: 0,
            sound: 0,
            framebuffer: [0; DISPLAY_HEIGHT],
            draw_ready: false,
            keys: 0,
            key_wait: None,
            stack: [0; STACK_DEPTH],
            sp: 0,
        }
    }

    pub fn load(&mut self, rom: &[u8]) -> Result<(), Fault> {
        if rom.len() > MEMORY_SIZE - ENTRY as usize {
            return Err(Fault::MemoryBounds);
        }
        *self = Self::new();
        self.memory[ENTRY as usize..ENTRY as usize + rom.len()].copy_from_slice(rom);
        Ok(())
    }

    /// Load a ROM and initialize the guest byte immediately before its entry.
    ///
    /// This is an optional host-supplied boot parameter at 0x1FF.
    /// Ordinary loads reset it to zero. Guest instructions may modify it.
    pub fn load_with_boot_byte(&mut self, rom: &[u8], boot_byte: u8) -> Result<(), Fault> {
        self.load(rom)?;
        self.memory[ENTRY as usize - 1] = boot_byte;
        Ok(())
    }

    /// Advance one externally supplied virtual 60 Hz tick.
    pub fn tick(&mut self) {
        self.delay = self.delay.saturating_sub(1);
        self.sound = self.sound.saturating_sub(1);
        self.draw_ready = true;
    }

    pub fn delay_timer(&self) -> u8 {
        self.delay
    }

    pub fn sound_timer(&self) -> u8 {
        self.sound
    }

    /// Row-major monochrome framebuffer; bit x of row y is pixel (x, y).
    pub fn framebuffer(&self) -> &[u64; DISPLAY_HEIGHT] {
        &self.framebuffer
    }

    /// Deliver one ordered key event. Repeated levels do not create edges.
    pub fn set_key(&mut self, key: u8, pressed: bool) -> Result<(), Fault> {
        if key >= 16 {
            return Err(Fault::InvalidKey(key));
        }
        let mask = 1_u16 << key;
        let was_pressed = self.keys & mask != 0;
        if was_pressed == pressed {
            return Ok(());
        }
        if pressed {
            self.keys |= mask;
        } else {
            self.keys &= !mask;
        }

        if let Some((pc, phase)) = self.key_wait {
            if pc == self.pc {
                let next = match phase {
                    KeyPhase::Press if pressed => KeyPhase::Release(key),
                    KeyPhase::Release(selected) if selected == key && !pressed => {
                        KeyPhase::Ready(key)
                    }
                    _ => phase,
                };
                self.key_wait = Some((pc, next));
            }
        }
        Ok(())
    }

    fn data_range(&self, count: usize) -> Result<core::ops::Range<usize>, Fault> {
        let start = usize::from(self.i);
        let end = start.checked_add(count).ok_or(Fault::MemoryBounds)?;
        if end > MEMORY_SIZE {
            return Err(Fault::MemoryBounds);
        }
        Ok(start..end)
    }

    fn check_pc(pc: u16) -> Result<u16, Fault> {
        if usize::from(pc) + 2 > MEMORY_SIZE {
            return Err(Fault::MemoryBounds);
        }
        Ok(pc)
    }

    pub fn step(&mut self) -> Result<StepOutcome, Fault> {
        self.step_inner(None)
    }

    /// Supply a random byte for a Cxnn instruction. Other opcodes ignore it.
    pub fn step_with_random(&mut self, byte: u8) -> Result<StepOutcome, Fault> {
        self.step_inner(Some(byte))
    }

    fn step_inner(&mut self, random: Option<u8>) -> Result<StepOutcome, Fault> {
        let p = usize::from(Self::check_pc(self.pc)?);
        let op = u16::from_be_bytes([self.memory[p], self.memory[p + 1]]);
        let x = ((op >> 8) & 15) as usize;
        let y = ((op >> 4) & 15) as usize;
        let nn = op as u8;
        let nnn = op & 0xfff;
        let a = self.v[x];
        let b = self.v[y];
        let mut next = self.pc + 2;
        let mut register = None;
        let mut flag = None;
        let mut push = None;
        let mut pop = false;

        match op >> 12 {
            0 if op == 0x00e0 => {
                Self::check_pc(next)?;
                self.framebuffer.fill(0);
            }
            0 if op == 0x00ee => {
                if self.sp == 0 {
                    return Err(Fault::StackUnderflow);
                }
                next = self.stack[self.sp - 1];
                pop = true;
            }
            1 => next = nnn,
            2 => {
                if self.sp == STACK_DEPTH {
                    return Err(Fault::StackOverflow);
                }
                push = Some(Self::check_pc(next)?);
                next = nnn;
            }
            3 => {
                if a == nn {
                    next += 2;
                }
            }
            4 => {
                if a != nn {
                    next += 2;
                }
            }
            5 if op & 15 == 0 => {
                if a == b {
                    next += 2;
                }
            }
            6 => register = Some(nn),
            7 => register = Some(a.wrapping_add(nn)),
            8 => {
                let (value, carry) = match op & 15 {
                    0 => (b, None),
                    1 => (a | b, Some(0)),
                    2 => (a & b, Some(0)),
                    3 => (a ^ b, Some(0)),
                    4 => {
                        let (value, carry) = a.overflowing_add(b);
                        (value, Some(u8::from(carry)))
                    }
                    5 => (a.wrapping_sub(b), Some(u8::from(a >= b))),
                    6 => (b >> 1, Some(b & 1)),
                    7 => (b.wrapping_sub(a), Some(u8::from(b >= a))),
                    0xe => (b << 1, Some(b >> 7)),
                    _ => return Err(Fault::UnsupportedOpcode(op)),
                };
                register = Some(value);
                flag = carry;
            }
            9 if op & 15 == 0 => {
                if a != b {
                    next += 2;
                }
            }
            0xa => {
                Self::check_pc(next)?;
                self.i = nnn;
            }
            0xb => next = nnn + u16::from(self.v[0]),
            0xc => {
                Self::check_pc(next)?;
                match random {
                    Some(byte) => register = Some(byte & nn),
                    None => return Ok(StepOutcome::BlockedOnRandom),
                }
            }
            0xd if op & 15 != 0 => {
                Self::check_pc(next)?;
                let range = self.data_range(usize::from(op & 15))?;
                if !self.draw_ready {
                    return Ok(StepOutcome::BlockedOnVblank);
                }

                // Wrap the starting coordinate, clip the sprite at the edges.
                // Snapshot register operands before updating the collision flag.
                let origin_x = usize::from(a) % DISPLAY_WIDTH;
                let origin_y = usize::from(b) % DISPLAY_HEIGHT;
                let mut collision = false;
                for (dy, &sprite) in self.memory[range].iter().enumerate() {
                    if origin_y + dy >= DISPLAY_HEIGHT {
                        break;
                    }
                    for dx in 0..8 {
                        if origin_x + dx >= DISPLAY_WIDTH {
                            break;
                        }
                        if sprite & (0x80 >> dx) != 0 {
                            let pixel = 1_u64 << (origin_x + dx);
                            let row = &mut self.framebuffer[origin_y + dy];
                            collision |= *row & pixel != 0;
                            *row ^= pixel;
                        }
                    }
                }
                flag = Some(u8::from(collision));
                self.draw_ready = false;
            }
            0xe => {
                let held = self.keys & (1_u16 << (a & 15)) != 0;
                let skip = match nn {
                    0x9e => held,
                    0xa1 => !held,
                    _ => return Err(Fault::UnsupportedOpcode(op)),
                };
                if skip {
                    next += 2;
                }
            }
            0xf => {
                // Validate the next instruction address before any data or timer write.
                Self::check_pc(next)?;
                match nn {
                    0x07 => register = Some(self.delay),
                    0x0a => match self.key_wait {
                        Some((pc, KeyPhase::Ready(key))) if pc == self.pc => {
                            register = Some(key);
                        }
                        Some((pc, _)) if pc == self.pc => {
                            return Ok(StepOutcome::BlockedOnKey);
                        }
                        _ => {
                            self.key_wait = Some((self.pc, KeyPhase::Press));
                            return Ok(StepOutcome::BlockedOnKey);
                        }
                    },
                    0x15 => self.delay = a,
                    0x18 => self.sound = a,
                    0x1e => {
                        let advanced = self.i.checked_add(u16::from(a));
                        self.i = advanced.ok_or(Fault::IndexOverflow)?;
                    }
                    0x29 => self.i = FONT_BASE + u16::from(a & 15) * 5,
                    0x33 => {
                        let range = self.data_range(3)?;
                        self.memory[range].copy_from_slice(&[a / 100, (a / 10) % 10, a % 10]);
                    }
                    0x55 => {
                        let count = x + 1;
                        let range = self.data_range(count)?;
                        let advanced = self.i + count as u16;
                        self.memory[range].copy_from_slice(&self.v[..count]);
                        self.i = advanced;
                    }
                    0x65 => {
                        let count = x + 1;
                        let range = self.data_range(count)?;
                        let advanced = self.i + count as u16;
                        self.v[..count].copy_from_slice(&self.memory[range]);
                        self.i = advanced;
                    }
                    _ => return Err(Fault::UnsupportedOpcode(op)),
                }
            }
            _ => return Err(Fault::UnsupportedOpcode(op)),
        }

        // Validate all destinations before committing any instruction effects.
        Self::check_pc(next)?;
        if let Some(address) = push {
            self.stack[self.sp] = address;
            self.sp += 1;
        }
        if pop {
            self.sp -= 1;
            self.stack[self.sp] = 0;
        }
        if let Some(value) = register {
            self.v[x] = value;
        }
        if let Some(value) = flag {
            self.v[15] = value;
        }
        self.key_wait = None;
        self.pc = next;
        Ok(StepOutcome::Retired)
    }
}

impl Default for Machine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine(op: u16) -> Machine {
        let mut m = Machine::new();
        m.load(&op.to_be_bytes()).unwrap();
        m
    }

    #[test]
    fn boot_byte_is_guest_readable_and_reset_by_normal_load() {
        let rom = [0xa1, 0xff, 0xf0, 0x65, 0x12, 0x04];
        let mut m = Machine::new();
        m.load_with_boot_byte(&rom, 1).unwrap();
        m.step().unwrap();
        m.step().unwrap();
        assert_eq!(m.v[0], 1);
        assert_eq!(m.i, ENTRY);

        m.load(&rom).unwrap();
        m.step().unwrap();
        m.step().unwrap();
        assert_eq!(m.v[0], 0);
    }

    #[test]
    fn oversized_boot_load_preserves_machine_state() {
        let mut m = Machine::new();
        m.load_with_boot_byte(&[0x60, 0x2a], 1).unwrap();
        m.step().unwrap();
        let oversized = [0; MEMORY_SIZE - ENTRY as usize + 1];
        assert_eq!(
            m.load_with_boot_byte(&oversized, 9),
            Err(Fault::MemoryBounds)
        );
        assert_eq!(m.memory[ENTRY as usize - 1], 1);
        assert_eq!(m.v[0], 42);
        assert_eq!(m.pc, ENTRY + 2);
    }

    #[test]
    fn load_add_wrap_jump() {
        let mut m = Machine::new();
        m.load(&[0x60, 0xff, 0x70, 0x02, 0x12, 0x00]).unwrap();
        m.step().unwrap();
        m.step().unwrap();
        assert_eq!(m.v[0], 1);
        m.step().unwrap();
        assert_eq!(m.pc, 0x200);
    }

    #[test]
    fn arithmetic_vectors() {
        for (op, a, b, result, flag) in [
            (0x8120, 5, 3, 3, 9),
            (0x8121, 5, 3, 7, 0),
            (0x8122, 5, 3, 1, 0),
            (0x8123, 5, 3, 6, 0),
            (0x8124, 255, 2, 1, 1),
            (0x8124, 1, 2, 3, 0),
            (0x8125, 3, 5, 254, 0),
            (0x8125, 7, 7, 0, 1),
            (0x8126, 128, 3, 1, 1),
            (0x8127, 5, 3, 254, 0),
            (0x8127, 3, 5, 2, 1),
            (0x8127, 7, 7, 0, 1),
            (0x812e, 1, 128, 0, 1),
            (0x812e, 128, 3, 6, 0),
        ] {
            let mut m = machine(op);
            m.v[1] = a;
            m.v[2] = b;
            m.v[15] = 9;
            m.step().unwrap();
            assert_eq!((m.v[1], m.v[15]), (result, flag), "{op:04x}");
        }
    }

    #[test]
    fn flag_alias_reads_original_operands() {
        let mut m = machine(0x81f4);
        m.v[1] = 255;
        m.v[15] = 2;
        m.step().unwrap();
        assert_eq!((m.v[1], m.v[15]), (1, 1));

        let mut m = machine(0x8f14);
        m.v[15] = 2;
        m.v[1] = 3;
        m.step().unwrap();
        assert_eq!(m.v[15], 0);

        let mut m = machine(0x8ff6);
        m.v[15] = 3;
        m.step().unwrap();
        assert_eq!(m.v[15], 1);
    }

    #[test]
    fn immediate_add_does_not_separately_write_flag() {
        let mut m = machine(0x71ff);
        m.v[1] = 2;
        m.v[15] = 7;
        m.step().unwrap();
        assert_eq!((m.v[1], m.v[15]), (1, 7));
        let mut m = machine(0x7fff);
        m.v[15] = 2;
        m.step().unwrap();
        assert_eq!(m.v[15], 1);
    }

    #[test]
    fn skip_taken_and_not_taken() {
        for (op, a, b, expected) in [
            (0x3107, 7, 0, 0x204),
            (0x3107, 6, 0, 0x202),
            (0x4107, 6, 0, 0x204),
            (0x4107, 7, 0, 0x202),
            (0x5120, 7, 7, 0x204),
            (0x5120, 7, 6, 0x202),
            (0x9120, 7, 6, 0x204),
            (0x9120, 7, 7, 0x202),
        ] {
            let mut m = machine(op);
            m.v[1] = a;
            m.v[2] = b;
            m.step().unwrap();
            assert_eq!(m.pc, expected, "{op:04x}");
        }
    }

    #[test]
    fn offset_jump_uses_v0() {
        let mut m = machine(0xb210);
        m.v[0] = 4;
        m.v[2] = 8;
        m.step().unwrap();
        assert_eq!(m.pc, 0x214);
    }

    #[test]
    fn nested_calls_and_returns() {
        let mut m = Machine::new();
        m.load(&[0x22, 0x04, 0x12, 0x02, 0x22, 0x08, 0x00, 0xee, 0x00, 0xee])
            .unwrap();
        for pc in [0x204, 0x208, 0x206, 0x202] {
            m.step().unwrap();
            assert_eq!(m.pc, pc);
        }
        assert_eq!(m.sp, 0);
    }

    #[test]
    fn stack_bounds_are_atomic() {
        let mut m = machine(0x2200);
        for _ in 0..STACK_DEPTH {
            m.step().unwrap();
        }
        let stack = m.stack;
        assert_eq!(m.step(), Err(Fault::StackOverflow));
        assert_eq!((m.pc, m.sp, m.stack), (0x200, STACK_DEPTH, stack));

        let mut m = machine(0x00ee);
        assert_eq!(m.step(), Err(Fault::StackUnderflow));
        assert_eq!((m.pc, m.sp), (0x200, 0));
    }

    #[test]
    fn invalid_destinations_are_atomic() {
        for op in [0x1fff, 0x2fff, 0xbfff] {
            let mut m = machine(op);
            assert_eq!(m.step(), Err(Fault::MemoryBounds));
            assert_eq!((m.pc, m.sp, m.v), (0x200, 0, [0; 16]));
        }
        let mut m = Machine::new();
        m.pc = 4094;
        m.memory[4094..].copy_from_slice(&[0x61, 0xff]);
        assert_eq!(m.step(), Err(Fault::MemoryBounds));
        assert_eq!((m.pc, m.v[1]), (4094, 0));
        m.memory[4094..].copy_from_slice(&[0x12, 0x00]);
        m.step().unwrap();
        assert_eq!(m.pc, ENTRY);
    }

    #[test]
    fn invalid_skip_and_return_address_are_atomic() {
        let mut m = Machine::new();
        m.pc = 4092;
        m.memory[4092..4094].copy_from_slice(&[0x30, 0x00]);
        assert_eq!(m.step(), Err(Fault::MemoryBounds));
        assert_eq!(m.pc, 4092);
        m.pc = 4094;
        m.memory[4094..].copy_from_slice(&[0x22, 0x00]);
        assert_eq!(m.step(), Err(Fault::MemoryBounds));
        assert_eq!((m.pc, m.sp), (4094, 0));
    }

    #[test]
    fn unsupported_preserves_state() {
        for op in [0, 0x5121, 0x9121, 0x8128, 0xd120] {
            let mut m = machine(op);
            m.v[1] = 42;
            assert_eq!(m.step(), Err(Fault::UnsupportedOpcode(op)));
            assert_eq!((m.pc, m.v[1], m.sp), (0x200, 42, 0));
        }
    }

    #[test]
    fn oversized_rom_rejected_without_reset() {
        let mut m = machine(0x6101);
        m.step().unwrap();
        assert_eq!(m.load(&[0; 3585]), Err(Fault::MemoryBounds));
        assert_eq!((m.pc, m.v[1]), (0x202, 1));
    }

    #[test]
    fn index_load_add_and_overflow() {
        let mut m = Machine::new();
        m.load(&[0xaf, 0xff, 0x61, 0xff, 0xf1, 0x1e]).unwrap();
        m.v[15] = 9;
        for _ in 0..3 {
            m.step().unwrap();
        }
        assert_eq!((m.i, m.v[15]), (0x10fe, 9));

        let mut m = machine(0xf11e);
        m.i = u16::MAX;
        m.v[1] = 1;
        assert_eq!(m.step(), Err(Fault::IndexOverflow));
        assert_eq!((m.pc, m.i, m.v[1]), (ENTRY, u16::MAX, 1));
    }

    #[test]
    fn bcd_vectors() {
        for (value, digits) in [(0, [0, 0, 0]), (9, [0, 0, 9]), (255, [2, 5, 5])] {
            let mut m = machine(0xf133);
            m.i = 4093;
            m.v[1] = value;
            m.step().unwrap();
            assert_eq!(m.memory[4093..], digits);
            assert_eq!(m.i, 4093);
        }
    }

    #[test]
    fn inclusive_transfer_round_trip() {
        let mut m = Machine::new();
        m.load(&[0xff, 0x55, 0xaf, 0xf0, 0xff, 0x65]).unwrap();
        m.i = 4080;
        let registers = core::array::from_fn(|index| index as u8);
        m.v = registers;
        m.step().unwrap();
        assert_eq!(m.i, 4096);
        assert_eq!(m.memory[4080..], registers);
        m.v = [0; 16];
        m.step().unwrap();
        m.step().unwrap();
        assert_eq!((m.v, m.i), (registers, 4096));
    }

    #[test]
    fn single_register_transfer_preserves_others() {
        let mut m = machine(0xf065);
        m.i = 4095;
        m.memory[4095] = 7;
        m.v = [9; 16];
        m.step().unwrap();
        assert_eq!(m.i, 4096);
        assert_eq!(m.v[0], 7);
        assert_eq!(m.v[1..], [9; 15]);
    }

    #[test]
    fn memory_faults_are_atomic() {
        for op in [0xf133, 0xf155, 0xf165] {
            let mut m = machine(op);
            m.i = 4095;
            m.v = [42; 16];
            let memory = m.memory;
            assert_eq!(m.step(), Err(Fault::MemoryBounds));
            assert_eq!((m.pc, m.i, m.v), (ENTRY, 4095, [42; 16]));
            assert_eq!(m.memory, memory);
        }
    }

    #[test]
    fn data_and_timer_fault_on_invalid_next_pc() {
        for op in [0xa123_u16, 0xf115, 0xf118, 0xf11e, 0xf133, 0xf155, 0xf165] {
            let mut m = Machine::new();
            m.pc = 4094;
            m.i = 0x300;
            m.v = [42; 16];
            m.memory[4094..].copy_from_slice(&op.to_be_bytes());
            let memory = m.memory;
            assert_eq!(m.step(), Err(Fault::MemoryBounds));
            assert_eq!((m.pc, m.i, m.v), (4094, 0x300, [42; 16]));
            assert_eq!((m.delay_timer(), m.sound_timer()), (0, 0));
            assert_eq!(m.memory, memory);
        }
    }

    #[test]
    fn virtual_timers_are_independent_of_instruction_count() {
        let mut m = Machine::new();
        m.load(&[0x61, 3, 0xf1, 0x15, 0xf1, 0x18, 0xf2, 0x07, 0x12, 0x06])
            .unwrap();
        for _ in 0..3 {
            m.step().unwrap();
        }
        for _ in 0..20 {
            m.step().unwrap();
        }
        assert_eq!((m.delay_timer(), m.sound_timer(), m.v[2]), (3, 3, 3));
        m.tick();
        m.step().unwrap();
        assert_eq!((m.delay_timer(), m.sound_timer(), m.v[2]), (2, 2, 2));
        for _ in 0..5 {
            m.tick();
        }
        assert_eq!((m.delay_timer(), m.sound_timer()), (0, 0));
    }

    #[test]
    fn load_resets_index_and_timers() {
        let mut m = machine(0x1200);
        m.i = 0x300;
        m.delay = 4;
        m.sound = 5;
        m.load(&[0x12, 0x00]).unwrap();
        assert_eq!((m.i, m.delay_timer(), m.sound_timer()), (0, 0, 0));
    }

    #[test]
    fn font_lookup_and_reset() {
        let mut m = machine(0xf129);
        for digit in 0..16_u8 {
            m.pc = ENTRY;
            m.v[1] = digit | 0xf0;
            m.step().unwrap();
            let start = usize::from(FONT_BASE) + usize::from(digit) * 5;
            assert_eq!(usize::from(m.i), start);
            assert_eq!(m.memory[start..start + 5], FONT[usize::from(digit)]);
        }
        m.memory[usize::from(FONT_BASE)] = 0;
        m.load(&[0x12, 0x00]).unwrap();
        assert_eq!(m.memory[usize::from(FONT_BASE)], FONT[0][0]);
    }

    #[test]
    fn draw_wait_and_xor_collision() {
        let mut m = Machine::new();
        m.load(&[0xd1, 0x21, 0xd1, 0x21]).unwrap();
        m.i = 0x300;
        m.memory[0x300] = 0xa0;
        m.v[1] = 3;
        m.v[2] = 4;
        m.v[15] = 9;
        assert_eq!(m.step(), Ok(StepOutcome::BlockedOnVblank));
        assert_eq!((m.pc, m.v[15]), (ENTRY, 9));
        assert_eq!(*m.framebuffer(), [0; DISPLAY_HEIGHT]);
        m.tick();
        assert_eq!(m.step(), Ok(StepOutcome::Retired));
        assert_eq!(m.framebuffer()[4], (1 << 3) | (1 << 5));
        assert_eq!(m.v[15], 0);
        assert_eq!(m.step(), Ok(StepOutcome::BlockedOnVblank));
        m.tick();
        assert_eq!(m.step(), Ok(StepOutcome::Retired));
        assert_eq!(m.v[15], 1);
        assert_eq!(*m.framebuffer(), [0; DISPLAY_HEIGHT]);
    }

    #[test]
    fn wrapped_origin_clips_right_and_bottom() {
        let mut m = machine(0xd122);
        m.v[1] = 127;
        m.v[2] = 63;
        m.i = 0x300;
        m.memory[0x300..0x302].copy_from_slice(&[0xff, 0xff]);
        m.tick();
        m.step().unwrap();
        assert_eq!(m.framebuffer()[31], 1_u64 << 63);
        assert_eq!(m.framebuffer()[..31], [0; 31]);
        assert_eq!(m.v[15], 0);
    }

    #[test]
    fn draw_alias_uses_original_flag_as_coordinate() {
        let mut m = machine(0xdf21);
        m.v[15] = 7;
        m.v[2] = 2;
        m.i = 0x300;
        m.memory[0x300] = 0x80;
        m.tick();
        m.step().unwrap();
        assert_eq!(m.framebuffer()[2], 1 << 7);
        assert_eq!(m.v[15], 0);
    }

    #[test]
    fn draw_fault_preserves_state_and_permission() {
        let mut m = machine(0xd122);
        m.i = 4095;
        m.v[15] = 7;
        m.tick();
        assert_eq!(m.step(), Err(Fault::MemoryBounds));
        assert_eq!((m.pc, m.v[15]), (ENTRY, 7));
        assert_eq!(*m.framebuffer(), [0; DISPLAY_HEIGHT]);
        assert!(m.draw_ready);
        m.i = 4094;
        m.memory[4094..].copy_from_slice(&[0x80, 0x80]);
        assert_eq!(m.step(), Ok(StepOutcome::Retired));
    }

    #[test]
    fn invalid_display_destination_is_atomic() {
        for op in [0x00e0_u16, 0xd121, 0xf129] {
            let mut m = Machine::new();
            m.pc = 4094;
            m.memory[4094..].copy_from_slice(&op.to_be_bytes());
            m.framebuffer[0] = 1;
            m.i = 0x300;
            m.v[15] = 8;
            m.tick();
            assert_eq!(m.step(), Err(Fault::MemoryBounds));
            assert_eq!((m.pc, m.i, m.v[15]), (4094, 0x300, 8));
            assert_eq!(m.framebuffer()[0], 1);
            assert!(m.draw_ready);
        }
    }

    #[test]
    fn clear_does_not_consume_vblank_or_change_flag() {
        let mut m = machine(0x00e0);
        m.framebuffer.fill(u64::MAX);
        m.v[15] = 1;
        m.tick();
        assert_eq!(m.step(), Ok(StepOutcome::Retired));
        assert_eq!(*m.framebuffer(), [0; DISPLAY_HEIGHT]);
        assert_eq!(m.v[15], 1);
        assert!(m.draw_ready);
    }

    #[test]
    fn ticks_coalesce_and_load_clears_display_state() {
        let mut m = Machine::new();
        m.load(&[0xd1, 0x21, 0xd1, 0x21]).unwrap();
        m.i = 0x300;
        m.memory[0x300] = 0x80;
        m.tick();
        m.tick();
        m.step().unwrap();
        assert_eq!(m.step(), Ok(StepOutcome::BlockedOnVblank));
        m.load(&[0xd1, 0x21]).unwrap();
        assert_eq!(*m.framebuffer(), [0; DISPLAY_HEIGHT]);
        assert_eq!(m.step(), Ok(StepOutcome::BlockedOnVblank));
    }

    #[test]
    fn keypad_skip_vectors() {
        for (op, pressed, expected) in [
            (0xe19e, true, 0x204),
            (0xe19e, false, 0x202),
            (0xe1a1, true, 0x202),
            (0xe1a1, false, 0x204),
        ] {
            let mut m = machine(op);
            m.v[1] = 0xfa;
            m.set_key(10, pressed).unwrap();
            assert_eq!(m.step(), Ok(StepOutcome::Retired));
            assert_eq!(m.pc, expected);
        }
        let mut m = machine(0xe19f);
        assert_eq!(m.step(), Err(Fault::UnsupportedOpcode(0xe19f)));
    }

    #[test]
    fn wait_requires_press_and_release() {
        let mut m = machine(0xf10a);
        m.v[1] = 99;
        m.delay = 3;
        m.sound = 2;
        assert_eq!(m.step(), Ok(StepOutcome::BlockedOnKey));
        m.set_key(5, true).unwrap();
        assert_eq!(m.step(), Ok(StepOutcome::BlockedOnKey));
        m.tick();
        assert_eq!((m.delay_timer(), m.sound_timer()), (2, 1));
        assert_eq!((m.pc, m.v[1]), (ENTRY, 99));
        m.set_key(5, false).unwrap();
        assert_eq!(m.step(), Ok(StepOutcome::Retired));
        assert_eq!((m.pc, m.v[1], m.key_wait), (0x202, 5, None));
    }

    #[test]
    fn wait_captures_edges_between_steps() {
        let mut m = machine(0xff0a);
        assert_eq!(m.step(), Ok(StepOutcome::BlockedOnKey));
        m.set_key(8, true).unwrap();
        m.set_key(8, false).unwrap();
        m.set_key(2, true).unwrap();
        m.set_key(2, false).unwrap();
        assert_eq!(m.step(), Ok(StepOutcome::Retired));
        assert_eq!(m.v[15], 8);
    }

    #[test]
    fn wait_ignores_preheld_and_other_releases() {
        let mut m = machine(0xf00a);
        m.set_key(3, true).unwrap();
        assert_eq!(m.step(), Ok(StepOutcome::BlockedOnKey));
        m.set_key(3, true).unwrap();
        m.set_key(3, false).unwrap();
        assert_eq!(m.step(), Ok(StepOutcome::BlockedOnKey));
        m.set_key(4, true).unwrap();
        m.set_key(6, true).unwrap();
        m.set_key(6, false).unwrap();
        assert_eq!(m.step(), Ok(StepOutcome::BlockedOnKey));
        m.set_key(4, false).unwrap();
        assert_eq!(m.step(), Ok(StepOutcome::Retired));
        assert_eq!(m.v[0], 4);
    }

    #[test]
    fn invalid_key_and_load_reset() {
        let mut m = machine(0xf00a);
        m.step().unwrap();
        m.set_key(15, true).unwrap();
        let wait = m.key_wait;
        assert_eq!(m.set_key(16, false), Err(Fault::InvalidKey(16)));
        assert_eq!(m.keys, 1 << 15);
        assert_eq!(m.key_wait, wait);
        m.load(&[0xf0, 0x0a]).unwrap();
        assert_eq!((m.keys, m.key_wait), (0, None));
        assert_eq!(m.step(), Ok(StepOutcome::BlockedOnKey));
    }

    #[test]
    fn random_instruction_requires_explicit_byte() {
        let mut m = machine(0xc10f);
        m.v[1] = 99;
        m.v[15] = 7;
        assert_eq!(m.step(), Ok(StepOutcome::BlockedOnRandom));
        assert_eq!((m.pc, m.v[1]), (ENTRY, 99));
        assert_eq!(m.step_with_random(0xab), Ok(StepOutcome::Retired));
        assert_eq!((m.pc, m.v[1], m.v[15]), (0x202, 0x0b, 7));
        let mut m = machine(0xcf00);
        assert_eq!(m.step_with_random(255), Ok(StepOutcome::Retired));
        assert_eq!(m.v[15], 0);
    }

    #[test]
    fn random_byte_does_not_change_other_instructions() {
        let mut m = Machine::new();
        m.load(&[0x61, 0x42, 0xc1, 0xff]).unwrap();
        assert_eq!(m.step_with_random(0xaa), Ok(StepOutcome::Retired));
        assert_eq!(m.v[1], 0x42);
        assert_eq!(m.step(), Ok(StepOutcome::BlockedOnRandom));
        assert_eq!(m.step_with_random(0x55), Ok(StepOutcome::Retired));
        assert_eq!(m.v[1], 0x55);
    }

    #[test]
    fn invalid_wait_random_and_skip_destinations_are_atomic() {
        for op in [0xf10a_u16, 0xc1ff, 0xe1a1] {
            let mut m = Machine::new();
            m.pc = 4094;
            m.memory[4094..].copy_from_slice(&op.to_be_bytes());
            m.v[1] = 7;
            assert_eq!(m.step(), Err(Fault::MemoryBounds));
            assert_eq!((m.pc, m.v[1], m.key_wait), (4094, 7, None));
        }
    }

    #[test]
    fn consecutive_waits_require_separate_events() {
        let mut m = Machine::new();
        m.load(&[0xf0, 0x0a, 0xf1, 0x0a]).unwrap();
        assert_eq!(m.step(), Ok(StepOutcome::BlockedOnKey));
        m.set_key(3, true).unwrap();
        m.set_key(3, false).unwrap();
        assert_eq!(m.step(), Ok(StepOutcome::Retired));
        assert_eq!(m.step(), Ok(StepOutcome::BlockedOnKey));
        m.set_key(7, true).unwrap();
        m.set_key(7, false).unwrap();
        assert_eq!(m.step(), Ok(StepOutcome::Retired));
        assert_eq!((m.v[0], m.v[1]), (3, 7));
    }

    fn assert_same_state(a: &Machine, b: &Machine) {
        assert_eq!(a.memory, b.memory);
        assert_eq!(a.v, b.v);
        assert_eq!((a.pc, a.i, a.delay, a.sound), (b.pc, b.i, b.delay, b.sound));
        assert_eq!(a.framebuffer, b.framebuffer);
        assert_eq!(a.draw_ready, b.draw_ready);
        assert_eq!(a.keys, b.keys);
        assert_eq!(a.key_wait, b.key_wait);
        assert_eq!((a.stack, a.sp), (b.stack, b.sp));
    }

    #[test]
    fn replay_matches_full_state_and_expected_results() {
        #[rustfmt::skip]
        let program = [
            0x60, 0x03, 0xf0, 0x15, 0xf0, 0x18, 0xf1, 0x0a,
            0xc2, 0x0f, 0xf1, 0x29, 0xd2, 0x05, 0x22, 0x18,
            0xa3, 0x00, 0xf3, 0x55, 0x12, 0x14, 0x00, 0x00,
            0x73, 0x01, 0x00, 0xee,
        ];
        let mut a = Machine::new();
        let mut b = Machine::new();
        a.load(&program).unwrap();
        b.load(&program).unwrap();
        assert_same_state(&a, &b);

        for expected in [
            StepOutcome::Retired,
            StepOutcome::Retired,
            StepOutcome::Retired,
            StepOutcome::BlockedOnKey,
        ] {
            let actual = a.step();
            assert_eq!(actual, b.step());
            assert_eq!(actual, Ok(expected));
            assert_same_state(&a, &b);
        }
        for pressed in [true, false] {
            a.set_key(5, pressed).unwrap();
            b.set_key(5, pressed).unwrap();
            assert_same_state(&a, &b);
        }
        assert_eq!(a.step(), Ok(StepOutcome::Retired));
        assert_eq!(b.step(), Ok(StepOutcome::Retired));
        assert_same_state(&a, &b);
        assert_eq!(a.step(), Ok(StepOutcome::BlockedOnRandom));
        assert_eq!(b.step(), Ok(StepOutcome::BlockedOnRandom));
        assert_same_state(&a, &b);
        assert_eq!(a.step_with_random(0xab), Ok(StepOutcome::Retired));
        assert_eq!(b.step_with_random(0xab), Ok(StepOutcome::Retired));
        assert_same_state(&a, &b);
        assert_eq!(a.step(), Ok(StepOutcome::Retired));
        assert_eq!(b.step(), Ok(StepOutcome::Retired));
        assert_same_state(&a, &b);
        assert_eq!(a.step(), Ok(StepOutcome::BlockedOnVblank));
        assert_eq!(b.step(), Ok(StepOutcome::BlockedOnVblank));
        assert_same_state(&a, &b);
        a.tick();
        b.tick();
        assert_same_state(&a, &b);

        for _ in 0..6 {
            assert_eq!(a.step(), Ok(StepOutcome::Retired));
            assert_eq!(b.step(), Ok(StepOutcome::Retired));
            assert_same_state(&a, &b);
        }
        assert_eq!((a.pc, a.i, a.sp), (0x214, 0x304, 0));
        assert_eq!(&a.memory[0x300..0x304], &[3, 5, 11, 1]);
        assert_eq!((a.delay, a.sound), (2, 2));
        assert_eq!(a.v[15], 0);
        let mut expected_frame = [0; DISPLAY_HEIGHT];
        for (row, bits) in [15_u64, 1, 15, 8, 15].into_iter().enumerate() {
            expected_frame[3 + row] = bits << 11;
        }
        assert_eq!(a.framebuffer, expected_frame);
    }

    #[test]
    fn faults_preserve_entire_machine_state() {
        for op in [0x1fff, 0x2fff, 0x00ee, 0x5121, 0x8128, 0xf133, 0xd122] {
            let mut a = machine(op);
            let mut b = machine(op);
            for m in [&mut a, &mut b] {
                m.i = 4095;
                m.v = [42; 16];
                m.tick();
                m.set_key(7, true).unwrap();
            }
            assert!(a.step().is_err(), "{op:04x}");
            assert_same_state(&a, &b);
        }
    }

    #[test]
    fn invalid_fetch_rejected() {
        let mut m = Machine::new();
        for pc in [4095, u16::MAX] {
            m.pc = pc;
            assert_eq!(m.step(), Err(Fault::MemoryBounds));
        }
    }
}
