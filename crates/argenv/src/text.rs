//! An answer as text: lines a person reads, and `cut`, `grep` and `sort` can take apart.
//!
//! The same value EDN and JSON carry ([`crate::edn`]), written without handwork:
//!
//! - a scalar is its own line (a string as it is, `null` as nothing);
//! - a list is a line per item; a list of maps is a table, its header the keys in the order
//!   they first appear, its columns separated by a tab;
//! - a map is a line per key: the key, a tab, the value.
//!
//! A value inside a line (a cell, a map's value) stays on that line: a nested list or map is
//! written as compact JSON, and tabs and line breaks in a string become spaces. Text is for
//! reading; EDN and JSON keep everything.
use serde_json::Value;

/// `value` as text, each line ended by a line break.
pub fn write(value: &Value) -> String {
    let mut out = String::new();
    match value {
        Value::Null => {}
        Value::Array(items) => {
            if !items.is_empty() && items.iter().all(Value::is_object) {
                table(items, &mut out);
            } else {
                for item in items {
                    line(&[cell(item)], &mut out);
                }
            }
        }
        Value::Object(map) => {
            for (key, value) in map {
                line(&[one_line(key), cell(value)], &mut out);
            }
        }
        Value::String(s) => line(std::slice::from_ref(s), &mut out),
        scalar => line(&[scalar.to_string()], &mut out),
    }
    out
}

fn table(rows: &[Value], out: &mut String) {
    let mut columns: Vec<&str> = Vec::new();
    for row in rows.iter().filter_map(Value::as_object) {
        for key in row.keys() {
            if !columns.contains(&key.as_str()) {
                columns.push(key);
            }
        }
    }
    let header: Vec<String> = columns.iter().map(|c| one_line(c)).collect();
    line(&header, out);
    for row in rows {
        let cells: Vec<String> = columns
            .iter()
            .map(|c| row.get(*c).map(cell).unwrap_or_default())
            .collect();
        line(&cells, out);
    }
}

fn line(cells: &[String], out: &mut String) {
    out.push_str(&cells.join("\t"));
    out.push('\n');
}

/// A value inside a line.
fn cell(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => one_line(s),
        Value::Array(_) | Value::Object(_) => value.to_string(),
        scalar => scalar.to_string(),
    }
}

fn one_line(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}
