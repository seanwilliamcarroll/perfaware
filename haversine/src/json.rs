use std::collections::HashMap;

pub enum JsonElement {
    Mapping(HashMap<String, Box<JsonElement>>),
    List(Vec<Box<JsonElement>>),
    F64Value(f64),
}

impl JsonElement {
    pub fn expect_mapping(self) -> HashMap<String, Box<Self>> {
        if let Self::Mapping(mapping) = self {
            mapping
        } else {
            panic!()
        }
    }

    pub fn expect_list(self) -> Vec<Box<Self>> {
        if let Self::List(list) = self {
            list
        } else {
            panic!()
        }
    }

    pub fn expect_float(self) -> f64 {
        if let Self::F64Value(value) = self {
            value
        } else {
            panic!()
        }
    }

    pub fn get_element_from_mapping(key: &str, mapping: &mut HashMap<String, Box<Self>>) -> Self {
        if let Some(entry) = mapping.remove(key) {
            *entry
        } else {
            panic!()
        }
    }
}

fn skip_whitespace(input_bytes: &[u8], position: usize) -> usize {
    let original_position = position;
    let mut position = position;

    while position < input_bytes.len() && input_bytes[position].is_ascii_whitespace() {
        position += 1;
    }

    position - original_position
}

pub fn parse_json_element(input_bytes: &[u8], position: usize) -> (JsonElement, usize) {
    let original_position = position;
    let mut position = position;

    while position < input_bytes.len() {
        match input_bytes[position] {
            b'{' => {
                position += 1;
                let mut elements = HashMap::new();
                while input_bytes[position] != b'}' {
                    let (key, next_element, bytes_read) = parse_json_mapping(input_bytes, position);
                    elements.insert(key, Box::new(next_element));
                    position += bytes_read;
                    position += skip_whitespace(input_bytes, position);
                    if input_bytes[position] == b',' {
                        position += 1;
                        continue;
                    }
                    position += skip_whitespace(input_bytes, position);
                    assert_eq!(input_bytes[position], b'}');
                    position += 1;
                    break;
                }
                return (JsonElement::Mapping(elements), position - original_position);
            }
            b'[' => {
                position += 1;
                let mut elements = vec![];
                while input_bytes[position] != b']' {
                    let (next_element, bytes_read) = parse_json_element(input_bytes, position);
                    elements.push(Box::new(next_element));
                    position += bytes_read;
                    position += skip_whitespace(input_bytes, position);
                    if input_bytes[position] == b',' {
                        position += 1;
                        continue;
                    }
                    position += skip_whitespace(input_bytes, position);
                    assert_eq!(input_bytes[position], b']');
                    position += 1;
                    break;
                }
                return (JsonElement::List(elements), position - original_position);
            }
            byte if byte.is_ascii_whitespace() => {
                position += 1;
            }
            byte if byte.is_ascii_digit() || byte == b'+' || byte == b'-' => {
                return parse_json_float(input_bytes, position);
            }
            byte => todo!("byte: 0x{byte:0X}, '{}'", byte as char),
        }
    }
    panic!()
}

fn parse_json_float(input_bytes: &[u8], position: usize) -> (JsonElement, usize) {
    let original_position = position;
    let mut position = position;

    let mut bytes = vec![];
    while input_bytes[position] != b']'
        && input_bytes[position] != b'}'
        && input_bytes[position] != b','
        && !input_bytes[position].is_ascii_whitespace()
    {
        bytes.push(input_bytes[position]);
        position += 1;
    }

    (
        JsonElement::F64Value(
            str::from_utf8(&bytes)
                .expect("Expect valid")
                .parse::<f64>()
                .expect("Expect valid"),
        ),
        position - original_position,
    )
}

fn parse_json_mapping(input_bytes: &[u8], position: usize) -> (String, JsonElement, usize) {
    let original_position = position;
    let mut position = position;

    let mut key = vec![];

    position += skip_whitespace(input_bytes, position);
    assert_eq!(input_bytes[position], b'"');
    position += 1;
    while position < input_bytes.len() && input_bytes[position] != b'"' {
        key.push(input_bytes[position]);
        if input_bytes[position] == b'\\' {
            position += 2;
            key.push(input_bytes[position - 1]);
        } else {
            position += 1;
        }
    }
    assert_eq!(input_bytes[position], b'"');
    position += 1;

    position += skip_whitespace(input_bytes, position);

    assert_eq!(input_bytes[position], b':');
    position += 1;

    position += skip_whitespace(input_bytes, position);

    let (element, bytes_read) = parse_json_element(input_bytes, position);
    position += bytes_read;
    position += skip_whitespace(input_bytes, position);
    (
        String::from_utf8(key).expect("Should just work"),
        element,
        position - original_position,
    )
}
