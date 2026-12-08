//! The help text a contract implies: its inputs by group, each with its signature and summary.
use crate::Record;
use std::collections::BTreeMap;

/// The usage text for `records`: each group, in name order, under its name in capitals; each
/// input on one line, its signature (or, for an input without an argument form, its variable
/// names) padded to 30 columns, then its summary.
pub fn usage(records: &[Record]) -> String {
    let mut groups: BTreeMap<String, Vec<&Record>> = BTreeMap::new();
    for r in records {
        groups
            .entry(r.group.clone().unwrap_or_else(|| "options".into()))
            .or_default()
            .push(r);
    }
    let mut out = String::new();
    for (group, records) in groups {
        out.push_str(&format!("\n{}\n", group.to_uppercase()));
        for r in records {
            let signature = match r.usage() {
                s if s.is_empty() => r.env_names().join(", "),
                s => s,
            };
            let summary = r.summary.as_deref().unwrap_or("");
            out.push_str(&format!("    {signature:<30} {summary}\n"));
        }
    }
    out
}
