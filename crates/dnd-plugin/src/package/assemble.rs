//! Assemble validated documents into a package, checking cross-document invariants.

use std::collections::BTreeSet;

use dnd_protocol::{MAX_TRIGGER_TEMPLATES, TriggerTemplateDto};

use crate::error::{PluginError, PluginResult};
use crate::meta::MetaSchema;
use crate::model::PluginKind;

use super::PluginPackage;
use super::archive::Files;
use super::documents::{
    invalid_document, parse_compendium, parse_document, parse_manifest, parse_system, unique,
};
use super::limits::too_large;
use super::names::{MANIFEST_FILE, SYSTEM_FILE, THEME_FILE};

pub(super) fn assemble(sha256: String, mut files: Files) -> PluginResult<PluginPackage> {
    let manifest_bytes = files
        .manifest
        .take()
        .ok_or_else(|| PluginError::MissingFile {
            name: MANIFEST_FILE.to_owned(),
        })?;
    let manifest = parse_manifest(&manifest_bytes)?;
    let theme = match (manifest.kind, files.theme.take()) {
        (PluginKind::Theme, Some(bytes)) => {
            let theme: dnd_protocol::ThemeDto =
                parse_document(THEME_FILE, &bytes, MetaSchema::Theme)?;
            dnd_protocol::validate_theme(&theme)
                .map_err(|_| invalid_document(THEME_FILE, "invalid theme palette".to_owned()))?;
            Some(theme)
        }
        (PluginKind::Theme, None) => {
            return Err(PluginError::MissingFile {
                name: THEME_FILE.to_owned(),
            });
        }
        (_, Some(_)) => {
            return Err(PluginError::UnexpectedFile {
                name: THEME_FILE.to_owned(),
            });
        }
        (_, None) => None,
    };

    let system = match (manifest.kind, files.system.take()) {
        (PluginKind::System, Some(bytes)) => Some(parse_system(&bytes, &mut files.sheets)?),
        (PluginKind::System, None) => {
            return Err(PluginError::MissingFile {
                name: SYSTEM_FILE.to_owned(),
            });
        }
        (_, Some(_)) => {
            return Err(PluginError::UnexpectedFile {
                name: SYSTEM_FILE.to_owned(),
            });
        }
        (_, None) => None,
    };
    if manifest.format == 1
        && system.as_ref().is_some_and(|s| {
            !s.rules.features.is_empty()
                || s.rules.mechanics != dnd_protocol::PluginMechanics::default()
        })
    {
        return Err(invalid_document(
            SYSTEM_FILE,
            "features and mechanics require package format 2".to_owned(),
        ));
    }

    // Sheet files are only those system.json references.
    if let Some(name) = files.sheets.into_keys().next() {
        return Err(PluginError::UnexpectedFile { name });
    }

    let mut compendia = Vec::with_capacity(files.compendia.len());
    let mut ids = BTreeSet::new();
    for (name, bytes) in &files.compendia {
        let compendium = parse_compendium(name, bytes)?;
        for entry in &compendium.entries {
            if let Some(template) = entry.data.get("character_template") {
                let data = &template["sheet_data"];
                let json = serde_json::to_string(data)
                    .map_err(|e| invalid_document(name, e.to_string()))?;
                dnd_protocol::validate_sheet_json(&json).map_err(|_| {
                    invalid_document(
                        name,
                        format!("entry {}: invalid character sheet data", entry.id),
                    )
                })?;
                if let Some(system) = &system {
                    let filled =
                        dnd_protocol::sheet_schema::apply_defaults(&system.sheet_schema, data);
                    dnd_protocol::sheet_schema::check_data(&system.sheet_schema, &filled).map_err(
                        |reason| invalid_document(name, format!("entry {}: {reason}", entry.id)),
                    )?;
                }
            }
        }
        if !ids.insert(compendium.id.clone()) {
            return Err(invalid_document(
                name,
                format!("compendium id \"{}\" is used twice", compendium.id),
            ));
        }
        compendia.push(compendium);
    }

    if files.triggers.len() > MAX_TRIGGER_TEMPLATES {
        return Err(too_large(
            "the number of trigger templates",
            MAX_TRIGGER_TEMPLATES as u64,
        ));
    }
    let mut trigger_templates = Vec::with_capacity(files.triggers.len());
    let mut template_ids = BTreeSet::new();
    for (name, bytes) in &files.triggers {
        let template: TriggerTemplateDto =
            parse_document(name, bytes, MetaSchema::TriggerTemplate)?;
        if !template_ids.insert(template.id.clone()) {
            return Err(invalid_document(
                name,
                format!("trigger template id \"{}\" is used twice", template.id),
            ));
        }
        unique(
            template.params.iter().map(|p| p.id.as_str()),
            "template parameter",
        )
        .map_err(|reason| invalid_document(name, reason))?;
        trigger_templates.push(template);
    }

    Ok(PluginPackage {
        theme,
        sha256,
        manifest,
        system,
        compendia,
        trigger_templates,
        assets: files.assets.into_values().collect(),
    })
}
