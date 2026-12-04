//! Source-profile fixtures shared by the public inspector suites.

use std::io::{Cursor, Write};

use dnd_plugin::inspection::{CLIENT_MODULE, SERVER_MODULE};
use serde_json::{Value, json};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::{Package, manifest as legacy_manifest};

pub const SOURCE: &[u8] = b"export default () => ({});";

pub fn manifest() -> Value {
    let mut value = legacy_manifest("source-plugin", "content");
    value["format"] = json!(3);
    value["apiVersion"] = json!(1);
    value["permissions"] = json!({ "network": [], "storage": [], "rpc": [] });
    value["entrypoints"] = json!({ "server": SERVER_MODULE });
    value
}

pub fn package() -> Package {
    Package::new()
        .json("manifest.json", &manifest())
        .file(SERVER_MODULE, SOURCE)
}

pub fn with_client() -> Package {
    let mut value = manifest();
    value["entrypoints"]["client"] = json!(CLIENT_MODULE);
    package()
        .json("manifest.json", &value)
        .file(CLIENT_MODULE, b"this is opaque client text".as_slice())
}

pub fn stored(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (name, bytes) in entries {
        zip.start_file(*name, options).unwrap();
        zip.write_all(bytes).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

pub fn records(bytes: &[u8], signature: &[u8]) -> Vec<usize> {
    bytes
        .windows(signature.len())
        .enumerate()
        .filter_map(|(i, window)| (window == signature).then_some(i))
        .collect()
}

pub fn u16_at(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes(bytes[offset..offset + 2].try_into().unwrap())
}

pub fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
}

pub fn data_offset(bytes: &[u8], local: usize) -> usize {
    local + 30 + usize::from(u16_at(bytes, local + 26)) + usize::from(u16_at(bytes, local + 28))
}

/// A real nested local record with matching headers/CRCs, not merely two mismatched names.
/// Both central records are valid but the outer entry's data contains the inner entry.
pub fn overlapping_archive() -> Vec<u8> {
    let inner = stored(&[(SERVER_MODULE, SOURCE)]);
    let inner_end = inner.len() - 22;
    let inner_central = u32_at(&inner, inner_end + 16) as usize;
    let mut inner_record = inner[inner_central..inner_end].to_vec();
    let outer = stored(&[("manifest.json", &inner[..inner_central])]);
    let outer_end = outer.len() - 22;
    let nested_offset = data_offset(&outer, 0) as u32;
    inner_record[42..46].copy_from_slice(&nested_offset.to_le_bytes());
    let mut end_record = outer[outer_end..].to_vec();
    end_record[8..10].copy_from_slice(&2_u16.to_le_bytes());
    end_record[10..12].copy_from_slice(&2_u16.to_le_bytes());
    let directory_size = u32_at(&end_record, 12) + inner_record.len() as u32;
    end_record[12..16].copy_from_slice(&directory_size.to_le_bytes());
    let mut result = outer[..outer_end].to_vec();
    result.extend_from_slice(&inner_record);
    result.extend_from_slice(&end_record);
    result
}
