use std::env;
use std::fs;
use std::process::ExitCode;

use sim8086::decode::decode;

fn main() -> ExitCode {
    let Some(filename) = env::args_os().nth(1) else {
        eprintln!("Usage: sim8086 <filename>");
        return ExitCode::FAILURE;
    };

    let bytes = match fs::read(&filename) {
        Ok(bytes) => bytes,
        Err(err) => {
            eprintln!("error: can't read {}: {err}", filename.to_string_lossy());
            return ExitCode::FAILURE;
        }
    };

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

    ExitCode::SUCCESS
}
