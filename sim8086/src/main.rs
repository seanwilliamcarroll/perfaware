use modular_bitfield::prelude::*;
use std::env;
use std::fs::File;
use std::io::{self, BufReader, Bytes, Read};
use std::process;

static EFFECTIVE_ADDR_FIELD_ENCODING: [&str; 8] = [
    "bx + si", "bx + di", "bp + si", "bp + di", "si", "di", "bp", "bx",
];

static REG_FIELD_ENCODING: [[&str; 8]; 2] = [
    // Mode 11
    // W: 0
    ["al", "cl", "dl", "bl", "ah", "ch", "dh", "bh"],
    // W: 1
    ["ax", "cx", "dx", "bx", "sp", "bp", "si", "di"],
];

fn get_reg_field_encoding(wide: bool, reg: u8) -> &'static str {
    REG_FIELD_ENCODING[wide as usize][reg as usize]
}

#[bitfield]
#[derive(Debug, PartialEq)]
struct MovRegMem {
    // Byte 0
    pub w: bool,
    pub d: bool,
    #[skip]
    _opcode: B6,
    // Byte 1
    pub reg_mem: B3,
    pub reg: B3,
    pub mode: B2,
    // Byte 2
    pub disp_lo: u8,
    // Byte 3
    pub disp_hi: u8,
}

fn num_bytes_dispersion(mode: u8, reg_mem: u8) -> usize {
    match mode {
        0b00 => {
            if reg_mem == 0b110 {
                2
            } else {
                0
            }
        }
        0b01 => 1,
        0b10 => 2,
        0b11 => 0,
        _ => todo!(),
    }
}

fn get_dispersion_value(wide: bool, disp_lo: u8, disp_hi: u8) -> u16 {
    if !wide && ((disp_lo >> 7) & 1) == 1 {
        // Special sign extend
        u16::from_le_bytes([disp_lo, 0xFF])
    } else {
        u16::from_le_bytes([disp_lo, disp_hi])
    }
}

impl MovRegMem {
    pub const OPCODE: u8 = 0b100010;

    pub fn from_header_bytes(bytes: [u8; 2]) -> Self {
        Self::from_bytes([bytes[0], bytes[1], 0, 0])
    }

    pub fn to_string(&self) -> String {
        let reg = self.reg_decode();
        let reg_mem = self.reg_mem_decode();
        let (src, dest) = if self.d() {
            (reg_mem, reg)
        } else {
            (reg, reg_mem)
        };
        format!("mov {}, {}\t;MovRegMem", dest, src)
    }

    fn num_bytes_dispersion(&self) -> usize {
        num_bytes_dispersion(self.mode(), self.reg_mem())
    }

    fn reg_decode(&self) -> String {
        get_reg_field_encoding(self.w(), self.reg()).into()
    }

    fn get_dispersion_value(&self) -> u16 {
        if self.mode() == 0b10 || (self.mode() == 0b00 && self.reg_mem() == 0b110) {
            // 16 bits for disp
            u16::from_le_bytes([self.disp_lo(), self.disp_hi()])
        } else {
            // 8 bits or fewer
            u16::from_le_bytes([
                self.disp_lo(),
                if (self.disp_lo() & 0x80) == 0x80 {
                    0xFF
                } else {
                    0
                },
            ])
        }
    }

    fn reg_mem_decode(&self) -> String {
        match self.mode() {
            0b00 => {
                if self.reg_mem() == 0b110 {
                    format!("[{}]", self.get_dispersion_value(),)
                } else {
                    format!(
                        "[{}]",
                        EFFECTIVE_ADDR_FIELD_ENCODING[self.reg_mem() as usize]
                    )
                }
            }
            0b10 | 0b01 => format!(
                "[{} + {}]",
                EFFECTIVE_ADDR_FIELD_ENCODING[self.reg_mem() as usize],
                self.get_dispersion_value(),
            ),
            0b11 => get_reg_field_encoding(self.w(), self.reg_mem()).into(),
            _ => panic!("Impossible"),
        }
    }
}

#[bitfield]
#[derive(Debug, PartialEq)]
struct MovImmRegMem {
    // Byte 0
    pub w: bool,
    #[skip]
    _opcode: B7,
    // Byte 1
    pub reg_mem: B3,
    #[skip]
    _reserved: B3,
    pub mode: B2,
    // Bytes 2-5
    pub disp_lo: u8,
    pub disp_hi: u8,
    pub data_lo: u8,
    pub data_hi: u8,
}

impl MovImmRegMem {
    pub const OPCODE: u8 = 0b1100011;

    pub fn from_header_bytes(bytes: [u8; 2]) -> Self {
        Self::from_bytes([bytes[0], bytes[1], 0, 0, 0, 0])
    }

    fn num_bytes_dispersion(&self) -> usize {
        num_bytes_dispersion(self.mode(), self.reg_mem())
    }

    fn num_bytes_data(&self) -> usize {
        1 + if self.w() { 1 } else { 0 }
    }

    fn get_dispersion_value(&self) -> u16 {
        get_dispersion_value(self.w(), self.disp_lo(), self.disp_hi())
    }

    fn reg_mem_decode(&self) -> String {
        match self.mode() {
            0b00 => {
                if self.reg_mem() == 0b110 {
                    format!("[{}]", self.get_dispersion_value(),)
                } else {
                    format!(
                        "[{}]",
                        EFFECTIVE_ADDR_FIELD_ENCODING[self.reg_mem() as usize]
                    )
                }
            }
            0b10 | 0b01 => format!(
                "[{} + {}]",
                EFFECTIVE_ADDR_FIELD_ENCODING[self.reg_mem() as usize],
                self.get_dispersion_value(),
            ),
            0b11 => get_reg_field_encoding(self.w(), self.reg_mem()).into(),
            _ => panic!("Impossible"),
        }
    }

    pub fn to_string(&self) -> String {
        format!(
            "mov {}, {}{}\t;MovImmRegMem",
            self.reg_mem_decode(),
            if self.mode() == 0b00 || self.mode() == 0b01 || self.mode() == 0b10 {
                if self.w() { "word " } else { "byte " }
            } else {
                ""
            },
            u16::from_le_bytes([self.data_lo(), self.data_hi()]),
        )
    }
}

#[bitfield]
#[derive(Debug, PartialEq)]
struct MovImmReg {
    // Byte 0
    pub reg: B3,
    pub w: bool,
    #[skip]
    _opcode: B4,
    // Bytes 1-2
    pub data_lo: u8,
    pub data_hi: u8,
}

impl MovImmReg {
    pub const OPCODE: u8 = 0b1011;

    pub fn from_header_byte(byte: u8) -> Self {
        Self::from_bytes([byte, 0, 0])
    }

    fn num_bytes_data(&self) -> usize {
        1 + if self.w() { 1 } else { 0 }
    }

    fn to_string(&self) -> String {
        format!(
            "mov {}, {}\t;MovImmReg",
            self.dest_decode(),
            u16::from_le_bytes([self.data_lo(), self.data_hi()])
        )
    }

    fn dest_decode(&self) -> &'static str {
        get_reg_field_encoding(self.w(), self.reg())
    }
}

#[allow(dead_code)]
#[bitfield]
#[derive(Debug, PartialEq)]
struct MovAccToFromMem {
    // Byte 0
    pub w: bool,
    pub d: bool,
    #[skip]
    _opcode: B6,
    // Bytes 1-2
    pub addr_lo: u8,
    pub addr_hi: u8,
}

impl MovAccToFromMem {
    pub const OPCODE: u8 = 0b101000;

    pub fn to_string(&self) -> String {
        let acc = (if self.w() { "ax" } else { "al" }).into();
        let mem = format!("[{}]", u16::from_le_bytes([self.addr_lo(), self.addr_hi()]),);
        let (src, dest) = if self.d() { (acc, mem) } else { (mem, acc) };
        format!("mov {}, {}\t;MovAccToFromMem", dest, src)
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

    let expect_next_byte = |byte_stream: &mut Bytes<BufReader<File>>| {
        byte_stream.next().ok_or(io::ErrorKind::NotFound)
    };

    println!("bits 16");

    let matches_opcode = |byte: u8, opcode: u8| (byte >> (8 - opcode.bit_width())) == opcode;

    while let Some(Ok(byte)) = byte_stream.next() {
        if matches_opcode(byte, MovRegMem::OPCODE) {
            let second_byte = expect_next_byte(&mut byte_stream)??;
            let mut mov = MovRegMem::from_header_bytes([byte, second_byte]);

            // Really messy, just make progress
            let num_dispersion_bytes = mov.num_bytes_dispersion();
            if num_dispersion_bytes > 0 {
                let third_byte = expect_next_byte(&mut byte_stream)??;
                mov.set_disp_lo(third_byte);
                if num_dispersion_bytes > 1 {
                    let forth_byte = expect_next_byte(&mut byte_stream)??;
                    mov.set_disp_hi(forth_byte);
                }
            }

            println!("{}", mov.to_string());
        } else if matches_opcode(byte, MovImmRegMem::OPCODE) {
            let second_byte = expect_next_byte(&mut byte_stream)??;
            let mut mov = MovImmRegMem::from_header_bytes([byte, second_byte]);

            // Really messy, just make progress
            let num_dispersion_bytes = mov.num_bytes_dispersion();
            if num_dispersion_bytes > 0 {
                let third_byte = expect_next_byte(&mut byte_stream)??;
                mov.set_disp_lo(third_byte);
                if num_dispersion_bytes > 1 {
                    let forth_byte = expect_next_byte(&mut byte_stream)??;
                    mov.set_disp_hi(forth_byte);
                }
            }

            let num_data_bytes = mov.num_bytes_data();
            if num_data_bytes > 0 {
                let third_byte = expect_next_byte(&mut byte_stream)??;
                mov.set_data_lo(third_byte);
                if num_data_bytes > 1 {
                    let forth_byte = expect_next_byte(&mut byte_stream)??;
                    mov.set_data_hi(forth_byte);
                }
            }

            println!("{}", mov.to_string());
        } else if matches_opcode(byte, MovImmReg::OPCODE) {
            let mut mov = MovImmReg::from_header_byte(byte);

            let num_data_bytes = mov.num_bytes_data();
            if num_data_bytes > 0 {
                let third_byte = expect_next_byte(&mut byte_stream)??;
                mov.set_data_lo(third_byte);
                if num_data_bytes > 1 {
                    let forth_byte = expect_next_byte(&mut byte_stream)??;
                    mov.set_data_hi(forth_byte);
                }
            }
            println!("{}", mov.to_string());
        } else if matches_opcode(byte, MovAccToFromMem::OPCODE) {
            let mov = MovAccToFromMem::from_bytes([
                byte,
                expect_next_byte(&mut byte_stream)??,
                expect_next_byte(&mut byte_stream)??,
            ]);
            println!("{}", mov.to_string());
        } else {
            eprintln!("Unknown header byte: {:08b}", byte);
            process::exit(1);
        }
    }

    Ok(())
}
