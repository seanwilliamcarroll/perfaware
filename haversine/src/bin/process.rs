use haversine::json::{parse_json_element, JsonElement};
use haversine::reference;

use clap::Parser;

#[derive(Parser)]
struct Args {
    input_file: String,
    answer_file: Option<String>,
}

fn get_timestamp_and_coreid() -> (u64, u32) {
    unsafe {
        let mut coreid: u32 = 0;
        let coreid_ptr: *mut u32 = &mut coreid;
        let out = core::arch::x86_64::__rdtscp(coreid_ptr);
        (out, *coreid_ptr)
    }
}

fn main() -> std::io::Result<()> {
    let (start_ts, start_coreid) = get_timestamp_and_coreid();

    let args = Args::parse();

    let (after_args_ts, after_args_coreid) = get_timestamp_and_coreid();

    let input_string = std::fs::read_to_string(args.input_file)?;

    let (after_read_ts, after_read_coreid) = get_timestamp_and_coreid();

    let input = input_string.into_bytes();

    let (json_element, _) = parse_json_element(&input, 0);

    let (after_parse_ts, after_parse_coreid) = get_timestamp_and_coreid();

    let mut sum = 0.0f64;

    let mut mapping = json_element.expect_mapping();
    let listing = JsonElement::get_element_from_mapping("pairs", &mut mapping).expect_list();
    let num_elements = listing.len();
    let sum_coefficient = 1.0 / (num_elements as f64);
    for element in listing {
        let element = *element;
        let mut inner_mapping = element.expect_mapping();
        let x0 = JsonElement::get_element_from_mapping("x0", &mut inner_mapping).expect_float();
        let y0 = JsonElement::get_element_from_mapping("y0", &mut inner_mapping).expect_float();
        let x1 = JsonElement::get_element_from_mapping("x1", &mut inner_mapping).expect_float();
        let y1 = JsonElement::get_element_from_mapping("y1", &mut inner_mapping).expect_float();
        sum += sum_coefficient * reference::reference_haversine(x0, y0, x1, y1);
    }

    let (after_sum_ts, after_sum_coreid) = get_timestamp_and_coreid();

    println!("Found {num_elements} pairs");
    println!("Sum: {sum:.16}");

    println!();
    println!("--------------------------------------------------------------------------------");

    println!("COREIDs: 0x{start_coreid:08X} -> 0x{after_args_coreid:08X} -> 0x{after_read_coreid:08X} -> 0x{after_parse_coreid:08X} -> 0x{after_sum_coreid:08X}");
    println!("Initial timestamp: {start_ts:>20}");
    println!("Final timestamp  : {after_sum_ts:>20}");
    let total_diff = after_sum_ts - start_ts;
    println!("Total diff       : {total_diff:>20}");
    let total_diff = total_diff as f64;

    println!();
    println!("--------------------------------------------------------------------------------");

    println!(
        "Parse args: {:>15}\t{:>3.2}%",
        (after_args_ts - start_ts),
        100.0 * (after_args_ts - start_ts) as f64 / total_diff,
    );

    println!(
        "Read      : {:>15}\t{:>3.2}%",
        (after_read_ts - after_args_ts),
        100.0 * (after_read_ts - after_args_ts) as f64 / total_diff,
    );

    println!(
        "Parse json: {:>15}\t{:>3.2}%",
        (after_parse_ts - after_read_ts),
        100.0 * (after_parse_ts - after_read_ts) as f64 / total_diff,
    );

    println!(
        "Process   : {:>15}\t{:>3.2}%",
        (after_sum_ts - after_parse_ts),
        100.0 * (after_sum_ts - after_parse_ts) as f64 / total_diff,
    );

    println!();
    println!("--------------------------------------------------------------------------------");

    Ok(())
}
