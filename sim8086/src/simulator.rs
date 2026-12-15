use crate::instruction::{EaBase, Instruction, Mem, Op, Operand};
use crate::register::Register;

#[derive(Default, Debug)]
struct Flags {
    zero: bool,
    signed: bool,
    parity: bool,
    _carry: bool,
    _aux_carry: bool,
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

#[derive(Default, Debug)]
struct RegisterFile {
    storage: [u16; TOTAL_REG_COUNT],
    instruction_pointer: u16,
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
        let leading_gap = "      ";
        for index in 0..WORD_REGS_IN_PRINT_ORDER.len() {
            let value = self.storage[Self::reg_to_index(WORD_REGS_IN_PRINT_ORDER[index])];
            if value != 0x0 {
                println!(
                    "{leading_gap}{0}: 0x{1:04X} ({1})",
                    WORD_REGS_IN_PRINT_ORDER[index].name(),
                    value,
                );
            }
        }
        for index in 0..SEG_REGS_IN_PRINT_ORDER.len() {
            let value = self.storage[Self::reg_to_index(SEG_REGS_IN_PRINT_ORDER[index])];
            if value != 0x0 {
                println!(
                    "{leading_gap}{0}: 0x{1:04X} ({1})",
                    SEG_REGS_IN_PRINT_ORDER[index].name(),
                    value,
                );
            }
        }
        println!("{leading_gap}ip: 0x{0:04X} ({0})", self.instruction_pointer);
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

    pub fn instruction_pointer(&self) -> u16 {
        self.instruction_pointer
    }

    pub fn increment_instruction_pointer(&mut self, bytes: usize) {
        self.instruction_pointer += bytes as u16;
    }

    pub fn add_offset_to_instruction_pointer(&mut self, offset: i16) {
        self.instruction_pointer = ((self.instruction_pointer as i16) + offset) as u16;
    }
}

const MEMORY_SIZE_BYTES: usize = 1024 * 1024;

#[derive(Debug)]
pub struct Simulator {
    reg_file: RegisterFile,
    flags: Flags,
    pub memory: [u8; MEMORY_SIZE_BYTES],
}

impl Default for Simulator {
    fn default() -> Self {
        Self {
            reg_file: RegisterFile::default(),
            flags: Flags::default(),
            memory: [0; MEMORY_SIZE_BYTES],
        }
    }
}

impl Simulator {
    pub fn calculate_memory_address(&self, mem: Mem) -> u16 {
        let initial_address = if let Some(effective_addr) = mem.base {
            let reg_offset: u16 = match effective_addr {
                EaBase::BxSi => {
                    self.reg_file.get_reg_value(Register::Bx)
                        + self.reg_file.get_reg_value(Register::Si)
                }
                EaBase::BxDi => {
                    self.reg_file.get_reg_value(Register::Bx)
                        + self.reg_file.get_reg_value(Register::Di)
                }
                EaBase::BpSi => {
                    self.reg_file.get_reg_value(Register::Bp)
                        + self.reg_file.get_reg_value(Register::Si)
                }
                EaBase::BpDi => {
                    self.reg_file.get_reg_value(Register::Bp)
                        + self.reg_file.get_reg_value(Register::Di)
                }
                EaBase::Si => self.reg_file.get_reg_value(Register::Si),
                EaBase::Di => self.reg_file.get_reg_value(Register::Di),
                EaBase::Bp => self.reg_file.get_reg_value(Register::Bp),
                EaBase::Bx => self.reg_file.get_reg_value(Register::Bx),
            };
            reg_offset
        } else {
            // Direct address
            0
        };
        let disp = mem.disp.value();
        ((initial_address as i16) + disp) as u16
    }

    pub fn get_operand_value(&self, operand: Operand) -> u16 {
        match operand {
            Operand::Imm(imm) => imm,
            Operand::Reg(reg) => self.reg_file.get_reg_value(reg),
            Operand::Mem(mem) => {
                let address = self.calculate_memory_address(mem) as usize;
                // TODO: Single byte accesses?
                u16::from_le_bytes([self.memory[address], self.memory[address + 1]])
            }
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
        // Decode stage occurs here
        self.reg_file.increment_instruction_pointer(inst.size);
        match inst.op {
            Op::Mov => match inst.operands[0] {
                Operand::Reg(dest) => {
                    self.reg_file
                        .store_reg_value(dest, self.get_operand_value(inst.operands[1]));
                }
                Operand::Mem(mem) => {
                    let dest_address = self.calculate_memory_address(mem);
                    let source = self.get_operand_value(inst.operands[1]);
                    // TODO: single byte accesses?
                    self.memory[dest_address as usize] = (source & 0xFF) as u8;
                    self.memory[dest_address as usize + 1] = ((source >> 8) & 0xFF) as u8;
                }
                _ => todo!(),
            },
            Op::Add | Op::Sub => {
                let dest_value = match inst.operands[0] {
                    Operand::Reg(dest) => {
                        let output = Self::do_arithmetic_op(
                            inst.op,
                            self.reg_file.get_reg_value(dest),
                            self.get_operand_value(inst.operands[1]),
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
                            self.get_operand_value(inst.operands[1]),
                        )
                    }
                    _ => todo!(),
                };
                self.flags.set_flags(dest_value);
            }
            Op::Jne | Op::Je => {
                if let Operand::Rel(offset) = inst.operands[0] {
                    if (!self.flags.zero && inst.op == Op::Jne)
                        || (self.flags.zero && inst.op == Op::Je)
                    {
                        self.reg_file.add_offset_to_instruction_pointer(offset);
                    }
                } else {
                    panic!("Poorly formed Jump!");
                }
            }
            _ => todo!("Unsupported instruction type: {}", inst.op),
        }
    }

    pub fn print(&self) {
        self.reg_file.print();
        self.flags.print();
    }

    pub fn instruction_pointer(&self) -> u16 {
        self.reg_file.instruction_pointer()
    }
}
