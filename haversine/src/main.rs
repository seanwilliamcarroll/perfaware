use std::fs::File;
use std::io::{BufWriter, Write};

use clap::Parser;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

const X_RANGE_LO: f64 = -180.0;
const X_RANGE_HI: f64 = 180.0;
const Y_RANGE_LO: f64 = -90.0;
const Y_RANGE_HI: f64 = 90.0;

const X_RANGE: (f64, f64) = (X_RANGE_LO, X_RANGE_HI);
const Y_RANGE: (f64, f64) = (Y_RANGE_LO, Y_RANGE_HI);

#[derive(Parser)]
struct Args {
    seed: u64,
    count: u64,
    #[arg(long)]
    cluster: bool,
}

fn generate_random_range(rng: &mut StdRng, range_lo: f64, range_hi: f64, width: f64) -> (f64, f64) {
    let anchor = rng.random_range(range_lo..range_hi);
    (anchor - width, anchor + width)
}

fn main() -> std::io::Result<()> {
    let args = Args::parse();
    let mut rng = StdRng::seed_from_u64(args.seed);

    let file = File::create("pairs.json")?;

    let mut writer = BufWriter::new(file);

    writeln!(writer, "{{ \"pairs\": [")?;

    let (x0_range_low, x0_range_high) = if args.cluster {
        generate_random_range(&mut rng, -160.0, 160.0, 10.0)
    } else {
        X_RANGE
    };
    let (x1_range_low, x1_range_high) = if args.cluster {
        generate_random_range(&mut rng, -160.0, 160.0, 10.0)
    } else {
        X_RANGE
    };
    let (y0_range_low, y0_range_high) = if args.cluster {
        generate_random_range(&mut rng, -70.0, 70.0, 10.0)
    } else {
        Y_RANGE
    };
    let (y1_range_low, y1_range_high) = if args.cluster {
        generate_random_range(&mut rng, -70.0, 70.0, 10.0)
    } else {
        Y_RANGE
    };

    for index in 0..args.count {
        let x0 = rng.random_range(x0_range_low..x0_range_high);
        let y0 = rng.random_range(y0_range_low..y0_range_high);
        let x1 = rng.random_range(x1_range_low..x1_range_high);
        let y1 = rng.random_range(y1_range_low..y1_range_high);
        write!(
            writer,
            "    {{\"x0\": {x0},\"y0\": {y0},\"x1\": {x1},\"y1\": {y1}}}"
        )?;
        if index != args.count - 1 {
            write!(writer, ",")?;
        }
        writeln!(writer)?;
    }

    writeln!(writer, "]}}")?;

    Ok(())
}
