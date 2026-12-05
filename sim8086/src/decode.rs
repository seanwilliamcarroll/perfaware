//! Turns bytes into `Instruction`s.
//!
//! `decode` reads the first byte and `match`es it against opcode ranges. Each arm calls a
//! small helper for one *encoding format* (e.g. "ModRM with register", "immediate to r/m").
//! Many mnemonics share a format, and lookup tables (`ALU`, `JCC`, `LOOP`) pick the operation.

use std::fmt;

use crate::instruction::{Disp, EaBase, Instruction, Mem, Op, Operand, Register, Width};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    /// The program ended in the middle of an instruction. `at` is the missing byte's offset.
    UnexpectedEof { at: usize },
    /// We don't (yet) know how to decode this first byte.
    UnknownOpcode { byte: u8, at: usize },
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DecodeError::UnexpectedEof { at } => {
                write!(f, "unexpected end of program at offset {at}")
            }
            DecodeError::UnknownOpcode { byte, at } => {
                write!(f, "unknown opcode {byte:#04X} ({byte:08b}) at offset {at}")
            }
        }
    }
}

impl std::error::Error for DecodeError {}

type Result<T> = std::result::Result<T, DecodeError>;

/// A cursor over the program bytes. Helpers read fields in order and never do offset
/// arithmetic themselves, so there's no "which byte does `position` point at?" question.
struct Reader<'a> {
    bytes: &'a [u8],
    start: usize,
    pos: usize,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8], start: usize) -> Self {
        Self {
            bytes,
            start,
            pos: start,
        }
    }

    fn u8(&mut self) -> Result<u8> {
        let byte = *self
            .bytes
            .get(self.pos)
            .ok_or(DecodeError::UnexpectedEof { at: self.pos })?;
        self.pos += 1;
        Ok(byte)
    }

    fn i8(&mut self) -> Result<i8> {
        Ok(self.u8()? as i8)
    }

    /// Little-endian: low byte first.
    fn u16(&mut self) -> Result<u16> {
        let lo = self.u8()?;
        let hi = self.u8()?;
        Ok(u16::from_le_bytes([lo, hi]))
    }

    fn i16(&mut self) -> Result<i16> {
        Ok(self.u16()? as i16)
    }

    /// Bytes consumed so far: the instruction's size once decoding is done.
    fn len(&self) -> usize {
        self.pos - self.start
    }
}

/// Indexed by bits 5..3 of opcodes 0x00..=0x3F, and by the `reg` field of 0x80..=0x83.
/// Same order in both places, which is why one table serves both.
const ALU: [Op; 8] = [
    Op::Add,
    Op::Or,
    Op::Adc,
    Op::Sbb,
    Op::And,
    Op::Sub,
    Op::Xor,
    Op::Cmp,
];

/// Indexed by the low nibble of 0x70..=0x7F.
const JCC: [Op; 16] = [
    Op::Jo,
    Op::Jno,
    Op::Jb,
    Op::Jnb,
    Op::Je,
    Op::Jne,
    Op::Jbe,
    Op::Ja,
    Op::Js,
    Op::Jns,
    Op::Jp,
    Op::Jnp,
    Op::Jl,
    Op::Jnl,
    Op::Jle,
    Op::Jg,
];

/// Indexed by the low 2 bits of 0xE0..=0xE3.
const LOOP: [Op; 4] = [Op::Loopnz, Op::Loopz, Op::Loop, Op::Jcxz];

/// Decode the instruction that starts at `address`.
pub fn decode(bytes: &[u8], address: usize) -> Result<Instruction> {
    let mut r = Reader::new(bytes, address);
    let b0 = r.u8()?;
    let wide = b0 & 1 == 1;

    let mut inst = match b0 {
        // ALU ops: bits 2..0 are 0-3 for "reg <-> r/m" and 4-5 for "immediate to accumulator".
        0x00..=0x3F if b0 & 0b111 < 4 => modrm_reg(&mut r, b0, ALU[alu_index(b0)])?,
        0x00..=0x3F if b0 & 0b111 < 6 => imm_to_acc(&mut r, wide, ALU[alu_index(b0)])?,

        0x70..=0x7F => jump(&mut r, JCC[(b0 & 0xF) as usize])?,

        // Immediate to r/m; the `reg` field picks the ALU op. Bit 1 is S (sign-extend imm8).
        0x80..=0x83 => {
            let m = ModRm::read(&mut r)?;
            imm_to_rm(&mut r, &m, wide, b0 & 0b10 != 0, ALU[m.reg as usize])?
        }

        0x88..=0x8B => modrm_reg(&mut r, b0, Op::Mov)?,

        // Memory <-> accumulator. Bit 1 is the direction, opposite to the usual D bit:
        // A0/A1 load the accumulator, A2/A3 store it.
        0xA0..=0xA3 => {
            let acc = Operand::Reg(Register::accumulator(wide));
            let mem = Operand::Mem(Mem {
                base: None,
                disp: Disp::D16(r.i16()?),
            });
            let operands = if b0 & 0b10 == 0 {
                [acc, mem]
            } else {
                [mem, acc]
            };
            Instruction::new(Op::Mov, operands, Width::from_w(wide))
        }

        // Immediate to register: W is bit 3, the register is bits 2..0.
        0xB0..=0xBF => {
            let wide = b0 & 0b1000 != 0;
            let reg = Operand::Reg(Register::gp(wide, b0));
            let data = Operand::Imm(imm(&mut r, wide, false)?);
            Instruction::new(Op::Mov, [reg, data], Width::from_w(wide))
        }

        // Immediate to r/m. No S bit here: bit 1 is just part of the opcode.
        0xC6 | 0xC7 => {
            let m = ModRm::read(&mut r)?;
            imm_to_rm(&mut r, &m, wide, false, Op::Mov)?
        }

        0xE0..=0xE3 => jump(&mut r, LOOP[(b0 & 0b11) as usize])?,

        _ => {
            return Err(DecodeError::UnknownOpcode {
                byte: b0,
                at: address,
            });
        }
    };

    inst.address = address;
    inst.size = r.len();
    Ok(inst)
}

fn alu_index(b0: u8) -> usize {
    ((b0 >> 3) & 0b111) as usize
}

/// The second byte of most instructions: `mod` (2 bits) `reg` (3 bits) `rm` (3 bits).
struct ModRm {
    mode: u8,
    reg: u8,
    rm: u8,
}

impl ModRm {
    fn read(r: &mut Reader) -> Result<Self> {
        let byte = r.u8()?;
        Ok(Self {
            mode: byte >> 6,
            reg: (byte >> 3) & 0b111,
            rm: byte & 0b111,
        })
    }

    /// The operand selected by `mod` and `rm`. Reads any displacement bytes that follow.
    fn rm_operand(&self, r: &mut Reader, wide: bool) -> Result<Operand> {
        let mem = |base, disp| Operand::Mem(Mem { base, disp });
        let base = Some(EaBase::from_rm(self.rm));
        Ok(match (self.mode, self.rm) {
            (0b11, rm) => Operand::Reg(Register::gp(wide, rm)),
            // mod=00 rm=110 would be [bp], but that slot is taken by "direct address".
            (0b00, 0b110) => mem(None, Disp::D16(r.i16()?)),
            (0b00, _) => mem(base, Disp::None),
            (0b01, _) => mem(base, Disp::D8(r.i8()?)),
            _ => mem(base, Disp::D16(r.i16()?)),
        })
    }
}

/// Immediate data. Usually W decides the size, but with `sign_extend` (the S bit) a word
/// operation carries only one byte, which is sign-extended to 16 bits.
fn imm(r: &mut Reader, wide: bool, sign_extend: bool) -> Result<u16> {
    Ok(match (wide, sign_extend) {
        (true, false) => r.u16()?,
        (true, true) => r.i8()? as i16 as u16,
        (false, _) => r.u8()? as u16,
    })
}

/// `op reg, r/m` or `op r/m, reg`: [opcode d w] [mod reg rm] [disp...]
fn modrm_reg(r: &mut Reader, b0: u8, op: Op) -> Result<Instruction> {
    let to_reg = b0 & 0b10 != 0; // the D bit
    let wide = b0 & 1 != 0;
    let m = ModRm::read(r)?;
    let reg = Operand::Reg(Register::gp(wide, m.reg));
    let rm = m.rm_operand(r, wide)?;
    let operands = if to_reg { [reg, rm] } else { [rm, reg] };
    Ok(Instruction::new(op, operands, Width::from_w(wide)))
}

/// `op r/m, imm`: [opcode s w] [mod xxx rm] [disp...] [data...]
/// The caller has already read the ModRM byte, because its `reg` field may pick the op.
fn imm_to_rm(
    r: &mut Reader,
    m: &ModRm,
    wide: bool,
    sign_extend: bool,
    op: Op,
) -> Result<Instruction> {
    let rm = m.rm_operand(r, wide)?; // displacement comes before the data
    let data = Operand::Imm(imm(r, wide, sign_extend)?);
    Ok(Instruction::new(op, [rm, data], Width::from_w(wide)))
}

/// `op al/ax, imm`: [opcode w] [data...]
fn imm_to_acc(r: &mut Reader, wide: bool, op: Op) -> Result<Instruction> {
    let acc = Operand::Reg(Register::accumulator(wide));
    let data = Operand::Imm(imm(r, wide, false)?);
    Ok(Instruction::new(op, [acc, data], Width::from_w(wide)))
}

/// Short jumps: [opcode] [signed 8-bit displacement]
fn jump(r: &mut Reader, op: Op) -> Result<Instruction> {
    let rel = Operand::Rel(r.i8()? as i16);
    Ok(Instruction::new(op, [rel, Operand::None], Width::Byte))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dis(bytes: &[u8]) -> String {
        decode(bytes, 0).expect("should decode").to_string()
    }

    #[test]
    fn bp_with_zero_displacement() {
        // [bp] has no mod=00 encoding, so it's mod=01 with disp8 = 0.
        assert_eq!(dis(&[0x8B, 0x56, 0x00]), "mov dx, [bp + 0]");
    }

    #[test]
    fn direct_address() {
        assert_eq!(dis(&[0x8B, 0x1E, 0x82, 0x0D]), "mov bx, [3458]");
    }

    #[test]
    fn displacements_are_signed() {
        assert_eq!(dis(&[0x8A, 0x80, 0x87, 0x13]), "mov al, [bx + si + 4999]");
        assert_eq!(dis(&[0x8B, 0x41, 0xDB]), "mov ax, [bx + di - 37]");
        assert_eq!(dis(&[0x89, 0x8C, 0xD4, 0xFE]), "mov [si - 300], cx");
    }

    #[test]
    fn imm_to_mem_uses_mod_for_displacement_width() {
        // w=1 but disp8: the displacement width comes from mod, not w.
        assert_eq!(dis(&[0xC7, 0x46, 0xFD, 0x05, 0x00]), "mov word [bp - 3], 5");
    }

    #[test]
    fn sign_extended_immediate_is_still_a_word_op() {
        // 0x83: s=1 w=1, a word operation with a 1-byte immediate.
        assert_eq!(
            dis(&[0x83, 0x82, 0xE8, 0x03, 0x1D]),
            "add word [bp + si + 1000], 29"
        );
        assert_eq!(dis(&[0x83, 0xC6, 0x02]), "add si, 2");
    }

    #[test]
    fn accumulator_forms() {
        assert_eq!(dis(&[0xA1, 0xFB, 0x09]), "mov ax, [2555]");
        assert_eq!(dis(&[0xA3, 0xFA, 0x09]), "mov [2554], ax");
        assert_eq!(dis(&[0x05, 0xE8, 0x03]), "add ax, 1000");
    }

    #[test]
    fn jumps_are_relative_to_the_next_instruction() {
        assert_eq!(dis(&[0x75, 0xFC]), "jne $-2");
        assert_eq!(dis(&[0x75, 0x02]), "jne $+4");
        assert_eq!(dis(&[0xE2, 0xFE]), "loop $+0");
    }

    #[test]
    fn size_and_address_are_recorded() {
        let bytes = [0x90, 0x8B, 0x56, 0x00];
        let inst = decode(&bytes, 1).unwrap();
        assert_eq!((inst.address, inst.size), (1, 3));
    }

    #[test]
    fn truncated_instruction_is_an_error() {
        assert_eq!(
            decode(&[0x8B], 0),
            Err(DecodeError::UnexpectedEof { at: 1 })
        );
        assert_eq!(
            decode(&[0x8B, 0x56], 0),
            Err(DecodeError::UnexpectedEof { at: 2 })
        );
    }

    #[test]
    fn unknown_opcode_is_an_error() {
        assert_eq!(
            decode(&[0xD6], 0),
            Err(DecodeError::UnknownOpcode { byte: 0xD6, at: 0 })
        );
    }
}
