//! Deterministic ZIP emission shared by the legacy and explicit source packers.
use crate::{PluginError, PluginResult};
use std::io::{Seek, Write};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

pub(crate) fn write_zip<W: Write + Seek>(
    writer: W,
    names: &[String],
    cap: Option<u64>,
    mut read: impl FnMut(&str) -> PluginResult<Vec<u8>>,
) -> PluginResult<W> {
    let mut zip = ZipWriter::new(writer);
    let options = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Deflated)
        .last_modified_time(DateTime::default());
    for name in names {
        zip.start_file(name.as_str(), options)
            .map_err(|e| zip_error(e, cap))?;
        zip.write_all(&read(name)?).map_err(|e| io_error(e, cap))?;
    }
    zip.finish().map_err(|e| zip_error(e, cap))
}

fn io_error(error: std::io::Error, cap: Option<u64>) -> PluginError {
    if let Some(limit) = cap
        && error.kind() == std::io::ErrorKind::FileTooLarge
    {
        return PluginError::TooLarge {
            what: "the package".to_owned(),
            limit,
        };
    }
    PluginError::Io(error)
}

fn zip_error(error: zip::result::ZipError, cap: Option<u64>) -> PluginError {
    if let zip::result::ZipError::Io(ref io) = error
        && io.kind() == std::io::ErrorKind::FileTooLarge
        && let Some(limit) = cap
    {
        return PluginError::TooLarge {
            what: "the package".to_owned(),
            limit,
        };
    }
    PluginError::InvalidArchive {
        reason: error.to_string(),
    }
}
