//! The decoded form of an 8086 instruction, and how to print it as NASM assembly.
//!
//! These types hold *meaning*, not encoding bits. Displacements are signed numbers,
//! immediates are already sign-extended, and every instruction knows its own address
//! and size. The decoder produces them; the printer (the `Display` impls here) and,
//! later, the simulator consume them.

use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Register {
    // 16-bit general purpose
    Ax,
    Cx,
    Dx,
    Bx,
    Sp,
    Bp,
    Si,
    Di,
    // 8-bit halves
    Al,
    Cl,
    Dl,
    Bl,
    Ah,
    Ch,
    Dh,
    Bh,
    // Segment
    Es,
    Cs,
    Ss,
    Ds,
}

use Register::*;

// Index = the 3-bit `reg`/`rm` field (or 2-bit `sr` field). Looking up in an array
// can't fail, so we don't need TryFrom/Result for fields that are always in range.
const WORD_REGS: [Register; 8] = [Ax, Cx, Dx, Bx, Sp, Bp, Si, Di];
const BYTE_REGS: [Register; 8] = [Al, Cl, Dl, Bl, Ah, Ch, Dh, Bh];
const SEG_REGS: [Register; 4] = [Es, Cs, Ss, Ds];

impl Register {
    /// General-purpose register from a 3-bit field; `wide` (the W bit) picks 16 or 8 bits.
    pub fn gp(wide: bool, bits: u8) -> Self {
        let i = (bits & 0b111) as usize;
        if wide { WORD_REGS[i] } else { BYTE_REGS[i] }
    }

    /// Segment register from a 2-bit `sr` field.
    pub fn seg(bits: u8) -> Self {
        SEG_REGS[(bits & 0b11) as usize]
    }

    /// AX or AL.
    pub fn accumulator(wide: bool) -> Self {
        if wide { Ax } else { Al }
    }

    pub fn name(self) -> &'static str {
        match self {
            Ax => "ax",
            Cx => "cx",
            Dx => "dx",
            Bx => "bx",
            Sp => "sp",
            Bp => "bp",
            Si => "si",
            Di => "di",
            Al => "al",
            Cl => "cl",
            Dl => "dl",
            Bl => "bl",
            Ah => "ah",
            Ch => "ch",
            Dh => "dh",
            Bh => "bh",
            Es => "es",
            Cs => "cs",
            Ss => "ss",
            Ds => "ds",
        }
    }
}

impl fmt::Display for Register {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The register part of an effective address, chosen by the `rm` field when mod != 11.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EaBase {
    BxSi,
    BxDi,
    BpSi,
    BpDi,
    Si,
    Di,
    Bp,
    Bx,
}

const EA_BASES: [EaBase; 8] = [
    EaBase::BxSi,
    EaBase::BxDi,
    EaBase::BpSi,
    EaBase::BpDi,
    EaBase::Si,
    EaBase::Di,
    EaBase::Bp,
    EaBase::Bx,
];

impl EaBase {
    pub fn from_rm(bits: u8) -> Self {
        EA_BASES[(bits & 0b111) as usize]
    }

    pub fn name(self) -> &'static str {
        match self {
            EaBase::BxSi => "bx + si",
            EaBase::BxDi => "bx + di",
            EaBase::BpSi => "bp + si",
            EaBase::BpDi => "bp + di",
            EaBase::Si => "si",
            EaBase::Di => "di",
            EaBase::Bp => "bp",
            EaBase::Bx => "bx",
        }
    }
}

/// A displacement, keeping the width it was encoded with.
///
/// The width matters for printing: `[bx + si + 0]` (mod=01, disp8 = 0) must print the
/// `+ 0`, or NASM would encode it as mod=00 and the bytes would no longer match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Disp {
    None,
    D8(i8),
    D16(i16),
}

impl Disp {
    pub fn value(self) -> i16 {
        match self {
            Disp::None => 0,
            Disp::D8(d) => d as i16,
            Disp::D16(d) => d,
        }
    }
}

/// A memory operand. `base: None` is a direct address (mod=00, rm=110); the address is in `disp`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mem {
    pub base: Option<EaBase>,
    pub disp: Disp,
}

impl fmt::Display for Mem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.base {
            // Direct addresses are absolute, so print them unsigned.
            None => write!(f, "[{}]", self.disp.value() as u16),
            Some(base) => match self.disp {
                Disp::None => write!(f, "[{}]", base.name()),
                disp => {
                    // Widen before taking the magnitude: -32768 has no positive i16.
                    let d = disp.value() as i32;
                    let sign = if d < 0 { '-' } else { '+' };
                    write!(f, "[{} {} {}]", base.name(), sign, d.abs())
                }
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operand {
    None,
    Reg(Register),
    Mem(Mem),
    /// Immediate data, already sign-extended where the encoding asked for it.
    Imm(u16),
    /// Jump displacement, relative to the address of the *next* instruction.
    Rel(i16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Width {
    Byte,
    Word,
}

impl Width {
    pub fn from_w(wide: bool) -> Self {
        if wide { Width::Word } else { Width::Byte }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Mov,
    // The 8 ALU operations, in encoding order (see decode::ALU)
    Add,
    Or,
    Adc,
    Sbb,
    And,
    Sub,
    Xor,
    Cmp,
    // Conditional jumps, in encoding order 0x70..=0x7F (see decode::JCC)
    Jo,
    Jno,
    Jb,
    Jnb,
    Je,
    Jne,
    Jbe,
    Ja,
    Js,
    Jns,
    Jp,
    Jnp,
    Jl,
    Jnl,
    Jle,
    Jg,
    // 0xE0..=0xE3
    Loopnz,
    Loopz,
    Loop,
    Jcxz,
}

impl Op {
    pub fn mnemonic(self) -> &'static str {
        match self {
            Op::Mov => "mov",
            Op::Add => "add",
            Op::Or => "or",
            Op::Adc => "adc",
            Op::Sbb => "sbb",
            Op::And => "and",
            Op::Sub => "sub",
            Op::Xor => "xor",
            Op::Cmp => "cmp",
            Op::Jo => "jo",
            Op::Jno => "jno",
            Op::Jb => "jb",
            Op::Jnb => "jnb",
            Op::Je => "je",
            Op::Jne => "jne",
            Op::Jbe => "jbe",
            Op::Ja => "ja",
            Op::Js => "js",
            Op::Jns => "jns",
            Op::Jp => "jp",
            Op::Jnp => "jnp",
            Op::Jl => "jl",
            Op::Jnl => "jnl",
            Op::Jle => "jle",
            Op::Jg => "jg",
            Op::Loopnz => "loopnz",
            Op::Loopz => "loopz",
            Op::Loop => "loop",
            Op::Jcxz => "jcxz",
        }
    }
}

impl fmt::Display for Op {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.mnemonic())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instruction {
    /// Offset of the first byte of this instruction in the program.
    pub address: usize,
    /// Number of bytes it was encoded in. `address + size` is where the next one starts.
    pub size: usize,
    pub op: Op,
    /// Destination first, like the assembly. Unused slots are `Operand::None`.
    pub operands: [Operand; 2],
    /// Operand size. Only printed when no register operand already implies it.
    pub width: Width,
}

impl Instruction {
    /// An instruction with no address/size yet; `decode` fills those in.
    pub fn new(op: Op, operands: [Operand; 2], width: Width) -> Self {
        Self {
            address: 0,
            size: 0,
            op,
            operands,
            width,
        }
    }

    /// NASM needs `byte`/`word` when an operand is memory and no register tells it the size.
    fn needs_size(&self) -> bool {
        let has = |pred: fn(&Operand) -> bool| self.operands.iter().any(pred);
        has(|o| matches!(o, Operand::Mem(_))) && !has(|o| matches!(o, Operand::Reg(_)))
    }

    fn fmt_operand(&self, operand: &Operand, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match operand {
            Operand::None => Ok(()),
            Operand::Reg(reg) => write!(f, "{reg}"),
            Operand::Mem(mem) => {
                if self.needs_size() {
                    match self.width {
                        Width::Byte => f.write_str("byte ")?,
                        Width::Word => f.write_str("word ")?,
                    }
                }
                write!(f, "{mem}")
            }
            Operand::Imm(value) => write!(f, "{value}"),
            Operand::Rel(rel) => {
                // The CPU adds `rel` to the address of the *next* instruction, but NASM's `$`
                // is the address of *this* one, so add our own size to bridge the gap.
                let offset = self.size as i32 + *rel as i32;
                write!(f, "${offset:+}")
            }
        }
    }
}

impl fmt::Display for Instruction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.op)?;
        let mut separator = " ";
        for operand in self.operands.iter().filter(|o| **o != Operand::None) {
            f.write_str(separator)?;
            self.fmt_operand(operand, f)?;
            separator = ", ";
        }
        Ok(())
    }
}
