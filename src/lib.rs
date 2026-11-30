#![no_std]
//! Portable CHIP-8 arithmetic, control flow, memory, and virtual timers.

const MEMORY_SIZE: usize = 4096;
const ENTRY: u16 = 0x200;
const STACK_DEPTH: usize = 12;

#[derive(Debug, PartialEq, Eq)]
pub enum Fault {
    MemoryBounds,
    UnsupportedOpcode(u16),
    StackOverflow,
    StackUnderflow,
    IndexOverflow,
}

pub struct Machine {
    memory: [u8; MEMORY_SIZE],
    pub v: [u8; 16],
    pub pc: u16,
    pub i: u16,
    delay: u8,
    sound: u8,
    stack: [u16; STACK_DEPTH],
    sp: usize,
}

impl Machine {
    pub fn new() -> Self {
        Self {
            memory: [0; MEMORY_SIZE],
            v: [0; 16],
            pc: ENTRY,
            i: 0,
            delay: 0,
            sound: 0,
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

    /// Advance one externally supplied virtual 60 Hz tick.
    pub fn tick(&mut self) {
        self.delay = self.delay.saturating_sub(1);
        self.sound = self.sound.saturating_sub(1);
    }

    pub fn delay_timer(&self) -> u8 {
        self.delay
    }

    pub fn sound_timer(&self) -> u8 {
        self.sound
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

    pub fn step(&mut self) -> Result<(), Fault> {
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
            0xf => {
                // Validate the next instruction address before any data or timer write.
                Self::check_pc(next)?;
                match nn {
                    0x07 => register = Some(self.delay),
                    0x15 => self.delay = a,
                    0x18 => self.sound = a,
                    0x1e => {
                        self.i = self
                            .i
                            .checked_add(u16::from(a))
                            .ok_or(Fault::IndexOverflow)?;
                    }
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
        self.pc = next;
        Ok(())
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
        for op in [0, 0x5121, 0x9121, 0x8128, 0x00e0] {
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
    fn invalid_fetch_rejected() {
        let mut m = Machine::new();
        for pc in [4095, u16::MAX] {
            m.pc = pc;
            assert_eq!(m.step(), Err(Fault::MemoryBounds));
        }
    }
}
