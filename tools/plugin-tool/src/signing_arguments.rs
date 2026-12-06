//! Shared flag grammar for explicit single-package signing commands.

use std::path::PathBuf;

use anyhow::{Context, Result, bail};

#[derive(Default)]
pub(super) struct SigningArguments {
    pub key: Option<PathBuf>,
    pub package: Option<PathBuf>,
}

pub(super) fn parse(args: &[String]) -> Result<SigningArguments> {
    let mut paths = SigningArguments::default();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--key" => {
                index += 1;
                paths.key = Some(PathBuf::from(
                    args.get(index).context("--key needs a file after it")?,
                ));
            }
            "--package" => {
                index += 1;
                paths.package = Some(PathBuf::from(
                    args.get(index).context("--package needs a file after it")?,
                ));
            }
            other => bail!("unexpected argument {other:?}"),
        }
        index += 1;
    }
    Ok(paths)
}
