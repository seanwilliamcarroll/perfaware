use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;

use sim8086::decode::decode;
use sim8086::simulator::Simulator;

/// Decode an 8086 binary and print it as NASM assembly.
#[derive(Parser)]
struct Args {
    /// The assembled 8086 program to read.
    filename: PathBuf,

    /// Execute the program (not implemented yet; currently does nothing).
    #[arg(long)]
    exec: bool,

    /// Dump the program to memory
    #[arg(long)]
    dump: bool,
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
        let mut sim = Simulator::default();
        while (sim.instruction_pointer() as usize) < bytes.len() {
            match decode(&bytes, sim.instruction_pointer() as usize) {
                Ok(inst) => {
                    print!("{inst}\t");
                    sim.execute_inst(&inst);
                    println!();
                }
                Err(err) => {
                    eprintln!("error: {err}");
                    return ExitCode::FAILURE;
                }
            }
        }
        println!();
        sim.print();
        if args.dump {
            fs::write("output.data", sim.memory).expect("bad write");
        }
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
