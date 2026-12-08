//! The contract as EDN: a writer and a reader over the same JSON value the contract is.
//!
//! EDN (<https://github.com/edn-format/edn>) is the data notation of the Clojure family. The
//! contract stays a JSON document, whose schema is published and from which other languages
//! generate; EDN is a second way to write that one value, so a reader that speaks EDN takes it as
//! maps and keywords. What is written here reads back as the value it was written from:
//!
//! | JSON            | EDN written                                  | EDN read                  |
//! |-----------------|----------------------------------------------|---------------------------|
//! | object          | map; a key is a keyword (`:key`) when it can be one, else a string | map, keyword or string keys |
//! | array           | vector                                       | vector, list or set       |
//! | string          | string                                       | string, or a keyword value as its name |
//! | integer, float  | integer, float (`1.0`, never `1`)            | the same                  |
//! | true, false, null | true, false, nil                           | the same                  |
//!
//! What JSON cannot hold is refused when read, with where: a tagged element (`#inst`), a symbol, a
//! character, a number of arbitrary precision (`1N`, `1M`), a map key that is neither a keyword nor
//! a string, a key or a set member given twice.
//!
//! ```
//! let doc = argenv::document("app@1.0.0", &[]);
//! let text = argenv::edn::write(&doc);
//! assert!(text.starts_with("{:contract_version 1"));
//! assert_eq!(argenv::edn::read(&text), Ok(doc));
//! ```
use serde_json::{Map, Number, Value};

/// `value` as EDN text, ending with a newline. A collection holding no other collection is written
/// on one line; any other has one element per line, aligned under its first.
pub fn write(value: &Value) -> String {
    let mut out = String::new();
    write_value(value, 0, &mut out);
    out.push('\n');
    out
}

/// The JSON value an EDN text holds: exactly one form, with comments, commas and `#_` discards
/// around it.
pub fn read(text: &str) -> Result<Value, EdnError> {
    let mut reader = Reader {
        text,
        at: 0,
        depth: 0,
    };
    reader.skip_blank()?;
    if reader.peek().is_none() {
        return Err(reader.error("there is no form to read"));
    }
    let value = reader.form()?;
    reader.skip_blank()?;
    if reader.peek().is_some() {
        return Err(reader.error("a second form follows the first; a document is one form"));
    }
    Ok(value)
}

/// Why an EDN text was not read: what was wrong, and the byte where it was seen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EdnError {
    /// The byte offset into the text.
    pub at: usize,
    /// What was wrong there.
    pub what: String,
}

impl std::fmt::Display for EdnError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "EDN at byte {}: {}", self.at, self.what)
    }
}

impl std::error::Error for EdnError {}

// ---------------------------------------------------------------------------------------
// writing

/// Write `value`, which starts at column `column` of the current line.
fn write_value(value: &Value, column: usize, out: &mut String) {
    match value {
        Value::Null => out.push_str("nil"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => write_number(n, out),
        Value::String(s) => write_string(s, out),
        Value::Array(items) => {
            let flat = items.iter().all(is_scalar);
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    separate(flat, column + 1, out);
                }
                write_value(item, column + 1, out);
            }
            out.push(']');
        }
        Value::Object(map) => {
            let flat = map.values().all(is_scalar);
            out.push('{');
            for (i, (key, item)) in map.iter().enumerate() {
                if i > 0 {
                    separate(flat, column + 1, out);
                }
                let key = key_text(key);
                out.push_str(&key);
                out.push(' ');
                write_value(item, column + 1 + key.chars().count() + 1, out);
            }
            out.push('}');
        }
    }
}

/// A value written on one line wherever it stands: a scalar, or an empty collection.
fn is_scalar(value: &Value) -> bool {
    match value {
        Value::Array(items) => items.is_empty(),
        Value::Object(map) => map.is_empty(),
        _ => true,
    }
}

fn separate(flat: bool, column: usize, out: &mut String) {
    if flat {
        out.push(' ');
    } else {
        out.push('\n');
        out.extend(std::iter::repeat(' ').take(column));
    }
}

/// A number as JSON writes it, which EDN reads the same: a float keeps a fraction or an exponent
/// (`1.0`, `2.5e-300`), so it reads back as a float.
fn write_number(n: &Number, out: &mut String) {
    out.push_str(&n.to_string());
}

fn write_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// `:key` when `key` can be a keyword, the quoted string otherwise.
fn key_text(key: &str) -> String {
    let mut chars = key.chars();
    let keyword = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | '?' | '!'));
    if keyword {
        format!(":{key}")
    } else {
        let mut out = String::new();
        write_string(key, &mut out);
        out
    }
}

// ---------------------------------------------------------------------------------------
// reading

/// How deep forms may nest, as `serde_json` limits its own reading: past it the text is refused
/// rather than the reader's stack overflowed.
const MAX_DEPTH: usize = 128;

struct Reader<'a> {
    text: &'a str,
    /// The byte offset of the next character.
    at: usize,
    /// How many forms are open around the next one.
    depth: usize,
}

impl Reader<'_> {
    fn peek(&self) -> Option<char> {
        self.text[self.at..].chars().next()
    }

    fn next(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at += c.len_utf8();
        Some(c)
    }

    fn error(&self, what: impl Into<String>) -> EdnError {
        EdnError {
            at: self.at,
            what: what.into(),
        }
    }

    /// Past whitespace (EDN's: space, tab, newline, return, comma), `;` comments and `#_`
    /// discarded forms.
    fn skip_blank(&mut self) -> Result<(), EdnError> {
        loop {
            match self.peek() {
                Some(' ' | '\t' | '\n' | '\r' | ',') => {
                    self.next();
                }
                Some(';') => while self.next().is_some_and(|c| c != '\n') {},
                Some('#') if self.text[self.at..].starts_with("#_") => {
                    self.at += 2;
                    self.nested(|reader| {
                        reader.skip_blank()?;
                        if reader.peek().is_none() {
                            return Err(reader.error("`#_` discards a form, and none follows"));
                        }
                        reader.form()
                    })?;
                }
                _ => return Ok(()),
            }
        }
    }

    /// `read` one level deeper, refused past [`MAX_DEPTH`].
    fn nested<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, EdnError>,
    ) -> Result<T, EdnError> {
        if self.depth == MAX_DEPTH {
            return Err(self.error(format!("forms nest deeper than {MAX_DEPTH}")));
        }
        self.depth += 1;
        let read = read(self);
        self.depth -= 1;
        read
    }

    fn form(&mut self) -> Result<Value, EdnError> {
        self.nested(Self::one_form)
    }

    fn one_form(&mut self) -> Result<Value, EdnError> {
        let start = self.at;
        match self.peek() {
            None => Err(self.error("the text ends where a form was expected")),
            Some('{') => {
                self.next();
                self.map(start)
            }
            Some('[') => {
                self.next();
                self.sequence(']', start).map(Value::Array)
            }
            Some('(') => {
                self.next();
                self.sequence(')', start).map(Value::Array)
            }
            Some('#') => {
                self.next();
                if self.peek() == Some('{') {
                    self.next();
                    self.set(start)
                } else {
                    let tag = self.token();
                    Err(EdnError {
                        at: start,
                        what: format!("a tagged element `#{tag}` has no JSON value"),
                    })
                }
            }
            Some('"') => {
                self.next();
                self.string(start)
            }
            Some(':') => {
                self.next();
                let name = self.token();
                if name.is_empty() {
                    return Err(self.error("a keyword needs a name after `:`"));
                }
                Ok(Value::String(name.to_string()))
            }
            Some('\\') => Err(self.error("a character literal has no JSON value; write a string")),
            Some(c @ (']' | '}' | ')')) => Err(self.error(format!("`{c}` closes nothing"))),
            Some(c) if c.is_ascii_digit() || self.signed_number() => self.number(start),
            Some(_) => match self.token() {
                "nil" => Ok(Value::Null),
                "true" => Ok(Value::Bool(true)),
                "false" => Ok(Value::Bool(false)),
                "" => Err(self.error("this character starts no form")),
                symbol => Err(EdnError {
                    at: start,
                    what: format!(
                        "a symbol `{symbol}` has no JSON value; write a string or a keyword"
                    ),
                }),
            },
        }
    }

    /// `+1`, `-2.5`: a sign directly before a digit.
    fn signed_number(&self) -> bool {
        let mut chars = self.text[self.at..].chars();
        matches!(chars.next(), Some('+' | '-')) && chars.next().is_some_and(|c| c.is_ascii_digit())
    }

    /// The run of symbol characters at the reader, consumed.
    fn token(&mut self) -> &str {
        let start = self.at;
        while self
            .peek()
            .is_some_and(|c| c.is_alphanumeric() || ".*+!-_?$%&=<>/:#'".contains(c))
        {
            self.next();
        }
        &self.text[start..self.at]
    }

    fn sequence(&mut self, close: char, start: usize) -> Result<Vec<Value>, EdnError> {
        let mut items = Vec::new();
        loop {
            self.skip_blank()?;
            match self.peek() {
                None => {
                    return Err(EdnError {
                        at: start,
                        what: format!("this collection is never closed with `{close}`"),
                    })
                }
                Some(c) if c == close => {
                    self.next();
                    return Ok(items);
                }
                Some(_) => items.push(self.form()?),
            }
        }
    }

    fn set(&mut self, start: usize) -> Result<Value, EdnError> {
        let items = self.sequence('}', start)?;
        let mut seen = std::collections::BTreeSet::new();
        for item in &items {
            // Two members are the same value exactly when JSON writes them alike: map keys are
            // kept in order, so equal maps are written alike too.
            if !seen.insert(item.to_string()) {
                return Err(EdnError {
                    at: start,
                    what: format!("this set holds {item} twice"),
                });
            }
        }
        Ok(Value::Array(items))
    }

    fn map(&mut self, start: usize) -> Result<Value, EdnError> {
        let mut map = Map::new();
        loop {
            self.skip_blank()?;
            match self.peek() {
                None => {
                    return Err(EdnError {
                        at: start,
                        what: "this map is never closed with `}`".into(),
                    })
                }
                Some('}') => {
                    self.next();
                    return Ok(Value::Object(map));
                }
                Some(_) => {}
            }
            let key_at = self.at;
            let Value::String(key) = self.form()? else {
                return Err(EdnError {
                    at: key_at,
                    what: "a map key is a keyword or a string, as a JSON key is".into(),
                });
            };
            self.skip_blank()?;
            if matches!(self.peek(), None | Some('}')) {
                return Err(self.error(format!("the key `{key}` has no value")));
            }
            let value = self.form()?;
            if map.insert(key.clone(), value).is_some() {
                return Err(EdnError {
                    at: key_at,
                    what: format!("the key `{key}` is given twice"),
                });
            }
        }
    }

    fn string(&mut self, start: usize) -> Result<Value, EdnError> {
        let mut out = String::new();
        loop {
            match self.next() {
                None => {
                    return Err(EdnError {
                        at: start,
                        what: "this string is never closed with `\"`".into(),
                    })
                }
                Some('"') => return Ok(Value::String(out)),
                Some('\\') => {
                    let escape_at = self.at - 1;
                    let c = match self.next() {
                        Some('"') => '"',
                        Some('\\') => '\\',
                        Some('n') => '\n',
                        Some('t') => '\t',
                        Some('r') => '\r',
                        Some('b') => '\u{8}',
                        Some('f') => '\u{c}',
                        Some('u') => self.unicode(escape_at)?,
                        other => {
                            return Err(EdnError {
                                at: escape_at,
                                what: format!(
                                    "`\\{}` is no escape a string knows",
                                    other.map(String::from).unwrap_or_default()
                                ),
                            })
                        }
                    };
                    out.push(c);
                }
                Some(c) => out.push(c),
            }
        }
    }

    /// The character after `\u`: four hex digits, or two such escapes in a row naming a
    /// surrogate pair (`😀`), as Java and JSON write a character beyond the first plane.
    fn unicode(&mut self, escape_at: usize) -> Result<char, EdnError> {
        let refuse = || EdnError {
            at: escape_at,
            what: "`\\u` takes four hex digits naming a character, or a surrogate pair".into(),
        };
        let first = self.hex4().ok_or_else(refuse)?;
        let code = if (0xD800..0xDC00).contains(&first) {
            if !self.text[self.at..].starts_with("\\u") {
                return Err(refuse());
            }
            self.at += 2;
            let second = self.hex4().ok_or_else(refuse)?;
            if !(0xDC00..0xE000).contains(&second) {
                return Err(refuse());
            }
            0x10000 + ((first - 0xD800) << 10) + (second - 0xDC00)
        } else {
            first
        };
        char::from_u32(code).ok_or_else(refuse)
    }

    /// Four hex digits at the reader, consumed.
    fn hex4(&mut self) -> Option<u32> {
        let hex = self.text.get(self.at..self.at + 4)?;
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        self.at += 4;
        u32::from_str_radix(hex, 16).ok()
    }

    fn number(&mut self, start: usize) -> Result<Value, EdnError> {
        let token = self.token().to_string();
        let refuse = |what: String| EdnError { at: start, what };
        if token.ends_with('N') || token.ends_with('M') {
            return Err(refuse(format!(
                "`{token}` is of arbitrary precision, which JSON does not hold"
            )));
        }
        let number = if token.contains(['.', 'e', 'E']) {
            token.parse::<f64>().ok().and_then(Number::from_f64)
        } else if let Ok(i) = token.parse::<i64>() {
            Some(Number::from(i))
        } else {
            token
                .trim_start_matches('+')
                .parse::<u64>()
                .ok()
                .map(Number::from)
        };
        number
            .map(Value::Number)
            .ok_or_else(|| refuse(format!("`{token}` is not a number JSON holds")))
    }
}
