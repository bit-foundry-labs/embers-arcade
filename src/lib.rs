#![no_std]
//! Initial CHIP-8 instruction subset; not yet a complete interpreter.

#[derive(Debug, PartialEq, Eq)]
pub enum Fault {
    MemoryBounds,
    UnsupportedOpcode(u16),
}

pub struct Machine {
    memory: [u8; 4096],
    pub v: [u8; 16],
    pub pc: u16,
}

impl Machine {
    pub fn new() -> Self {
        Self {
            memory: [0; 4096],
            v: [0; 16],
            pc: 0x200,
        }
    }

    pub fn load(&mut self, rom: &[u8]) -> Result<(), Fault> {
        if rom.len() > 4096 - 0x200 {
            return Err(Fault::MemoryBounds);
        }
        *self = Self::new();
        self.memory[0x200..0x200 + rom.len()].copy_from_slice(rom);
        Ok(())
    }

    pub fn step(&mut self) -> Result<(), Fault> {
        let p = self.pc as usize;
        let bytes = self.memory.get(p..p + 2).ok_or(Fault::MemoryBounds)?;
        let op = u16::from_be_bytes([bytes[0], bytes[1]]);
        let x = ((op >> 8) & 15) as usize;
        let nn = op as u8;
        let next = match op >> 12 {
            1 => op & 0xfff,
            6 => {
                self.v[x] = nn;
                self.pc + 2
            }
            7 => {
                self.v[x] = self.v[x].wrapping_add(nn);
                self.pc + 2
            }
            _ => return Err(Fault::UnsupportedOpcode(op)),
        };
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
    fn unsupported_preserves_pc() {
        let mut m = Machine::new();
        assert_eq!(m.step(), Err(Fault::UnsupportedOpcode(0)));
        assert_eq!(m.pc, 0x200);
    }

    #[test]
    fn oversized_rom_rejected() {
        let mut m = Machine::new();
        assert_eq!(m.load(&[0; 3585]), Err(Fault::MemoryBounds));
    }

    #[test]
    fn invalid_fetch_rejected() {
        let mut m = Machine::new();
        m.pc = 4095;
        assert_eq!(m.step(), Err(Fault::MemoryBounds));
    }
}
