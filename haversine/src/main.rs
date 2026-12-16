use std::fs::File;
use std::io::{BufWriter, Write};

use clap::Parser;
use rand::rngs::StdRng;
use rand::{RngExt, SeedableRng};

#[derive(Parser)]
struct Args {
    seed: u64,
    count: u64,
    #[arg(long)]
    cluster: bool,
}

struct SurfacePoint {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

fn generate_lat_lon_pair(
    rng: &mut StdRng,
    x_range_low: f64,
    x_range_high: f64,
    y_range_low: f64,
    y_range_high: f64,
) -> SurfacePoint {
    SurfacePoint {
        x0: rng.random_range(x_range_low..x_range_high),
        y0: rng.random_range(y_range_low..y_range_high),
        x1: rng.random_range(x_range_low..x_range_high),
        y1: rng.random_range(y_range_low..y_range_high),
    }
}

fn main() -> std::io::Result<()> {
    let args = Args::parse();
    let mut rng = StdRng::seed_from_u64(args.seed);

    let file = File::create("pairs.json")?;

    let mut writer = BufWriter::new(file);

    writeln!(writer, "{{ \"pairs\": [")?;

    let (x_range_low, x_range_high) = if args.cluster {
        todo!()
    } else {
        (-180.0, 180.0)
    };
    let (y_range_low, y_range_high) = if args.cluster { todo!() } else { (-90.0, 90.0) };

    for index in 0..args.count {
        let SurfacePoint { x0, y0, x1, y1 } = generate_lat_lon_pair(
            &mut rng,
            x_range_low,
            x_range_high,
            y_range_low,
            y_range_high,
        );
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
