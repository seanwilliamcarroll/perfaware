use modular_bitfield::prelude::*;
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

#[bitfield]
#[derive(Debug, PartialEq)]
struct MovRegReg {
    // Byte 0
    pub w: bool,
    pub d: bool,
    pub opcode: B6,
    // Byte 1
    pub reg_mem: B3,
    pub reg: B3,
    pub mode: B2,
    // Byte 2
    pub disp_lo: u8,
    // Byte 3
    pub disp_hi: u8,
}

static REG_FIELD_ENCODING: [[&str; 8]; 2] = [
    ["al", "cl", "dl", "bl", "ah", "ch", "dh", "bh"],
    ["ax", "cx", "dx", "bx", "sp", "bp", "si", "di"],
];

fn get_reg_field_encoding(wide: bool, reg: u8) -> &'static str {
    REG_FIELD_ENCODING[wide as usize][reg as usize]
}

impl MovRegReg {
    pub const OPCODE: OpCode = OpCode::Mov;

    pub fn to_string(&self) -> String {
        format!("mov {}, {}", self.dest_decode(), self.source_decode())
    }

    fn dest_decode(&self) -> &'static str {
        let value = if self.d() { self.reg() } else { self.reg_mem() };
        get_reg_field_encoding(self.w(), value)
    }

    fn source_decode(&self) -> &'static str {
        let value = if self.d() { self.reg_mem() } else { self.reg() };
        match self.mode() {
            0b11 => get_reg_field_encoding(self.w(), value),
            _ => todo!(),
        }
    }
}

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
        if (byte >> 2) == MovRegReg::OPCODE.as_u8() {
            let second_byte = byte_stream.next().ok_or(io::ErrorKind::NotFound)??;
            let bytes = [byte, second_byte, 0u8, 0u8];
            let mov = MovRegReg::from_bytes(bytes);
            println!("{}", mov.to_string());
        } else {
            eprintln!("Unknown opcode: {:06b}", (byte >> 2));
            process::exit(1);
        }
    }

    Ok(())
}
