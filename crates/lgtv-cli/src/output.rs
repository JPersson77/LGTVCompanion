//! Printing command results in the format chosen by `-output` / `-od` / `-of` / `-ok`.

use lgtv_core::command::OutputFormat;
use lgtv_core::tools::stringsplit;
use serde::Serialize;
use serde_json::Value;

// PORT-NOTE: C++ std::cout in text mode writes "\r\n" on Windows when stdout is
// redirected to a file or pipe; Rust writes "\n" everywhere.
// PORT-NOTE: number formatting can differ from nlohmann in rare cases (e.g. 1e21 vs
// 1e+21). The TV sends integers and strings, so this shouldn't show up in practice.

#[derive(Debug, Clone, Copy, PartialEq)]
enum Mode {
    Default,
    Friendly,
    Field,
}

/// The current output settings, which apply to every later command.
///
/// Port of: LGTV Companion Console/Console.cpp main() (json_output_type, field)
#[derive(Debug)]
pub struct Output {
    mode: Mode,
    field: String,
}

impl Output {
    pub fn new() -> Self {
        Output {
            mode: Mode::Default,
            field: String::new(),
        }
    }

    pub fn set_format(&mut self, format: &OutputFormat) {
        match format {
            OutputFormat::Default => self.mode = Mode::Default,
            OutputFormat::Friendly => self.mode = Mode::Friendly,
            OutputFormat::Key(key) => {
                // C++ passes "JSON_OUTPUT_FIELD <key>" around as text and splits it at
                // spaces again, so only the first word of the key is used, and an
                // empty key leaves the output settings unchanged.
                // PORT-NOTE: C++ detects that marker by searching every result for the
                // text "JSON_OUTPUT_FIELD", so a TV reply containing that text would
                // be mistaken for -ok. Typed commands can't have that problem.
                let words = stringsplit(&format!("JSON_OUTPUT_FIELD {key}"), " ");
                if words.len() > 1 {
                    self.field = words[1].clone();
                    self.mode = Mode::Field;
                }
            }
        }
    }

    /// The text printed for one command result, including the final newline.
    pub fn render(&self, result: &str) -> String {
        let mut text = match self.mode {
            Mode::Default => result.to_string(),
            Mode::Friendly => match serde_json::from_str::<Value>(result) {
                Ok(json) => pretty(&json),
                Err(_) => result.to_string(),
            },
            Mode::Field if self.field.is_empty() => r#"{"error":"Invalid field. "}"#.to_string(),
            Mode::Field => match serde_json::from_str::<Value>(result) {
                Ok(json) => {
                    let mut found = Vec::new();
                    iterate_json_keys(&json, &self.field, &mut found);
                    found.join("\n")
                }
                Err(_) => r#"{"error":"Unknown error when iterating JSON. "}"#.to_string(),
            },
        };
        text.push('\n');
        text
    }
}

/// JSON with 4-space indentation, like nlohmann's `std::setw(4) << json`.
pub fn pretty(json: &Value) -> String {
    let mut buffer = Vec::new();
    let formatter = serde_json::ser::PrettyFormatter::with_indent(b"    ");
    let mut serializer = serde_json::Serializer::with_formatter(&mut buffer, formatter);
    json.serialize(&mut serializer)
        .expect("serialising a JSON value to memory can't fail");
    String::from_utf8(buffer).expect("serde_json writes UTF-8")
}

/// Collect (as compact JSON) every value whose key is `key`, searching nested
/// objects and arrays depth-first, in key order.
///
/// Port of: LGTV Companion Console/Console.cpp iterateJsonKeys()
fn iterate_json_keys(json: &Value, key: &str, found: &mut Vec<String>) {
    match json {
        Value::Object(map) => {
            for (k, value) in map {
                if k == key {
                    found.push(value.to_string());
                }
                if value.is_object() || value.is_array() {
                    iterate_json_keys(value, key, found);
                }
            }
        }
        Value::Array(list) => {
            for element in list {
                if element.is_object() || element.is_array() {
                    iterate_json_keys(element, key, found);
                }
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RESULT: &str = r#"{"Device1":{"payload":{"settings":{"backlight":"80"},"returnValue":true}},"Device2":{"error":"x"}}"#;

    #[test]
    fn default_prints_unchanged() {
        assert_eq!(Output::new().render(RESULT), format!("{RESULT}\n"));
    }

    #[test]
    fn friendly_uses_four_spaces() {
        let mut out = Output::new();
        out.set_format(&OutputFormat::Friendly);
        assert_eq!(
            out.render(r#"{"Device1":{"error":"x","list":[1,{}],"empty":[]}}"#),
            "{\n    \"Device1\": {\n        \"empty\": [],\n        \"error\": \"x\",\n        \"list\": [\n            1,\n            {}\n        ]\n    }\n}\n"
        );
        // not JSON (e.g. the help text): printed as is
        assert_eq!(out.render("plain text"), "plain text\n");
    }

    #[test]
    fn key_filter() {
        let mut out = Output::new();
        out.set_format(&OutputFormat::Key("backlight".into()));
        assert_eq!(out.render(RESULT), "\"80\"\n");
        out.set_format(&OutputFormat::Key("error".into()));
        assert_eq!(
            out.render(r#"{"a":{"error":1},"b":[{"error":"two"}]}"#),
            "1\n\"two\"\n"
        );
        assert_eq!(out.render(r#"{"nothing":1}"#), "\n");
        assert_eq!(
            out.render("not json"),
            "{\"error\":\"Unknown error when iterating JSON. \"}\n"
        );
    }

    #[test]
    fn key_marker_quirks() {
        let mut out = Output::new();
        // only the first word of the key is used
        out.set_format(&OutputFormat::Key("backlight extra".into()));
        assert_eq!(out.render(RESULT), "\"80\"\n");
        // an empty key changes nothing
        let mut out = Output::new();
        out.set_format(&OutputFormat::Key(String::new()));
        assert_eq!(out.render(RESULT), format!("{RESULT}\n"));
        // a key of two quote characters gives an empty field
        out.set_format(&OutputFormat::Key("\"\"".into()));
        assert_eq!(out.render(RESULT), "{\"error\":\"Invalid field. \"}\n");
    }
}
