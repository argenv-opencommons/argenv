//! boon, a JSON Schema engine of its own, so a schema is not judged by the code that made it.
//! Shared by the tests that hold a schema to what a foreign engine does with it.
use serde_json::Value;

/// `schema` compiled by boon, which checks it against its own draft's metaschema first.
pub fn compile(schema: &Value) -> Result<(boon::Schemas, boon::SchemaIndex), String> {
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    compiler
        .add_resource("urn:argenv:schema", schema.clone())
        .map_err(|e| e.to_string())?;
    let index = compiler
        .compile("urn:argenv:schema", &mut schemas)
        .map_err(|e| e.to_string())?;
    Ok((schemas, index))
}

/// `instance` validated against `schema`, the refusal in words when it does not conform.
pub fn conforms(schema: &Value, instance: &Value) -> Result<(), String> {
    let (schemas, index) = compile(schema)?;
    schemas.validate(instance, index).map_err(|e| e.to_string())
}
