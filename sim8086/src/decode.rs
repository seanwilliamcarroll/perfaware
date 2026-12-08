//! Turns bytes into `Instruction`s.
//!
//! `decode` reads the first byte and `match`es it against opcode ranges. Each arm calls a
//! small helper for one *encoding format* (e.g. "ModRM with register", "immediate to r/m").
//! Many mnemonics share a format, and lookup tables (`ALU`, `JCC`, `LOOP`) pick the operation.

use std::fmt;

use crate::instruction::{Disp, EaBase, Instruction, Mem, Op, Operand, Prefixes, Rep, Width};
use crate::register::Register;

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

/// Indexed by the `reg` field of 0xD0..=0xD3. 0b110 is undocumented, so we reject it.
const SHIFT: [Option<Op>; 8] = [
    Some(Op::Rol),
    Some(Op::Ror),
    Some(Op::Rcl),
    Some(Op::Rcr),
    Some(Op::Shl),
    Some(Op::Shr),
    None,
    Some(Op::Sar),
];

/// Indexed by the `reg` field of 0xF6/0xF7. /0 is `test r/m, imm`, which also carries
/// immediate data, so `decode` handles it separately. /1 is unused.
const GROUP3: [Option<Op>; 8] = [
    None,
    None,
    Some(Op::Not),
    Some(Op::Neg),
    Some(Op::Mul),
    Some(Op::Imul),
    Some(Op::Div),
    Some(Op::Idiv),
];

/// Decode the instruction that starts at `address`.
pub fn decode(bytes: &[u8], address: usize) -> Result<Instruction> {
    let mut r = Reader::new(bytes, address);

    // Prefix bytes come first. The opcode is the first byte that isn't one.
    let mut prefixes = Prefixes::default();
    let (b0, opcode_at) = loop {
        let at = r.pos;
        match r.u8()? {
            0xF0 => prefixes.lock = true,
            0xF2 => prefixes.rep = Some(Rep::Repne),
            0xF3 => prefixes.rep = Some(Rep::Rep),
            // 001 sr 110: bits 4..3 pick the segment register.
            b @ (0x26 | 0x2E | 0x36 | 0x3E) => prefixes.segment = Some(Register::seg(b >> 3)),
            b => break (b, at),
        }
    };
    let unknown = || DecodeError::UnknownOpcode {
        byte: b0,
        at: opcode_at,
    };

    let wide = b0 & 1 == 1;
    let w = Width::from_w(wide);
    let reg = Operand::Reg;
    let op0 = Instruction::op0;
    let op1 = Instruction::op1;

    let mut inst = match b0 {
        // ALU ops: bits 2..0 are 0-3 for "reg <-> r/m" and 4-5 for "immediate to accumulator".
        0x00..=0x3F if b0 & 0b111 < 4 => modrm_reg(&mut r, b0, ALU[alu_index(b0)])?,
        0x00..=0x3F if b0 & 0b111 < 6 => imm_to_acc(&mut r, wide, ALU[alu_index(b0)])?,
        // ...and 6-7 are miscellaneous. 000 sr 11x is push/pop segment register.
        0x06 | 0x0E | 0x16 | 0x1E => op1(Op::Push, reg(Register::seg(b0 >> 3)), Width::Word),
        0x07 | 0x17 | 0x1F => op1(Op::Pop, reg(Register::seg(b0 >> 3)), Width::Word),
        0x27 => op0(Op::Daa),
        0x2F => op0(Op::Das),
        0x37 => op0(Op::Aaa),
        0x3F => op0(Op::Aas),

        // Register in the low 3 bits; always 16-bit.
        0x40..=0x47 => op1(Op::Inc, reg(Register::gp(true, b0)), Width::Word),
        0x48..=0x4F => op1(Op::Dec, reg(Register::gp(true, b0)), Width::Word),
        0x50..=0x57 => op1(Op::Push, reg(Register::gp(true, b0)), Width::Word),
        0x58..=0x5F => op1(Op::Pop, reg(Register::gp(true, b0)), Width::Word),

        0x70..=0x7F => jump(&mut r, JCC[(b0 & 0xF) as usize])?,

        // Immediate to r/m; the `reg` field picks the ALU op. Bit 1 is S (sign-extend imm8).
        0x80..=0x83 => {
            let m = ModRm::read(&mut r)?;
            imm_to_rm(&mut r, &m, wide, b0 & 0b10 != 0, ALU[m.reg as usize])?
        }

        // No D bit on these; bit 1 is part of the opcode.
        0x84 | 0x85 => modrm_reg(&mut r, b0, Op::Test)?,
        0x86 | 0x87 => modrm_reg(&mut r, b0, Op::Xchg)?,
        0x88..=0x8B => modrm_reg(&mut r, b0, Op::Mov)?,

        // mov r/m16 <-> segment register. The `reg` field holds the 2-bit `sr`.
        0x8C | 0x8E => {
            let m = ModRm::read(&mut r)?;
            let sr = reg(Register::seg(m.reg));
            let rm = m.rm_operand(&mut r, true)?;
            let operands = if b0 == 0x8E { [sr, rm] } else { [rm, sr] };
            Instruction::new(Op::Mov, operands, Width::Word)
        }

        0x8D => load_address(&mut r, Op::Lea)?,
        0xC4 => load_address(&mut r, Op::Les)?,
        0xC5 => load_address(&mut r, Op::Lds)?,

        0x8F => {
            let m = ModRm::read(&mut r)?;
            op1(Op::Pop, m.rm_operand(&mut r, true)?, Width::Word)
        }

        // xchg ax, reg16. (0x90 is `xchg ax, ax`, better known as nop.)
        0x90..=0x97 => Instruction::new(
            Op::Xchg,
            [reg(Register::Ax), reg(Register::gp(true, b0))],
            Width::Word,
        ),

        0x98 => op0(Op::Cbw),
        0x99 => op0(Op::Cwd),
        0x9A => far_direct(&mut r, Op::Call)?,
        0x9B => op0(Op::Wait),
        0x9C => op0(Op::Pushf),
        0x9D => op0(Op::Popf),
        0x9E => op0(Op::Sahf),
        0x9F => op0(Op::Lahf),

        // Memory <-> accumulator. Bit 1 is the direction, opposite to the usual D bit:
        // A0/A1 load the accumulator, A2/A3 store it.
        0xA0..=0xA3 => {
            let acc = reg(Register::accumulator(wide));
            let mem = Operand::Mem(Mem {
                base: None,
                disp: Disp::D16(r.i16()?),
            });
            let operands = if b0 & 0b10 == 0 {
                [acc, mem]
            } else {
                [mem, acc]
            };
            Instruction::new(Op::Mov, operands, w)
        }

        // String ops take no operands; W picks the b/w suffix.
        0xA4 | 0xA5 => Instruction::new(Op::Movs, [Operand::None; 2], w),
        0xA6 | 0xA7 => Instruction::new(Op::Cmps, [Operand::None; 2], w),
        0xA8 | 0xA9 => imm_to_acc(&mut r, wide, Op::Test)?,
        0xAA | 0xAB => Instruction::new(Op::Stos, [Operand::None; 2], w),
        0xAC | 0xAD => Instruction::new(Op::Lods, [Operand::None; 2], w),
        0xAE | 0xAF => Instruction::new(Op::Scas, [Operand::None; 2], w),

        // Immediate to register: W is bit 3, the register is bits 2..0.
        0xB0..=0xBF => {
            let wide = b0 & 0b1000 != 0;
            let dst = reg(Register::gp(wide, b0));
            let data = Operand::Imm(imm(&mut r, wide, false)?);
            Instruction::new(Op::Mov, [dst, data], Width::from_w(wide))
        }

        // ret/retf with an immediate: pop that many extra bytes off the stack.
        0xC2 => op1(Op::Ret, Operand::Imm(r.u16()?), Width::Word),
        0xC3 => op0(Op::Ret),
        0xCA => op1(Op::Retf, Operand::Imm(r.u16()?), Width::Word),
        0xCB => op0(Op::Retf),

        // Immediate to r/m. No S bit here: bit 1 is just part of the opcode.
        0xC6 | 0xC7 => {
            let m = ModRm::read(&mut r)?;
            imm_to_rm(&mut r, &m, wide, false, Op::Mov)?
        }

        0xCC => op0(Op::Int3),
        0xCD => op1(Op::Int, Operand::Imm(r.u8()? as u16), Width::Byte),
        0xCE => op0(Op::Into),
        0xCF => op0(Op::Iret),

        // Shifts/rotates; `reg` picks the op, bit 1 (V) picks a count of 1 or CL.
        0xD0..=0xD3 => {
            let m = ModRm::read(&mut r)?;
            let op = SHIFT[m.reg as usize].ok_or_else(unknown)?;
            let rm = m.rm_operand(&mut r, wide)?;
            let count = if b0 & 0b10 != 0 {
                reg(Register::Cl)
            } else {
                Operand::Imm(1)
            };
            Instruction::new(op, [rm, count], w)
        }

        // aam/aad carry a second byte: the number base, always 10 on a real 8086 program.
        0xD4 => ascii_adjust(&mut r, Op::Aam)?,
        0xD5 => ascii_adjust(&mut r, Op::Aad)?,
        0xD7 => op0(Op::Xlat),

        0xE0..=0xE3 => jump(&mut r, LOOP[(b0 & 0b11) as usize])?,

        // in/out with an 8-bit port number, or with the port in DX.
        0xE4 | 0xE5 => Instruction::new(
            Op::In,
            [
                reg(Register::accumulator(wide)),
                Operand::Imm(r.u8()? as u16),
            ],
            w,
        ),
        0xE6 | 0xE7 => Instruction::new(
            Op::Out,
            [
                Operand::Imm(r.u8()? as u16),
                reg(Register::accumulator(wide)),
            ],
            w,
        ),
        0xEC | 0xED => Instruction::new(
            Op::In,
            [reg(Register::accumulator(wide)), reg(Register::Dx)],
            w,
        ),
        0xEE | 0xEF => Instruction::new(
            Op::Out,
            [reg(Register::Dx), reg(Register::accumulator(wide))],
            w,
        ),

        // Near call/jmp: 16-bit displacement. Short jmp: 8-bit.
        0xE8 => op1(Op::Call, Operand::Rel(r.i16()?), Width::Word),
        0xE9 => op1(Op::Jmp, Operand::Rel(r.i16()?), Width::Word),
        0xEA => far_direct(&mut r, Op::Jmp)?,
        0xEB => jump(&mut r, Op::Jmp)?,

        0xF4 => op0(Op::Hlt),
        0xF5 => op0(Op::Cmc),

        // `reg` picks the op. /0 is test, which also carries immediate data.
        0xF6 | 0xF7 => {
            let m = ModRm::read(&mut r)?;
            if m.reg == 0 {
                imm_to_rm(&mut r, &m, wide, false, Op::Test)?
            } else {
                let op = GROUP3[m.reg as usize].ok_or_else(unknown)?;
                op1(op, m.rm_operand(&mut r, wide)?, w)
            }
        }

        0xF8 => op0(Op::Clc),
        0xF9 => op0(Op::Stc),
        0xFA => op0(Op::Cli),
        0xFB => op0(Op::Sti),
        0xFC => op0(Op::Cld),
        0xFD => op0(Op::Std),

        // FE: inc/dec r/m8. FF: inc/dec/call/jmp/push r/m16, where /3 and /5 are far.
        0xFE | 0xFF => {
            let m = ModRm::read(&mut r)?;
            let rm = m.rm_operand(&mut r, wide)?;
            let (op, far) = match (b0, m.reg) {
                (_, 0) => (Op::Inc, false),
                (_, 1) => (Op::Dec, false),
                (0xFF, 2) => (Op::Call, false),
                (0xFF, 3) => (Op::Call, true),
                (0xFF, 4) => (Op::Jmp, false),
                (0xFF, 5) => (Op::Jmp, true),
                (0xFF, 6) => (Op::Push, false),
                _ => return Err(unknown()),
            };
            let mut inst = op1(op, rm, w);
            inst.far = far;
            inst
        }

        _ => return Err(unknown()),
    };

    inst.address = address;
    inst.size = r.len();
    inst.prefixes = prefixes;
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

/// lea/lds/les: [opcode] [mod reg rm] [disp...]. Always a 16-bit register and a memory address.
fn load_address(r: &mut Reader, op: Op) -> Result<Instruction> {
    let m = ModRm::read(r)?;
    let dst = Operand::Reg(Register::gp(true, m.reg));
    let src = m.rm_operand(r, true)?;
    Ok(Instruction::new(op, [dst, src], Width::Word))
}

/// Direct far call/jmp: [opcode] [offset lo hi] [segment lo hi]. Note offset comes first.
fn far_direct(r: &mut Reader, op: Op) -> Result<Instruction> {
    let offset = r.u16()?;
    let segment = r.u16()?;
    Ok(Instruction::op1(
        op,
        Operand::Far { segment, offset },
        Width::Word,
    ))
}

/// aam/aad: [opcode] [base]. Print the base only if it isn't the usual 10.
fn ascii_adjust(r: &mut Reader, op: Op) -> Result<Instruction> {
    Ok(match r.u8()? {
        10 => Instruction::op0(op),
        base => Instruction::op1(op, Operand::Imm(base as u16), Width::Byte),
    })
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

    #[test]
    fn prefixes_are_part_of_the_instruction() {
        let inst = decode(&[0x2E, 0x8A, 0x00], 0).unwrap();
        assert_eq!(inst.to_string(), "mov al, cs:[bx + si]");
        assert_eq!(inst.size, 3);
        // lock + group 3 + disp16: not needs an explicit size.
        assert_eq!(
            dis(&[0xF0, 0xF6, 0x96, 0xB1, 0x26]),
            "lock not byte [bp + 9905]"
        );
        assert_eq!(dis(&[0xF3, 0xA4]), "rep movsb");
        assert_eq!(dis(&[0xF3, 0xAB]), "rep stosw");
    }

    #[test]
    fn shift_count_in_cl_still_needs_a_size() {
        assert_eq!(dis(&[0xD3, 0x66, 0x05]), "shl word [bp + 5], cl");
        assert_eq!(dis(&[0xD0, 0xE4]), "shl ah, 1");
    }

    #[test]
    fn far_calls_and_jumps() {
        assert_eq!(dis(&[0x9A, 0xC8, 0x01, 0x7B, 0x00]), "call 123:456");
        assert_eq!(dis(&[0xFF, 0x5A, 0xC6]), "call far [bp + si - 58]");
        assert_eq!(dis(&[0xFF, 0x2D]), "jmp far [di]");
        assert_eq!(dis(&[0xFF, 0xD0]), "call ax");
    }

    #[test]
    fn near_jumps_use_their_3_byte_size() {
        assert_eq!(dis(&[0xE9, 0xFD, 0xFF]), "jmp $+0");
        assert_eq!(dis(&[0xEB, 0xFE]), "jmp $+0");
    }

    #[test]
    fn unused_group_slots_are_unknown() {
        assert_eq!(
            decode(&[0x2E, 0xF6, 0xC8], 0),
            Err(DecodeError::UnknownOpcode { byte: 0xF6, at: 1 })
        );
    }
}
