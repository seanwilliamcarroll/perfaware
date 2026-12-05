use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;

use sim8086::decode::decode;
use sim8086::instruction::{Instruction, Op, Operand, Register, Width};

/// Decode an 8086 binary and print it as NASM assembly.
#[derive(Parser)]
struct Args {
    /// The assembled 8086 program to read.
    filename: PathBuf,

    /// Execute the program (not implemented yet; currently does nothing).
    #[arg(long)]
    exec: bool,
}

struct Simulator {
    reg_file: [u16; 12],
}

impl Simulator {
    fn new() -> Self {
        Self {
            reg_file: [0u16; 12],
        }
    }

    fn reg_file_index(reg: Register) -> usize {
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
            invalid => todo!("Not yet supported! {invalid}"),
        }
    }

    fn is_high_reg(reg: Register) -> bool {
        matches!(
            reg,
            Register::Ah | Register::Bh | Register::Ch | Register::Dh
        )
    }

    fn is_low_reg(reg: Register) -> bool {
        matches!(
            reg,
            Register::Al | Register::Bl | Register::Cl | Register::Dl
        )
    }

    fn execute_inst(&mut self, inst: &Instruction) {
        match inst.op {
            Op::Mov => {
                let (dest, src) = (inst.operands[0], inst.operands[1]);
                match (dest, src) {
                    (Operand::Reg(dest), Operand::Reg(src)) => {
                        // Reg to Reg move
                        let dest_index = Self::reg_file_index(dest);
                        let dest_value = self.reg_file[dest_index];
                        let src_index = Self::reg_file_index(src);
                        let src_value = self.reg_file[src_index];
                        let new_dest_value = match inst.width {
                            Width::Byte => {
                                match (Self::is_high_reg(dest), Self::is_high_reg(src)) {
                                    (true, true) => {
                                        // High to High
                                        (dest_value & 0xFF) | (src_value & 0xFF00)
                                    }
                                    (true, false) => {
                                        // Low to High
                                        (dest_value & 0xFF) | ((src_value & 0xFF) << 8)
                                    }
                                    (false, true) => {
                                        // High to Low
                                        (dest_value & 0xFF00) | ((src_value >> 8) & 0xFF)
                                    }
                                    (false, false) => {
                                        // Low to Low
                                        (dest_value & 0xFF00) | (src_value & 0xFF)
                                    }
                                }
                            }
                            Width::Word => src_value,
                        };
                        print!("; {dest}:0x{dest_value:04X}->0x{new_dest_value:04X}");
                        self.reg_file[dest_index] = new_dest_value;
                    }
                    (Operand::Reg(dest), Operand::Imm(src)) => {
                        // Imm to Reg move
                        let dest_index = Self::reg_file_index(dest);
                        let dest_value = self.reg_file[dest_index];
                        let new_dest_value = if Self::is_high_reg(dest) {
                            ((src & 0xFF) << 8) | (dest_value & 0xFF)
                        } else if Self::is_low_reg(dest) {
                            (src & 0xFF) | (dest_value & 0xFF00)
                        } else {
                            src
                        };
                        print!("; {dest}:0x{dest_value:04X}->0x{new_dest_value:04X}");
                        self.reg_file[dest_index] = new_dest_value;
                    }
                    _ => todo!(),
                }
            }
            _ => todo!("Unsupported instruction type: {}", inst.op),
        }
    }

    fn print_reg_file(&self) {
        println!("Final registers:");
        println!(
            "      ax: 0x{:04X} ({})",
            self.reg_file[0], self.reg_file[0]
        );
        println!(
            "      bx: 0x{:04X} ({})",
            self.reg_file[1], self.reg_file[1]
        );
        println!(
            "      cx: 0x{:04X} ({})",
            self.reg_file[2], self.reg_file[2]
        );
        println!(
            "      dx: 0x{:04X} ({})",
            self.reg_file[3], self.reg_file[3]
        );
        println!(
            "      sp: 0x{:04X} ({})",
            self.reg_file[4], self.reg_file[4]
        );
        println!(
            "      bp: 0x{:04X} ({})",
            self.reg_file[5], self.reg_file[5]
        );
        println!(
            "      si: 0x{:04X} ({})",
            self.reg_file[6], self.reg_file[6]
        );
        println!(
            "      di: 0x{:04X} ({})",
            self.reg_file[7], self.reg_file[7]
        );
        println!(
            "      es: 0x{:04X} ({})",
            self.reg_file[8], self.reg_file[8]
        );
        println!(
            "      ss: 0x{:04X} ({})",
            self.reg_file[9], self.reg_file[9]
        );
        println!(
            "      ds: 0x{:04X} ({})",
            self.reg_file[10], self.reg_file[10]
        );
    }
}

fn main() -> ExitCode {
    let args = Args::parse();

    let bytes = match fs::read(&args.filename) {
        Ok(bytes) => bytes,
        Err(err) => {
            eprintln!("error: can't read {}: {err}", args.filename.display());
            return ExitCode::FAILURE;
        }
    };

    if args.exec {
        let mut sim = Simulator::new();
        let mut address = 0;
        while address < bytes.len() {
            match decode(&bytes, address) {
                Ok(inst) => {
                    print!("{inst}\t");
                    sim.execute_inst(&inst);
                    println!();
                    address += inst.size;
                }
                Err(err) => {
                    eprintln!("error: {err}");
                    return ExitCode::FAILURE;
                }
            }
        }
        println!();
        sim.print_reg_file();
    } else {
        println!("bits 16");

        let mut address = 0;
        while address < bytes.len() {
            match decode(&bytes, address) {
                Ok(inst) => {
                    let encoding = &bytes[address..address + inst.size];
                    println!("{inst}\t; Read {} bytes : {encoding:02X?}", inst.size);
                    address += inst.size;
                }
                Err(err) => {
                    eprintln!("error: {err}");
                    return ExitCode::FAILURE;
                }
            }
        }
    }

    ExitCode::SUCCESS
}
