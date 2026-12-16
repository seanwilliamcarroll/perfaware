fn square(input: f64) -> f64 {
    input * input
}

fn radians_from_degrees(degrees: f64) -> f64 {
    0.01745329251994329577 * degrees
}

pub fn reference_haversine(x0: f64, y0: f64, x1: f64, y1: f64) -> f64 {
    let lat1: f64 = y0;
    let lat2: f64 = y1;
    let lon1: f64 = x0;
    let lon2: f64 = x1;

    let d_lat: f64 = radians_from_degrees(lat2 - lat1);
    let d_lon: f64 = radians_from_degrees(lon2 - lon1);
    let lat1: f64 = radians_from_degrees(lat1);
    let lat2: f64 = radians_from_degrees(lat2);

    let a: f64 =
        square((d_lat / 2.0).sin()) + lat1.cos() * lat2.cos() * square((d_lon / 2.0).sin());
    let c: f64 = 2.0 * (a.sqrt().asin());

    let result: f64 = 6372.8 * c;
    result
}
