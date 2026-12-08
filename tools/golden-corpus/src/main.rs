//! `golden-corpus` — replay JSONL fixtures and compare the stored state hash.
//!
//! ```text
//! golden-corpus check <dir-or-file>...   # exit 1 on any divergence
//! golden-corpus record <file>            # print the re-recorded expectation line
//! ```
//!
//! `record` prints one line to stdout instead of editing the file: applying it stays a reviewed
//! act, so the corpus cannot silently follow a behaviour change.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use dnd_golden_corpus::{CorpusError, parse, record, run};

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    let Some(command) = args.next() else {
        return usage();
    };
    let targets: Vec<PathBuf> = args.map(PathBuf::from).collect();
    match command.as_str() {
        "check" => {
            if targets.is_empty() {
                return usage();
            }
            let files = match collect(&targets) {
                Ok(files) if !files.is_empty() => files,
                Ok(_) => {
                    eprintln!("no .jsonl fixtures found");
                    return ExitCode::from(2);
                }
                Err(message) => {
                    eprintln!("{message}");
                    return ExitCode::from(2);
                }
            };
            let mut failed = 0_usize;
            for file in &files {
                match check(file) {
                    Ok(events) => println!("ok   {} ({events} events)", file.display()),
                    Err(error) => {
                        failed += 1;
                        eprintln!("FAIL {}: {error}", file.display());
                    }
                }
            }
            println!(
                "{} of {} fixtures passed",
                files.len() - failed,
                files.len()
            );
            if failed == 0 {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        "record" => {
            if targets.len() != 1 {
                return usage();
            }
            let text = match std::fs::read_to_string(&targets[0]) {
                Ok(text) => text,
                Err(error) => {
                    eprintln!("{}: {error}", targets[0].display());
                    return ExitCode::from(2);
                }
            };
            match record(&text) {
                Ok((_, line)) => {
                    println!("{line}");
                    ExitCode::SUCCESS
                }
                Err(error) => {
                    eprintln!("{}: {error}", targets[0].display());
                    ExitCode::FAILURE
                }
            }
        }
        _ => usage(),
    }
}

fn usage() -> ExitCode {
    eprintln!("usage: golden-corpus check <dir-or-file>... | golden-corpus record <file>");
    ExitCode::from(2)
}

/// Expands directories into their `*.jsonl` files, keeping the given order.
fn collect(targets: &[PathBuf]) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    for target in targets {
        if target.is_dir() {
            let mut here: Vec<PathBuf> = std::fs::read_dir(target)
                .map_err(|error| format!("{}: {error}", target.display()))?
                .filter_map(|entry| entry.ok())
                .map(|entry| entry.path())
                .filter(|path| path.extension().is_some_and(|ext| ext == "jsonl"))
                .collect();
            here.sort();
            files.extend(here);
        } else {
            files.push(target.clone());
        }
    }
    Ok(files)
}

fn check(file: &Path) -> Result<usize, CorpusError> {
    let text = std::fs::read_to_string(file).map_err(|error| CorpusError::Malformed {
        line: 0,
        reason: error.to_string(),
    })?;
    let fixture = parse(&text)?;
    let replayed = run(&fixture)?;
    Ok(replayed.events)
}
