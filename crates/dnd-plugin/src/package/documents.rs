//! Parsing and semantic validation of package JSON documents.

use std::collections::{BTreeMap, BTreeSet};

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::error::{PluginError, PluginResult};
use crate::meta::MetaSchema;
use crate::model::{Compendium, LayoutNode, Manifest, PLUGIN_FORMAT, SystemRules};
use crate::sheet;

use super::SystemPackage;
use super::names::SYSTEM_FILE;

pub(super) fn parse_manifest(bytes: &[u8]) -> PluginResult<Manifest> {
    let invalid = |reason: String| PluginError::InvalidManifest { reason };
    let value: Value = serde_json::from_slice(bytes).map_err(|e| invalid(e.to_string()))?;
    // A newer format gets its own error ("update the app"), not a list of schema violations.
    if let Some(format) = value.get("format").and_then(Value::as_u64)
        && !(1..=u64::from(PLUGIN_FORMAT)).contains(&format)
    {
        return Err(PluginError::UnsupportedFormat {
            format,
            supported: PLUGIN_FORMAT,
        });
    }
    MetaSchema::Manifest.check(&value)?.map_err(invalid)?;
    let manifest: Manifest = serde_json::from_value(value).map_err(|e| invalid(e.to_string()))?;
    check_manifest_dependencies(&manifest)?;
    Ok(manifest)
}

pub(super) fn check_manifest_dependencies(manifest: &Manifest) -> PluginResult<()> {
    if manifest.dependencies.contains_key(&manifest.id) {
        return Err(PluginError::InvalidManifest {
            reason: "a plugin cannot depend on itself".to_owned(),
        });
    }
    Ok(())
}

pub(super) fn parse_system(
    bytes: &[u8],
    sheets: &mut BTreeMap<String, Vec<u8>>,
) -> PluginResult<SystemPackage> {
    let rules: SystemRules = parse_document(SYSTEM_FILE, bytes, MetaSchema::System)?;
    check_rules(&rules).map_err(|reason| invalid_document(SYSTEM_FILE, reason))?;

    let schema_name = &rules.sheet.schema;
    let layout_name = &rules.sheet.layout;
    if schema_name == layout_name {
        return Err(invalid_document(
            SYSTEM_FILE,
            "sheet schema and layout must be different files".to_owned(),
        ));
    }
    let schema_bytes = take_file(sheets, schema_name)?;
    let layout_bytes = take_file(sheets, layout_name)?;

    let sheet_schema = parse_json(schema_name, &schema_bytes)?;
    let unsupported = |reason: String| PluginError::UnsupportedSchema {
        file: schema_name.clone(),
        reason,
    };
    MetaSchema::SheetSchema
        .check(&sheet_schema)?
        .map_err(unsupported)?;
    sheet::check_schema(&sheet_schema).map_err(unsupported)?;

    // `@name` in expressions must mean one thing.
    let top_level = sheet_schema.get("properties").and_then(Value::as_object);
    for name in rules.computed.keys() {
        if top_level.is_some_and(|p| p.contains_key(name)) {
            return Err(invalid_document(
                SYSTEM_FILE,
                format!("computed \"{name}\" has the same name as a sheet field"),
            ));
        }
        if rules.resources.iter().any(|r| &r.id == name) {
            return Err(invalid_document(
                SYSTEM_FILE,
                format!("computed \"{name}\" has the same name as a resource"),
            ));
        }
    }

    let invalid_layout = |reason: String| PluginError::InvalidLayout {
        file: layout_name.clone(),
        reason,
    };
    let layout_value = parse_json(layout_name, &layout_bytes)?;
    MetaSchema::Layout
        .check(&layout_value)?
        .map_err(invalid_layout)?;
    let sheet_layout: LayoutNode =
        serde_json::from_value(layout_value).map_err(|e| invalid_layout(e.to_string()))?;
    sheet::check_layout(&sheet_layout, &sheet_schema, &rules).map_err(invalid_layout)?;

    for item in &rules.mechanics.item_types {
        sheet::check_schema(&item.sheet_schema).map_err(invalid_layout)?;
        MetaSchema::Layout
            .check(&item.sheet_layout)?
            .map_err(invalid_layout)?;
        let layout: LayoutNode = serde_json::from_value(item.sheet_layout.clone())
            .map_err(|e| invalid_layout(e.to_string()))?;
        sheet::check_layout(&layout, &item.sheet_schema, &rules).map_err(invalid_layout)?;
    }

    let creature_sheet_layout = rules
        .creature_sheet_layout
        .as_ref()
        .map(|name| -> PluginResult<LayoutNode> {
            let bytes = take_file(sheets, name)?;
            let invalid = |reason: String| PluginError::InvalidLayout {
                file: name.clone(),
                reason,
            };
            let value = parse_json(name, &bytes)?;
            MetaSchema::Layout.check(&value)?.map_err(invalid)?;
            let layout: LayoutNode =
                serde_json::from_value(value).map_err(|e| invalid(e.to_string()))?;
            sheet::check_layout(&layout, &sheet_schema, &rules).map_err(invalid)?;
            Ok(layout)
        })
        .transpose()?;

    Ok(SystemPackage {
        creature_sheet_layout,
        rules,
        sheet_schema,
        sheet_layout,
    })
}

/// What the meta-schema cannot express about `system.json`.
fn check_rules(rules: &SystemRules) -> Result<(), String> {
    unique(rules.resources.iter().map(|r| r.id.as_str()), "resource")?;
    unique(rules.rolls.iter().map(|r| r.id.as_str()), "roll")?;
    if rules.health_thresholds.windows(2).any(|w| w[0] <= w[1]) {
        return Err("health_thresholds must be strictly descending".to_owned());
    }
    Ok(())
}

pub(super) fn unique<'a>(ids: impl Iterator<Item = &'a str>, what: &str) -> Result<(), String> {
    let mut seen = BTreeSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(format!("{what} id \"{id}\" is used twice"));
        }
    }
    Ok(())
}

pub(super) fn parse_compendium(name: &str, bytes: &[u8]) -> PluginResult<Compendium> {
    let compendium: Compendium = parse_document(name, bytes, MetaSchema::Compendium)?;
    unique(
        compendium.entries.iter().map(|e| e.id.as_str()),
        "compendium entry",
    )
    .map_err(|reason| invalid_document(name, reason))?;
    Ok(compendium)
}

pub(super) fn parse_document<T: DeserializeOwned>(
    name: &str,
    bytes: &[u8],
    meta: MetaSchema,
) -> PluginResult<T> {
    let value = parse_json(name, bytes)?;
    meta.check(&value)?
        .map_err(|reason| invalid_document(name, reason))?;
    serde_json::from_value(value).map_err(|e| invalid_document(name, e.to_string()))
}

fn parse_json(name: &str, bytes: &[u8]) -> PluginResult<Value> {
    serde_json::from_slice(bytes).map_err(|e| invalid_document(name, e.to_string()))
}

fn take_file(files: &mut BTreeMap<String, Vec<u8>>, name: &str) -> PluginResult<Vec<u8>> {
    files.remove(name).ok_or_else(|| PluginError::MissingFile {
        name: name.to_owned(),
    })
}

pub(super) fn invalid_document(file: &str, reason: String) -> PluginError {
    PluginError::InvalidDocument {
        file: file.to_owned(),
        reason,
    }
}
