use std::env;
use std::io;
use std::process;

// Want to produce instructions

enum Operation {
    Mov,
    Add,
    Sub,
    Cmp,
    Jnz,
    Je,
    Jl,
    Jle,
    Jb,
    Jbe,
    Jp,
    Jo,
    Js,
    Jnl,
    Jg,
    Jnb,
    Ja,
    Jnp,
    Jno,
    Jns,
    Loop,
    Loopz,
    Loopnz,
    Jcxz,
}

impl Operation {
    fn can_be_signed(&self) -> bool {
        match self {
            Self::Add | Self::Sub | Self::Cmp => true,
            _ => false,
        }
    }
}

impl std::fmt::Display for Operation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let string = match self {
            Self::Mov => "mov",
            Self::Add => "add",
            Self::Sub => "sub",
            Self::Cmp => "cmp",
            Self::Jnz => "jnz",
            Self::Je => "je",
            Self::Jl => "jl",
            Self::Jle => "jle",
            Self::Jb => "jb",
            Self::Jbe => "jbe",
            Self::Jp => "jp",
            Self::Jo => "jo",
            Self::Js => "js",
            Self::Jnl => "jnl",
            Self::Jg => "jg",
            Self::Jnb => "jnb",
            Self::Ja => "ja",
            Self::Jnp => "jnp",
            Self::Jno => "jno",
            Self::Jns => "jns",
            Self::Loop => "loop",
            Self::Loopz => "loopz",
            Self::Loopnz => "loopnz",
            Self::Jcxz => "jcxz",
        };
        write!(f, "{string}")
    }
}

#[repr(u8)]
enum WordRegister {
    Ax = 0b000,
    Cx = 0b001,
    Dx = 0b010,
    Bx = 0b011,
    Sp = 0b100,
    Bp = 0b101,
    Si = 0b110,
    Di = 0b111,
}

impl std::fmt::Display for WordRegister {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let string = match self {
            Self::Ax => "ax",
            Self::Cx => "cx",
            Self::Dx => "dx",
            Self::Bx => "bx",
            Self::Sp => "sp",
            Self::Bp => "bp",
            Self::Si => "si",
            Self::Di => "di",
        };
        write!(f, "{string}")
    }
}

impl TryFrom<u8> for WordRegister {
    // FIXME: Proper error support
    type Error = u8;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            val if val == Self::Ax as u8 => Ok(Self::Ax),
            val if val == Self::Cx as u8 => Ok(Self::Cx),
            val if val == Self::Dx as u8 => Ok(Self::Dx),
            val if val == Self::Bx as u8 => Ok(Self::Bx),
            val if val == Self::Sp as u8 => Ok(Self::Sp),
            val if val == Self::Bp as u8 => Ok(Self::Bp),
            val if val == Self::Si as u8 => Ok(Self::Si),
            val if val == Self::Di as u8 => Ok(Self::Di),
            val => Err(val),
        }
    }
}

#[repr(u8)]
enum ByteRegister {
    Al = 0b000,
    Cl = 0b001,
    Dl = 0b010,
    Bl = 0b011,
    Ah = 0b100,
    Ch = 0b101,
    Dh = 0b110,
    Bh = 0b111,
}

impl TryFrom<u8> for ByteRegister {
    // FIXME: Proper error support
    type Error = u8;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            val if val == Self::Al as u8 => Ok(Self::Al),
            val if val == Self::Cl as u8 => Ok(Self::Cl),
            val if val == Self::Dl as u8 => Ok(Self::Dl),
            val if val == Self::Bl as u8 => Ok(Self::Bl),
            val if val == Self::Ah as u8 => Ok(Self::Ah),
            val if val == Self::Ch as u8 => Ok(Self::Ch),
            val if val == Self::Dh as u8 => Ok(Self::Dh),
            val if val == Self::Bh as u8 => Ok(Self::Bh),
            val => Err(val),
        }
    }
}

impl std::fmt::Display for ByteRegister {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let string = match self {
            Self::Al => "al",
            Self::Cl => "cl",
            Self::Dl => "dl",
            Self::Bl => "bl",
            Self::Ah => "ah",
            Self::Ch => "ch",
            Self::Dh => "dh",
            Self::Bh => "bh",
        };
        write!(f, "{string}")
    }
}

enum Register {
    WR(WordRegister),
    BR(ByteRegister),
}

impl std::fmt::Display for Register {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::WR(reg) => reg.fmt(f),
            Self::BR(reg) => reg.fmt(f),
        }
    }
}

impl Register {
    fn from_bits(value: u8, wide: bool) -> Self {
        if wide {
            Self::WR(WordRegister::try_from(value).expect("TODO Handle errors"))
        } else {
            Self::BR(ByteRegister::try_from(value).expect("TODO Handle errors"))
        }
    }
}

const MEM_MODE_DIRECT_ADDRESS_BITS: u8 = 0b110;

#[repr(u8)]
enum EffectiveAddressReg {
    BxSi = 0b000,
    BxDi = 0b001,
    BpSi = 0b010,
    BpDi = 0b011,
    Si = 0b100,
    Di = 0b101,
    Bp = 0b110,
    Bx = 0b111,
}

impl std::fmt::Display for EffectiveAddressReg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let string = match self {
            Self::BxSi => "bx + si",
            Self::BxDi => "bx + di",
            Self::BpSi => "bp + si",
            Self::BpDi => "bp + di",
            Self::Si => "si",
            Self::Di => "di",
            Self::Bp => "bp",
            Self::Bx => "bx",
        };
        write!(f, "{string}")
    }
}

impl TryFrom<u8> for EffectiveAddressReg {
    // FIXME: Proper error support
    type Error = u8;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            val if val == Self::BxSi as u8 => Ok(Self::BxSi),
            val if val == Self::BxDi as u8 => Ok(Self::BxDi),
            val if val == Self::BpSi as u8 => Ok(Self::BpSi),
            val if val == Self::BpDi as u8 => Ok(Self::BpDi),
            val if val == Self::Si as u8 => Ok(Self::Si),
            val if val == Self::Di as u8 => Ok(Self::Di),
            val if val == Self::Bp as u8 => Ok(Self::Bp),
            val if val == Self::Bx as u8 => Ok(Self::Bx),
            val => Err(val),
        }
    }
}

enum MemoryLocation {
    DirectAddress(u16),
    RegOffset0BitDisp(EffectiveAddressReg),
    RegOffset8BitDisp(EffectiveAddressReg, u8),
    RegOffset16BitDisp(EffectiveAddressReg, u16),
}

impl std::fmt::Display for MemoryLocation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DirectAddress(addr) => write!(f, "[{addr}]"),
            Self::RegOffset0BitDisp(reg) => write!(f, "[{reg}]"),
            Self::RegOffset8BitDisp(reg, addr) => {
                if mask_and_shift(*addr, 1, 7) == 0x1 {
                    write!(f, "[{reg} + {}]", u16::from_le_bytes([*addr, 0xFF]))
                } else {
                    write!(f, "[{reg} + {addr}]")
                }
            }
            Self::RegOffset16BitDisp(reg, addr) => write!(f, "[{reg} + {addr}]"),
        }
    }
}

fn get_u16_from_stream(bytes: &[u8], position: usize) -> u16 {
    let lo_bits = bytes[position];
    let hi_bits = bytes[position + 1];
    u16::from_le_bytes([lo_bits, hi_bits])
}

impl MemoryLocation {
    fn from_bits(value: u8, mode: MemoryMode, bytes: &[u8], position: usize) -> (Self, usize) {
        match mode {
            MemoryMode::MemMode0Bit => {
                if value == MEM_MODE_DIRECT_ADDRESS_BITS {
                    (Self::DirectAddress(get_u16_from_stream(bytes, position)), 2)
                } else {
                    (
                        Self::RegOffset0BitDisp(
                            EffectiveAddressReg::try_from(value).expect("TODO Handle"),
                        ),
                        0,
                    )
                }
            }
            MemoryMode::MemMode8Bit => (
                Self::RegOffset8BitDisp(
                    EffectiveAddressReg::try_from(value).expect("TODO Handle"),
                    bytes[position],
                ),
                1,
            ),
            MemoryMode::MemMode16Bit => (
                Self::RegOffset16BitDisp(
                    EffectiveAddressReg::try_from(value).expect("TODO Handle"),
                    get_u16_from_stream(bytes, position),
                ),
                2,
            ),
            MemoryMode::RegMode => panic!("Not possible, TODO handle error"),
        }
    }
}

enum Operand {
    Reg(Register),
    Mem(MemoryLocation),
    Imm(u16),
    Signed8BitImm(i8),
}

impl std::fmt::Display for Operand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Reg(reg) => reg.fmt(f),
            Self::Mem(mem) => mem.fmt(f),
            Self::Imm(value) => write!(f, "{value}"),
            Self::Signed8BitImm(value) => {
                // +2 is a hack
                if *value >= 0i8 {
                    write!(f, "$ + 2 + {value}")
                } else {
                    let value = value.abs();
                    write!(f, "$ + 2 - {value}")
                }
            }
        }
    }
}

impl Operand {
    fn decode_reg_mem(
        mode: MemoryMode,
        wide: bool,
        reg_mem: u8,
        bytes: &[u8],
        position: usize,
    ) -> (Self, usize) {
        match mode {
            MemoryMode::MemMode0Bit | MemoryMode::MemMode8Bit | MemoryMode::MemMode16Bit => {
                let (mem_location, bytes_read) =
                    MemoryLocation::from_bits(reg_mem, mode, bytes, position);
                (Self::Mem(mem_location), bytes_read)
            }
            MemoryMode::RegMode => (Self::Reg(Register::from_bits(reg_mem, wide)), 0),
        }
    }

    fn from_data_bytes(bytes: &[u8], position: usize, wide: bool, signed: bool) -> (Self, usize) {
        let first_byte = bytes[position];
        let mut bytes_read = 1usize;

        let imm = if wide && !signed {
            let second_byte = bytes[position + bytes_read];
            bytes_read += 1;

            Self::Imm(u16::from_le_bytes([first_byte, second_byte]))
        } else {
            Self::Imm(u16::from_le_bytes([
                first_byte,
                if signed && mask_and_shift(first_byte, 1, 7) == 0x1 {
                    0xFF
                } else {
                    0x00
                },
            ]))
        };

        (imm, bytes_read)
    }
}

#[repr(u8)]
enum MemoryMode {
    MemMode0Bit = 0b00,
    MemMode8Bit = 0b01,
    MemMode16Bit = 0b10,
    RegMode = 0b11,
}

impl TryFrom<u8> for MemoryMode {
    // FIXME: Proper error support
    type Error = u8;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            val if val == Self::MemMode0Bit as u8 => Ok(Self::MemMode0Bit),
            val if val == Self::MemMode8Bit as u8 => Ok(Self::MemMode8Bit),
            val if val == Self::MemMode16Bit as u8 => Ok(Self::MemMode16Bit),
            val if val == Self::RegMode as u8 => Ok(Self::RegMode),
            val => Err(val),
        }
    }
}

struct BinaryInstruction {
    op: Operation,
    dst: Operand,
    src: Operand,
    wide: bool,
}

// TODO: More complex than this
impl std::fmt::Display for BinaryInstruction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (&self.dst, &self.src) {
            (Operand::Mem(_), Operand::Imm(_)) => {
                write!(
                    f,
                    "{} {} {}, {}",
                    self.op,
                    if self.wide { "word" } else { "byte" },
                    self.dst,
                    self.src
                )
            }
            _ => {
                write!(f, "{} {}, {}", self.op, self.dst, self.src)
            }
        }
    }
}

struct UnaryInstruction {
    op: Operation,
    val: Operand,
}

// TODO: More complex than this
impl std::fmt::Display for UnaryInstruction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} {}", self.op, self.val)
    }
}

enum Instruction {
    BI(BinaryInstruction),
    UI(UnaryInstruction),
}

// TODO: More complex than this
impl std::fmt::Display for Instruction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BI(inst) => inst.fmt(f),
            Self::UI(inst) => inst.fmt(f),
        }
    }
}

fn mask_and_shift(byte: u8, width: usize, lowest_bit_index: usize) -> u8 {
    (byte >> lowest_bit_index) & ((1 << width) - 1)
}

fn reg_mem_to_from_reg(bytes: &[u8], position: usize, op: Operation) -> (Instruction, usize) {
    let mut bytes_read = 1usize;
    let initial_byte = bytes[position];
    let destination = mask_and_shift(initial_byte, 1, 1) == 0b1;
    let wide = mask_and_shift(initial_byte, 1, 0) == 0b1;

    // TODO: Bounds check
    let second_byte = bytes[position + bytes_read];
    bytes_read += 1;
    let mode = MemoryMode::try_from(mask_and_shift(second_byte, 2, 6))
        .expect("Shouldn't fail, support error handling later");
    let reg = Operand::Reg(Register::from_bits(mask_and_shift(second_byte, 3, 3), wide));
    let (reg_mem, reg_mem_bytes_read) = Operand::decode_reg_mem(
        mode,
        wide,
        mask_and_shift(second_byte, 3, 0),
        bytes,
        position + bytes_read,
    );

    bytes_read += reg_mem_bytes_read;

    let (dst, src) = if destination {
        (reg, reg_mem)
    } else {
        (reg_mem, reg)
    };

    (
        Instruction::BI(BinaryInstruction { op, dst, src, wide }),
        bytes_read,
    )
}

// Names are bad here
fn imm_to_reg_mem(bytes: &[u8], position: usize, op: Operation) -> (Instruction, usize) {
    let mut bytes_read = 1usize;
    let initial_byte = bytes[position];
    let second_byte = bytes[position + bytes_read];
    bytes_read += 1;

    let signed = mask_and_shift(initial_byte, 1, 1) == 0b1 && op.can_be_signed();
    let wide = mask_and_shift(initial_byte, 1, 0) == 0b1;

    let mode = MemoryMode::try_from(mask_and_shift(second_byte, 2, 6))
        .expect("Shouldn't fail, support error handling later");

    let (reg_mem, reg_mem_bytes_read) = Operand::decode_reg_mem(
        mode,
        wide,
        mask_and_shift(second_byte, 3, 0),
        bytes,
        position + bytes_read,
    );
    bytes_read += reg_mem_bytes_read;

    let (immediate, imm_bytes_read) =
        Operand::from_data_bytes(bytes, position + bytes_read, wide, signed);
    bytes_read += imm_bytes_read;

    (
        Instruction::BI(BinaryInstruction {
            op,
            dst: reg_mem,
            src: immediate,
            wide,
        }),
        bytes_read,
    )
}

// Names are bad here
fn move_imm_to_reg(bytes: &[u8], position: usize) -> (Instruction, usize) {
    let mut bytes_read = 1usize;
    let initial_byte = bytes[position];

    let wide = mask_and_shift(initial_byte, 1, 3) == 0b1;
    let reg = Operand::Reg(Register::from_bits(
        mask_and_shift(initial_byte, 3, 0),
        wide,
    ));

    let (immediate, imm_bytes_read) =
        Operand::from_data_bytes(bytes, position + bytes_read, wide, false);
    bytes_read += imm_bytes_read;

    (
        Instruction::BI(BinaryInstruction {
            op: Operation::Mov,
            dst: reg,
            src: immediate,
            wide,
        }),
        bytes_read,
    )
}

fn imm_to_reg_mem_with_subop(bytes: &[u8], position: usize) -> (Instruction, usize) {
    let second_byte = bytes[position + 1];

    let subop_bits = mask_and_shift(second_byte, 3, 3);
    let op = match subop_bits {
        0b000 => Operation::Add,
        0b101 => Operation::Sub,
        0b111 => Operation::Cmp,
        _ => todo!("Other operation: {subop_bits:03b}"),
    };

    imm_to_reg_mem(bytes, position, op)
}

fn imm_to_accumulator(bytes: &[u8], position: usize, op: Operation) -> (Instruction, usize) {
    let mut bytes_read = 1usize;
    let initial_byte = bytes[position];

    let wide = mask_and_shift(initial_byte, 1, 0) == 0b1;
    let reg = Operand::Reg(if wide {
        Register::WR(WordRegister::Ax)
    } else {
        Register::BR(ByteRegister::Al)
    });

    let (immediate, imm_bytes_read) =
        Operand::from_data_bytes(bytes, position + bytes_read, wide, false);
    bytes_read += imm_bytes_read;

    (
        Instruction::BI(BinaryInstruction {
            op,
            dst: reg,
            src: immediate,
            wide,
        }),
        bytes_read,
    )
}

fn mem_to_from_accumulator(bytes: &[u8], position: usize) -> (Instruction, usize) {
    let mut bytes_read = 1usize;
    let initial_byte = bytes[position];
    let destination = mask_and_shift(initial_byte, 1, 1) == 0b1;
    let wide = mask_and_shift(initial_byte, 1, 0) == 0b1;

    let addr = get_u16_from_stream(bytes, position + bytes_read);
    bytes_read += 2;

    let reg = Operand::Reg(if wide {
        Register::WR(WordRegister::Ax)
    } else {
        Register::BR(ByteRegister::Al)
    });
    let mem = Operand::Mem(MemoryLocation::DirectAddress(addr));

    let (dst, src) = if destination { (mem, reg) } else { (reg, mem) };

    (
        Instruction::BI(BinaryInstruction {
            op: Operation::Mov,
            src,
            dst,
            wide,
        }),
        bytes_read,
    )
}

fn conditional_jmp(bytes: &[u8], position: usize, op: Operation) -> (Instruction, usize) {
    let second_byte = bytes[position + 1];

    let val = Operand::Signed8BitImm(second_byte as i8);

    (Instruction::UI(UnaryInstruction { op, val }), 2)
}

fn decode_at_position(bytes: &[u8], position: usize) -> (Instruction, usize) {
    let initial_byte = bytes[position];
    if mask_and_shift(initial_byte, 6, 2) == 0b100010 {
        reg_mem_to_from_reg(bytes, position, Operation::Mov)
    } else if mask_and_shift(initial_byte, 7, 1) == 0b1100011 {
        imm_to_reg_mem(bytes, position, Operation::Mov)
    } else if mask_and_shift(initial_byte, 6, 2) == 0b101000 {
        mem_to_from_accumulator(bytes, position)
    } else if mask_and_shift(initial_byte, 4, 4) == 0b1011 {
        move_imm_to_reg(bytes, position)
    } else if mask_and_shift(initial_byte, 6, 2) == 0b000000 {
        reg_mem_to_from_reg(bytes, position, Operation::Add)
    } else if mask_and_shift(initial_byte, 6, 2) == 0b001010 {
        reg_mem_to_from_reg(bytes, position, Operation::Sub)
    } else if mask_and_shift(initial_byte, 6, 2) == 0b001110 {
        reg_mem_to_from_reg(bytes, position, Operation::Cmp)
    } else if mask_and_shift(initial_byte, 6, 2) == 0b100000 {
        // Can figure out the operation from the sub-opcode
        imm_to_reg_mem_with_subop(bytes, position)
    } else if mask_and_shift(initial_byte, 7, 1) == 0b0000010 {
        imm_to_accumulator(bytes, position, Operation::Add)
    } else if mask_and_shift(initial_byte, 7, 1) == 0b0010110 {
        imm_to_accumulator(bytes, position, Operation::Sub)
    } else if mask_and_shift(initial_byte, 7, 1) == 0b0011110 {
        imm_to_accumulator(bytes, position, Operation::Cmp)
    } else if initial_byte == 0b01110101 {
        conditional_jmp(bytes, position, Operation::Jnz)
    } else if initial_byte == 0b01110100 {
        conditional_jmp(bytes, position, Operation::Je)
    } else if initial_byte == 0b01111100 {
        conditional_jmp(bytes, position, Operation::Jl)
    } else if initial_byte == 0b01111110 {
        conditional_jmp(bytes, position, Operation::Jle)
    } else if initial_byte == 0b01110010 {
        conditional_jmp(bytes, position, Operation::Jb)
    } else if initial_byte == 0b01110110 {
        conditional_jmp(bytes, position, Operation::Jbe)
    } else if initial_byte == 0b01111010 {
        conditional_jmp(bytes, position, Operation::Jp)
    } else if initial_byte == 0b01110000 {
        conditional_jmp(bytes, position, Operation::Jo)
    } else if initial_byte == 0b01111000 {
        conditional_jmp(bytes, position, Operation::Js)
    } else if initial_byte == 0b01111101 {
        conditional_jmp(bytes, position, Operation::Jnl)
    } else if initial_byte == 0b01111111 {
        conditional_jmp(bytes, position, Operation::Jg)
    } else if initial_byte == 0b01110011 {
        conditional_jmp(bytes, position, Operation::Jnb)
    } else if initial_byte == 0b01110111 {
        conditional_jmp(bytes, position, Operation::Ja)
    } else if initial_byte == 0b01111011 {
        conditional_jmp(bytes, position, Operation::Jnp)
    } else if initial_byte == 0b01110001 {
        conditional_jmp(bytes, position, Operation::Jno)
    } else if initial_byte == 0b01111001 {
        conditional_jmp(bytes, position, Operation::Jns)
    } else if initial_byte == 0b11100010 {
        conditional_jmp(bytes, position, Operation::Loop)
    } else if initial_byte == 0b11100001 {
        conditional_jmp(bytes, position, Operation::Loopz)
    } else if initial_byte == 0b11100000 {
        conditional_jmp(bytes, position, Operation::Loopnz)
    } else if initial_byte == 0b11100011 {
        conditional_jmp(bytes, position, Operation::Jcxz)
    } else {
        todo!("{:08b}", bytes[position])
    }
}

fn main() -> io::Result<()> {
    let filename = env::args_os().nth(1).unwrap_or_else(|| {
        eprintln!("Usage: sim8086 <filename>");
        process::exit(1);
    });

    let bytes = std::fs::read(filename)?;

    let mut position = 0usize;

    println!("bits 16");

    while position < bytes.len() {
        let (inst, bytes_read) = decode_at_position(&bytes, position);

        println!(
            "{inst}\t; Read {bytes_read} bytes : {:X?}",
            &bytes[position..position + bytes_read]
        );

        position += bytes_read;
    }

    Ok(())
}
