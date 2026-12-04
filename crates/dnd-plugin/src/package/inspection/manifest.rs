//! Strict manifest inspection, reusing the canonical identity schema and semantic guard.

use serde_json::{Value, json};

use crate::error::{PluginError, PluginResult};
use crate::meta::MetaSchema;

use super::super::documents::check_manifest_dependencies;
use super::model::{EXECUTABLE_SOURCE_FORMAT, ExecutableManifest, INSPECTION_API_VERSION};
use super::strict_json;
use super::{CLIENT_MODULE, SERVER_MODULE};

pub(super) fn parse(bytes: &[u8]) -> PluginResult<ExecutableManifest> {
    let invalid = |reason: String| PluginError::InvalidManifest { reason };
    let value = strict_json::parse(bytes).map_err(|e| invalid(e.to_string()))?;
    if let Some(format) = value.get("format").and_then(Value::as_u64)
        && format != u64::from(EXECUTABLE_SOURCE_FORMAT)
    {
        return Err(PluginError::UnsupportedFormat {
            format,
            supported: EXECUTABLE_SOURCE_FORMAT,
        });
    }
    MetaSchema::ExecutableManifest
        .check(&value)?
        .map_err(invalid)?;
    let manifest: ExecutableManifest =
        serde_json::from_value(value).map_err(|e| invalid(e.to_string()))?;
    check_manifest_dependencies(&manifest.metadata)?;
    Ok(manifest)
}

/// Extend the trusted embedded schema, never the untrusted document. Identity constraints,
/// labels, dependency bounds and required metadata have one canonical definition.
pub(crate) fn schema(mut base: Value) -> Result<Value, String> {
    base["title"] = json!("dndstudio executable source manifest, inspection profile 3");
    let properties = base
        .get_mut("properties")
        .and_then(Value::as_object_mut)
        .ok_or("manifest schema has no properties")?;
    properties.insert(
        "format".to_owned(),
        json!({ "const": EXECUTABLE_SOURCE_FORMAT }),
    );
    properties.insert("kind".to_owned(), json!({ "const": "content" }));
    properties.insert(
        "apiVersion".to_owned(),
        json!({ "const": INSPECTION_API_VERSION }),
    );
    properties.insert(
        "permissions".to_owned(),
        json!({
            "type": "object", "additionalProperties": false,
            "required": ["network", "storage", "rpc"],
            "properties": {
                "network": { "type": "array", "maxItems": 0 },
                "storage": { "type": "array", "maxItems": 0 },
                "rpc": { "type": "array", "maxItems": 0 }
            }
        }),
    );
    properties.insert(
        "entrypoints".to_owned(),
        json!({
            "type": "object", "additionalProperties": false,
            "required": ["server"],
            "properties": {
                "server": { "const": SERVER_MODULE },
                "client": { "const": CLIENT_MODULE }
            }
        }),
    );
    base.get_mut("required")
        .and_then(Value::as_array_mut)
        .ok_or("manifest schema has no required fields")?
        .extend(["apiVersion", "permissions", "entrypoints"].map(Value::from));
    Ok(base)
}
