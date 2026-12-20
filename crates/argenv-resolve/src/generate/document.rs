//! A published contract document, read once into the [`Surface`] the generators render.
use super::Surface;
use crate::{CommandRecord, Record};
use serde_json::Value;

/// Why a contract document is not a [`Surface`].
///
/// Each says what is wrong with the document and not where it was read from: the caller, which
/// read it, names the file (`{path}: {error}`).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DocumentError {
    /// The text is not JSON.
    Json(String),
    /// The document has no `inputs`.
    MissingInputs,
    /// The `inputs` are not records.
    Inputs(String),
    /// The `commands` are not command records.
    Commands(String),
    /// The document names no program (`source`) and none was given.
    NoProgram,
}

impl std::fmt::Display for DocumentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DocumentError::Json(e) => write!(f, "invalid JSON: {e}"),
            DocumentError::MissingInputs => f.write_str("missing `inputs`"),
            DocumentError::Inputs(e) => write!(f, "cannot read inputs: {e}"),
            DocumentError::Commands(e) => write!(f, "cannot read commands: {e}"),
            DocumentError::NoProgram => {
                f.write_str("the document names no program (`source`); pass --program NAME")
            }
        }
    }
}

impl std::error::Error for DocumentError {}

impl Surface {
    /// The surface a contract document describes, read from its `text` once: its inputs, stamped
    /// with the document's `source` (`origin`, the file's name, when it names none), and its
    /// commands, none when it declares none.
    ///
    /// The program's name and version are the `source`'s, which is `name@version` by convention
    /// (the first input's, as each is stamped); the about line and the date are left empty.
    /// [`Surface::described`] says them, and checks the name.
    pub fn from_document(text: &str, origin: &str) -> Result<Surface, DocumentError> {
        let doc: Value =
            serde_json::from_str(text).map_err(|e| DocumentError::Json(e.to_string()))?;
        let source = doc
            .get("source")
            .and_then(Value::as_str)
            .unwrap_or(origin)
            .to_string();
        let inputs = doc
            .get("inputs")
            .cloned()
            .ok_or(DocumentError::MissingInputs)?;
        let records: Vec<Record> =
            serde_json::from_value(inputs).map_err(|e| DocumentError::Inputs(e.to_string()))?;
        let records: Vec<Record> = records
            .into_iter()
            .map(|mut r| {
                r.source.get_or_insert_with(|| source.clone());
                r
            })
            .collect();
        let commands: Vec<CommandRecord> = match doc.get("commands") {
            None => Vec::new(),
            Some(commands) => serde_json::from_value(commands.clone())
                .map_err(|e| DocumentError::Commands(e.to_string()))?,
        };
        let source = records
            .first()
            .and_then(|r| r.source.clone())
            .unwrap_or_default();
        let (name, version) = source.split_once('@').unwrap_or((source.as_str(), ""));
        Ok(Surface {
            name: name.to_string(),
            version: version.to_string(),
            about: String::new(),
            date: String::new(),
            records,
            commands,
        })
    }

    /// This surface, with what its caller says of it: the `program` name, when given, in place
    /// of the document's; the `about` line and the man page `date`, empty when not given.
    /// [`DocumentError::NoProgram`] when it ends with no name at all.
    pub fn described(
        self,
        program: Option<String>,
        about: Option<String>,
        date: Option<String>,
    ) -> Result<Surface, DocumentError> {
        let surface = Surface {
            name: program.unwrap_or(self.name),
            about: about.unwrap_or_default(),
            date: date.unwrap_or_default(),
            ..self
        };
        if surface.name.is_empty() {
            return Err(DocumentError::NoProgram);
        }
        Ok(surface)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOCUMENT: &str = r#"{
        "contract_version": 1, "source": "app@1.2",
        "inputs": [{ "key": "force", "type": "bool", "arg": { "long": "force", "arity": 0 } }],
        "commands": [{ "name": "run", "summary": "Run it." }]
    }"#;

    #[test]
    fn a_document_is_read_once_into_its_program() {
        let surface = Surface::from_document(DOCUMENT, "app.json").unwrap();
        assert_eq!(
            (surface.name.as_str(), surface.version.as_str()),
            ("app", "1.2")
        );
        assert_eq!(surface.records[0].source.as_deref(), Some("app@1.2"));
        assert_eq!(surface.commands[0].name, "run");
        assert_eq!((surface.about.as_str(), surface.date.as_str()), ("", ""));
    }

    #[test]
    fn a_document_without_a_source_is_named_by_where_it_was_read() {
        let text = DOCUMENT.replace(r#""source": "app@1.2","#, "");
        let surface = Surface::from_document(&text, "app.json").unwrap();
        assert_eq!(surface.name, "app.json");
        assert_eq!(surface.records[0].source.as_deref(), Some("app.json"));
    }

    #[test]
    fn what_is_wrong_with_a_document_is_said_without_its_file() {
        let read = |text: &str| {
            Surface::from_document(text, "x.json")
                .unwrap_err()
                .to_string()
        };
        assert!(read("not json").starts_with("invalid JSON: "));
        assert_eq!(read(r#"{"contract_version": 1}"#), "missing `inputs`");
        assert!(read(r#"{"inputs": 3}"#).starts_with("cannot read inputs: "));
        let bad = DOCUMENT.replace(r#"[{ "name": "run", "summary": "Run it." }]"#, "3");
        assert!(read(&bad).starts_with("cannot read commands: "));
    }

    #[test]
    fn a_surface_needs_a_name_and_takes_what_the_caller_says() {
        let nameless = Surface::from_document(r#"{"inputs": []}"#, "").unwrap();
        assert_eq!(
            nameless.clone().described(None, None, None),
            Err(DocumentError::NoProgram)
        );
        let named = nameless
            .described(Some("mine".into()), Some("does things".into()), None)
            .unwrap();
        assert_eq!(
            (
                named.name.as_str(),
                named.about.as_str(),
                named.date.as_str()
            ),
            ("mine", "does things", "")
        );
    }
}
