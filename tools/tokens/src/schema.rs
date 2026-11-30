//! Schema loading and validation (feature 009 T013).
//!
//! The schema file is `specs/009-design-system/contracts/tokens.schema.json`, embedded at build
//! time. Its root is a `oneOf` (catalog | tokens); the file name tells us which branch to
//! validate against, so errors point at the real problem instead of "no branch matched".

use crate::model::{Catalog, Tokens};
use serde_json::Value;
use std::path::Path;

pub const SCHEMA_JSON: &str = include_str!("../../../specs/009-design-system/contracts/tokens.schema.json");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Catalog,
    Tokens,
}

impl Kind {
    fn branch(self) -> usize {
        match self {
            Kind::Catalog => 0,
            Kind::Tokens => 1,
        }
    }
}

/// The root schema narrowed to one branch (keeps `$defs`, `$schema`, `$id`).
fn branch_schema(kind: Kind) -> Result<Value, String> {
    let root: Value = serde_json::from_str(SCHEMA_JSON).map_err(|e| format!("schema is not JSON: {e}"))?;
    let branch = root["oneOf"][kind.branch()].clone();
    let mut out = serde_json::Map::new();
    for key in ["$schema", "$id", "$defs"] {
        if let Some(v) = root.get(key) {
            out.insert(key.to_string(), v.clone());
        }
    }
    match branch {
        Value::Object(m) => out.extend(m),
        _ => return Err("schema has no oneOf branch for this file".to_string()),
    }
    Ok(Value::Object(out))
}

/// Validates `instance` against the schema branch for `kind`. Errors list JSON pointers.
pub fn validate(kind: Kind, instance: &Value) -> Result<(), Vec<String>> {
    let schema = branch_schema(kind).map_err(|e| vec![e])?;
    let validator = jsonschema::validator_for(&schema).map_err(|e| vec![format!("schema does not compile: {e}")])?;
    let errors: Vec<String> = validator
        .iter_errors(instance)
        .map(|e| {
            let at = e.instance_path().to_string();
            format!("{}: {e}", if at.is_empty() { "(root)" } else { &at })
        })
        .collect();
    if errors.is_empty() { Ok(()) } else { Err(errors) }
}

fn read_json(path: &Path) -> Result<Value, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: not valid JSON: {e}", path.display()))
}

fn join(path: &Path, errs: Vec<String>) -> String {
    format!("{} does not match the schema:\n  {}", path.display(), errs.join("\n  "))
}

/// Parses and validates catalog text (used by tests and by `--previous`).
pub fn parse_catalog(text: &str) -> Result<Catalog, Vec<String>> {
    let v: Value = serde_json::from_str(text).map_err(|e| vec![format!("not valid JSON: {e}")])?;
    validate(Kind::Catalog, &v)?;
    serde_json::from_value(v).map_err(|e| vec![e.to_string()])
}

/// Parses and validates tokens text.
pub fn parse_tokens(text: &str) -> Result<Tokens, Vec<String>> {
    let v: Value = serde_json::from_str(text).map_err(|e| vec![format!("not valid JSON: {e}")])?;
    validate(Kind::Tokens, &v)?;
    let t: Tokens = serde_json::from_value(v).map_err(|e| vec![e.to_string()])?;
    t.check_generator_inputs().map_err(|e| vec![e])?;
    Ok(t)
}

pub fn load_catalog(path: &Path) -> Result<Catalog, String> {
    let v = read_json(path)?;
    validate(Kind::Catalog, &v).map_err(|e| join(path, e))?;
    serde_json::from_value(v).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn load_tokens(path: &Path) -> Result<Tokens, String> {
    let v = read_json(path)?;
    validate(Kind::Tokens, &v).map_err(|e| join(path, e))?;
    let t: Tokens = serde_json::from_value(v).map_err(|e| format!("{}: {e}", path.display()))?;
    t.check_generator_inputs()?;
    Ok(t)
}
