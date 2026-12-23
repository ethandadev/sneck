//! One way to write a value as bytes, so that equal values have equal hashes
//! and different values never share one.
//!
//! Every value starts with a letter for its type, and everything of varying
//! length starts with its length as eight bytes, highest first:
//!
//! | Value | Bytes |
//! |---|---|
//! | null, false, true | `n`, `f`, `t` |
//! | whole number | `i`, length, decimal digits |
//! | fraction | `d`, the eight bytes of the 64-bit float |
//! | text | `s`, length, UTF-8 |
//! | list | `l`, count, the values |
//! | object | `m`, count, then for each key in byte order the key as text and its value |

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

/// Hashes a value of our own. `purpose` keeps the hashes of different uses
/// apart. Raise the number in it when the meaning of a field changes.
///
/// Panics if the value cannot be written as JSON, which happens only to a map
/// whose keys are neither text nor numbers.
pub fn hash(purpose: &str, value: &impl Serialize) -> [u8; 32] {
    let value = serde_json::to_value(value).expect("every map key is text or a number");
    let mut hash = Sha256::new();
    hash.update(encode(&Value::String(purpose.to_owned())));
    hash.update(encode(&value));
    hash.finalize().into()
}

pub fn encode(value: &Value) -> Vec<u8> {
    let mut bytes = Vec::new();
    write(value, &mut bytes);
    bytes
}

fn write(value: &Value, out: &mut Vec<u8>) {
    match value {
        Value::Null => out.push(b'n'),
        Value::Bool(false) => out.push(b'f'),
        Value::Bool(true) => out.push(b't'),
        Value::Number(number) => match number.as_f64() {
            Some(float) if number.is_f64() => {
                out.push(b'd');
                out.extend(float.to_be_bytes());
            }
            _ => write_text(b'i', &number.to_string(), out),
        },
        Value::String(text) => write_text(b's', text, out),
        Value::Array(items) => {
            write_length(b'l', items.len(), out);
            for item in items {
                write(item, out);
            }
        }
        Value::Object(map) => {
            // Another crate can switch serde_json to insertion order.
            let mut entries: Vec<_> = map.iter().collect();
            entries.sort_unstable_by_key(|(key, _)| key.as_bytes());
            write_length(b'm', entries.len(), out);
            for (key, value) in entries {
                write_text(b's', key, out);
                write(value, out);
            }
        }
    }
}

fn write_text(kind: u8, text: &str, out: &mut Vec<u8>) {
    write_length(kind, text.len(), out);
    out.extend(text.as_bytes());
}

fn write_length(kind: u8, length: usize, out: &mut Vec<u8>) {
    out.push(kind);
    out.extend((length as u64).to_be_bytes());
}
