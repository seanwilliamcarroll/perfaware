use std::env;
use std::fs::File;
use std::io::{self, BufReader, Read};
use std::process;

#[repr(u8)]
enum OpCode {
    Mov = 0b100010,
}

impl OpCode {
    pub fn as_u8(self) -> u8 {
        self as u8
    }
}

#[repr(C, packed)]
struct MovInstruction {
    bytes: [u8; 2],
}

static REG_FIELD_ENCODING: [[&str; 8]; 2] = [
    ["al", "cl", "dl", "bl", "ah", "ch", "dh", "bh"],
    ["ax", "cx", "dx", "bx", "sp", "bp", "si", "di"],
];

impl MovInstruction {
    pub const OPCODE: OpCode = OpCode::Mov;

    pub fn to_string(&self) -> String {
        format!("mov {}, {}", self.dest_decode(), self.source_decode())
    }

    pub fn w(&self) -> bool {
        ((self.bytes[0] >> 0) & 0b1) != 0
    }

    pub fn d(&self) -> bool {
        ((self.bytes[0] >> 1) & 0b1) != 0
    }

    pub fn mod_(&self) -> u8 {
        (self.bytes[1] >> 6) & 0b11
    }

    pub fn reg(&self) -> u8 {
        (self.bytes[1] >> 3) & 0b111
    }

    pub fn reg_mem(&self) -> u8 {
        (self.bytes[1] >> 0) & 0b111
    }

    fn dest_decode(&self) -> &'static str {
        let value = if self.d() { self.reg() } else { self.reg_mem() };
        REG_FIELD_ENCODING[self.w() as usize][value as usize]
    }

    fn source_decode(&self) -> &'static str {
        let value = if self.d() { self.reg_mem() } else { self.reg() };
        match self.mod_() {
            0b11 => REG_FIELD_ENCODING[self.w() as usize][value as usize],
            _ => todo!(),
        }
    }
}

// enum Instruction {
//     Mov(MovInstruction),
// }

fn main() -> io::Result<()> {
    let filename = env::args_os().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: sim8086 <filename>");
        process::exit(1);
    });

    let file = File::open(&filename)?;
    let reader = BufReader::new(file);

    let mut byte_stream = reader.bytes();

    println!("bits 16");

    while let Some(Ok(byte)) = byte_stream.next() {
        if (byte >> 2) == MovInstruction::OPCODE.as_u8() {
            let second_byte = byte_stream.next().ok_or(io::ErrorKind::NotFound)??;
            let mov = MovInstruction {
                bytes: [byte, second_byte],
            };
            println!("{}", mov.to_string());
        } else {
            eprintln!("Unknown opcode: {:06b}", (byte >> 2));
            process::exit(1);
        }
    }

    Ok(())
}
