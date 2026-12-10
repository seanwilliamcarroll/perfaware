use crate::instruction::{Instruction, Op, Operand};
use crate::register::Register;

#[derive(Default)]
struct Flags {
    zero: bool,
    signed: bool,
    parity: bool,
    carry: bool,
    aux_carry: bool,
}

impl Flags {
    pub fn set_flags(&mut self, value: u16) {
        self.zero = value == 0x0;
        self.signed = (value & 0x8000) == 0x8000;
        self.parity = (value & 0xFF).count_ones() % 2 == 0;
    }

    pub fn print(&self) {
        print!("Flags: ");
        if self.parity {
            print!("P");
        }
        if self.zero {
            print!("Z");
        }
        if self.signed {
            print!("S");
        }
        println!();
    }
}

const SEG_REGS_IN_PRINT_ORDER: [Register; 4] =
    [Register::Es, Register::Cs, Register::Ss, Register::Ds];
const WORD_REGS_IN_PRINT_ORDER: [Register; 8] = [
    Register::Ax,
    Register::Bx,
    Register::Cx,
    Register::Dx,
    Register::Sp,
    Register::Bp,
    Register::Si,
    Register::Di,
];

const TOTAL_REG_COUNT: usize = SEG_REGS_IN_PRINT_ORDER.len() + WORD_REGS_IN_PRINT_ORDER.len();

#[derive(Default)]
struct RegisterFile {
    storage: [u16; TOTAL_REG_COUNT],
}

impl RegisterFile {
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
            Register::Cs => 9,
            Register::Ss => 10,
            Register::Ds => 11,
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

    pub fn print(&self) {
        println!("Final registers:");
        for index in 0..WORD_REGS_IN_PRINT_ORDER.len() {
            if self.storage[Self::reg_to_index(WORD_REGS_IN_PRINT_ORDER[index])] != 0x0 {
                println!(
                    "      {}: 0x{:04X} ({})",
                    WORD_REGS_IN_PRINT_ORDER[index].name(),
                    self.storage[Self::reg_to_index(WORD_REGS_IN_PRINT_ORDER[index])],
                    self.storage[Self::reg_to_index(WORD_REGS_IN_PRINT_ORDER[index])]
                );
            }
        }
        for index in 0..SEG_REGS_IN_PRINT_ORDER.len() {
            if self.storage[Self::reg_to_index(SEG_REGS_IN_PRINT_ORDER[index])] != 0x0 {
                println!(
                    "      {}: 0x{:04X} ({})",
                    SEG_REGS_IN_PRINT_ORDER[index].name(),
                    self.storage[Self::reg_to_index(SEG_REGS_IN_PRINT_ORDER[index])],
                    self.storage[Self::reg_to_index(SEG_REGS_IN_PRINT_ORDER[index])]
                );
            }
        }
    }

    pub fn get_reg_value(&self, reg: Register) -> u16 {
        let output = self.storage[Self::reg_to_index(reg)];
        if Self::is_lo_register(reg) {
            output & 0xFF
        } else if Self::is_hi_register(reg) {
            (output & 0xFF00) >> 8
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

#[derive(Default)]
pub struct Simulator {
    reg_file: RegisterFile,
    flags: Flags,
}

impl Simulator {
    pub fn get_operand_value(&self, operand: Operand) -> u16 {
        match operand {
            Operand::Imm(imm) => imm,
            Operand::Reg(reg) => self.reg_file.get_reg_value(reg),
            other => todo!("Not yet implemented for {other:?}"),
        }
    }

    fn do_arithmetic_op(op: Op, dest_value: u16, src_value: u16) -> u16 {
        match op {
            Op::Add => dest_value.wrapping_add(src_value),
            Op::Sub | Op::Cmp => dest_value.wrapping_sub(src_value),
            other => todo!("Not yet implemented for {other}"),
        }
    }

    pub fn execute_inst(&mut self, inst: &Instruction) {
        let operand_1 = self.get_operand_value(inst.operands[1]);
        match inst.op {
            Op::Mov => match inst.operands[0] {
                Operand::Reg(dest) => {
                    self.reg_file.store_reg_value(dest, operand_1);
                }
                _ => todo!(),
            },
            Op::Add | Op::Sub => {
                let dest_value = match inst.operands[0] {
                    Operand::Reg(dest) => {
                        let output = Self::do_arithmetic_op(
                            inst.op,
                            self.reg_file.get_reg_value(dest),
                            operand_1,
                        );
                        self.reg_file.store_reg_value(dest, output);
                        output
                    }
                    _ => todo!(),
                };
                self.flags.set_flags(dest_value);
            }
            Op::Cmp => {
                let dest_value = match inst.operands[0] {
                    Operand::Reg(dest) => {
                        // Set flags only
                        Self::do_arithmetic_op(
                            inst.op,
                            self.reg_file.get_reg_value(dest),
                            operand_1,
                        )
                    }
                    _ => todo!(),
                };
                self.flags.set_flags(dest_value);
            }
            _ => todo!("Unsupported instruction type: {}", inst.op),
        }
    }

    pub fn print(&self) {
        self.reg_file.print();
        self.flags.print();
    }
}
