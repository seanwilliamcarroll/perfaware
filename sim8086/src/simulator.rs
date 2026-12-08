use crate::instruction::{Instruction, Op, Operand, Width};
use crate::register::{Register, SEG_REGS, WORD_REGS};

struct Flags {
    zero: bool,
    signed: bool,
    parity: bool,
    carry: bool,
    aux_carry: bool,
}

impl Flags {
    fn new() -> Self {
        Self {
            zero: false,
            signed: false,
            parity: false,
            carry: false,
            aux_carry: false,
        }
    }
}

const TOTAL_REG_COUNT: usize = SEG_REGS.len() + WORD_REGS.len();

struct RegisterFile {
    storage: [u16; TOTAL_REG_COUNT],
}

impl RegisterFile {
    pub fn new() -> Self {
        Self {
            storage: [0u16; TOTAL_REG_COUNT],
        }
    }
    pub fn reg_to_index(reg: Register) -> usize {
        match reg {
            Register::Ax | Register::Al | Register::Ah => 0,
            Register::Bx | Register::Bl | Register::Bh => 1,
            Register::Cx | Register::Cl | Register::Ch => 2,
            Register::Dx | Register::Dl | Register::Dh => 3,
            Register::Sp => 4,
            Register::Bp => 5,
            Register::Si => 6,
            Register::Di => 7,
            Register::Es => 8,
            Register::Ss => 9,
            Register::Ds => 10,
            Register::Cs => 11,
        }
    }

    pub fn is_lo_register(reg: Register) -> bool {
        matches!(
            reg,
            Register::Al | Register::Bl | Register::Cl | Register::Dl
        )
    }

    pub fn is_hi_register(reg: Register) -> bool {
        matches!(
            reg,
            Register::Ah | Register::Bh | Register::Ch | Register::Dh
        )
    }

    pub fn print_reg_file(&self) {
        println!("Final registers:");
        for index in 0..WORD_REGS.len() {
            println!(
                "      {}: 0x{:04X} ({})",
                WORD_REGS[index].name(),
                self.storage[index],
                self.storage[index]
            );
        }
        for index in 0..SEG_REGS.len() {
            println!(
                "      {}: 0x{:04X} ({})",
                SEG_REGS[index].name(),
                self.storage[WORD_REGS.len() + index],
                self.storage[WORD_REGS.len() + index]
            );
        }
    }

    pub fn get_reg_value(&self, reg: Register) -> u16 {
        let output = self.storage[Self::reg_to_index(reg)];
        if Self::is_lo_register(reg) {
            output & 0xFF
        } else if Self::is_hi_register(reg) {
            (output & 0xFF) >> 8
        } else {
            output
        }
    }

    pub fn store_reg_value(&mut self, reg: Register, value: u16) {
        let dest_index = Self::reg_to_index(reg);
        if Self::is_lo_register(reg) {
            self.storage[dest_index] = (self.storage[dest_index] & 0xFF00) | (value & 0xFF);
        } else if Self::is_hi_register(reg) {
            self.storage[dest_index] = (self.storage[dest_index] & 0xFF) | ((value & 0xFF) << 8);
        } else {
            self.storage[dest_index] = value;
        }
    }
}

pub struct Simulator {
    reg_file: RegisterFile,
    flags: Flags,
}

impl Simulator {
    pub fn new() -> Self {
        Self {
            reg_file: RegisterFile::new(),
            flags: Flags::new(),
        }
    }

    pub fn execute_inst(&mut self, inst: &Instruction) {
        match inst.op {
            Op::Mov => {
                match (inst.operands[0], inst.operands[1]) {
                    (Operand::Reg(dest), Operand::Reg(src)) => {
                        // Reg to Reg move
                        let src_value = self.reg_file.get_reg_value(src);
                        // let dest_value = self.reg_file.get_reg_value(dest);
                        self.reg_file.store_reg_value(dest, src_value);
                        // let new_dest_value = self.reg_file.get_reg_value(dest);
                        // print!("; {dest}:0x{dest_value:04X}->0x{new_dest_value:04X}");
                    }
                    (Operand::Reg(dest), Operand::Imm(src)) => {
                        // Imm to Reg move
                        self.reg_file.store_reg_value(dest, src);
                        // print!("; {dest}:0x{dest_value:04X}->0x{new_dest_value:04X}");
                    }
                    _ => todo!(),
                }
            }
            _ => todo!("Unsupported instruction type: {}", inst.op),
        }
    }

    pub fn print_reg_file(&self) {
        self.reg_file.print_reg_file();
    }
}
