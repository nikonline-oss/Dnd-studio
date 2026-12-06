//! Tiny stored ZIP fixtures, so structural failures have valid containers without a new dependency.

pub fn manifest() -> serde_json::Value {
    serde_json::json!({
        "format": 3, "apiVersion": 1, "id": "signed-source", "name": "Signed source",
        "version": "1.2.3", "kind": "content", "authors": ["test"], "license": "MIT",
        "app_compat": "^0.1", "permissions": {"network": [], "storage": [], "rpc": []},
        "entrypoints": {"server": "modules/server.js"}
    })
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & 0_u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

pub fn stored(entries: &[(&str, &[u8])]) -> Vec<u8> {
    assert!((2..=3).contains(&entries.len()));
    let mut bytes = Vec::new();
    let mut central = Vec::new();
    for (name, data) in entries {
        let offset = bytes.len() as u32;
        let crc = crc32(data);
        bytes.extend(0x0403_4b50_u32.to_le_bytes());
        for value in [20_u16, 0x800, 0, 0, 0x21] {
            bytes.extend(value.to_le_bytes());
        }
        for value in [crc, data.len() as u32, data.len() as u32] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend((name.len() as u16).to_le_bytes());
        bytes.extend(0_u16.to_le_bytes());
        bytes.extend(name.as_bytes());
        bytes.extend(*data);
        central.extend(0x0201_4b50_u32.to_le_bytes());
        for value in [0x314_u16, 20, 0x800, 0, 0, 0x21] {
            central.extend(value.to_le_bytes());
        }
        for value in [crc, data.len() as u32, data.len() as u32] {
            central.extend(value.to_le_bytes());
        }
        for value in [name.len() as u16, 0, 0, 0, 0] {
            central.extend(value.to_le_bytes());
        }
        central.extend((0o100_644_u32 << 16).to_le_bytes());
        central.extend(offset.to_le_bytes());
        central.extend(name.as_bytes());
    }
    let start = bytes.len() as u32;
    bytes.extend(&central);
    bytes.extend(0x0605_4b50_u32.to_le_bytes());
    for value in [0_u16, 0, entries.len() as u16, entries.len() as u16] {
        bytes.extend(value.to_le_bytes());
    }
    bytes.extend((central.len() as u32).to_le_bytes());
    bytes.extend(start.to_le_bytes());
    bytes.extend(0_u16.to_le_bytes());
    bytes
}
