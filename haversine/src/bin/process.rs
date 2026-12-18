// use haversine::haversine;
use haversine::json::{parse_json_element, JsonElement};
use haversine::reference;

use clap::Parser;

#[derive(Parser)]
struct Args {
    input_file: String,
    answer_file: Option<String>,
}

fn main() -> std::io::Result<()> {
    let args = Args::parse();

    let input_string = std::fs::read_to_string(args.input_file)?;

    let input = input_string.into_bytes();

    let (json_element, _) = parse_json_element(&input, 0);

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

    println!("Found {num_elements} pairs");
    println!("Sum: {sum:.16}");

    Ok(())
}
