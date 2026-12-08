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

// Index = the 3-bit `reg`/`rm` field (or 2-bit `sr` field). Looking up in an array
// can't fail, so we don't need TryFrom/Result for fields that are always in range.
pub(crate) const WORD_REGS: [Register; 8] = [
    Register::Ax,
    Register::Cx,
    Register::Dx,
    Register::Bx,
    Register::Sp,
    Register::Bp,
    Register::Si,
    Register::Di,
];
pub(crate) const BYTE_REGS: [Register; 8] = [
    Register::Al,
    Register::Cl,
    Register::Dl,
    Register::Bl,
    Register::Ah,
    Register::Ch,
    Register::Dh,
    Register::Bh,
];
pub(crate) const SEG_REGS: [Register; 4] = [Register::Es, Register::Cs, Register::Ss, Register::Ds];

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

    /// Register::AX or Register::AL.
    pub fn accumulator(wide: bool) -> Self {
        if wide { Register::Ax } else { Register::Al }
    }

    pub fn name(self) -> &'static str {
        match self {
            Register::Ax => "ax",
            Register::Cx => "cx",
            Register::Dx => "dx",
            Register::Bx => "bx",
            Register::Sp => "sp",
            Register::Bp => "bp",
            Register::Si => "si",
            Register::Di => "di",
            Register::Al => "al",
            Register::Cl => "cl",
            Register::Dl => "dl",
            Register::Bl => "bl",
            Register::Ah => "ah",
            Register::Ch => "ch",
            Register::Dh => "dh",
            Register::Bh => "bh",
            Register::Es => "es",
            Register::Cs => "cs",
            Register::Ss => "ss",
            Register::Ds => "ds",
        }
    }
}

impl fmt::Display for Register {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}
