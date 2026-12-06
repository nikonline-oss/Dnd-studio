//! Shared directory/output argument grammar; writing policies stay with the commands.
use anyhow::{Context, Result, bail};
use std::path::PathBuf;

pub(super) fn parse(args: &[String], command: &str) -> Result<(PathBuf, Option<PathBuf>)> {
    let mut dir: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "-o" | "--out" => {
                index += 1;
                let value = args.get(index).context("-o needs a file name after it")?;
                out = Some(PathBuf::from(value));
            }
            other if dir.is_none() => dir = Some(PathBuf::from(other)),
            other => bail!("unexpected argument {other:?}"),
        }
        index += 1;
    }
    let dir = dir.with_context(|| format!("{command} needs a source directory"))?;
    Ok((dir, out))
}
