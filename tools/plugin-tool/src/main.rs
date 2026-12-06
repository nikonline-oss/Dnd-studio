//! Plugin CLI dispatcher. Declarative packages and source-profile authoring have separate
//! commands; source inspection, packing and signing do not execute or install source.

use std::process::ExitCode;

use anyhow::{Result, bail};

mod catalog;
mod inspect_source;
mod pack;
mod pack_arguments;
mod pack_source;
mod package_signature;
mod published_at;
mod sign_source;
mod signing;
mod signing_arguments;
mod source_summary;
mod validate;

fn main() -> ExitCode {
    match run(std::env::args().skip(1).collect()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(args: Vec<String>) -> Result<()> {
    let Some(command) = args.first().map(String::as_str) else {
        print_help();
        return Ok(());
    };
    match command {
        "validate" => validate::run(&args[1..]),
        "inspect-source" => inspect_source::run(&args[1..]),
        "pack-source" => pack_source::run(&args[1..]),
        "sign-source" => sign_source::run(&args[1..]),
        "pack" => pack::pack(&args[1..]),
        "keygen" => signing::keygen(&args[1..]),
        "sign" => signing::sign(&args[1..]),
        "index" => catalog::build_index(&args[1..]),
        "help" | "--help" | "-h" => {
            print_help();
            Ok(())
        }
        other => bail!("unknown command {other:?}; try `plugin-tool help`"),
    }
}

fn print_help() {
    println!(
        "plugin-tool {}\n\
         \n\
         usage:\n\
         \x20 plugin-tool validate <dir-or-.dndplugin>...   check manifest, sheets, deps\n\
         \x20 plugin-tool pack <dir> [-o <out.dndplugin>]    build a package\n\
         \x20 plugin-tool keygen -o <key.pkcs8>                new Ed25519 signing key\n\
         \x20 plugin-tool sign --key <pkcs8> --package <file>  signature for one package\n\
         \x20 plugin-tool index --key <pkcs8> --base-url <url> --out <index.json> <packages...>\n\
         \x20 plugin-tool inspect-source <file.dndplugin>     inspect source profile 3\n\
         \x20 plugin-tool pack-source <dir> [-o <file>]      build inspect-only source3\n\
         \x20 plugin-tool sign-source --key <pkcs8> --package <file>  sign inspect-only source3\n\
         \x20 plugin-tool help                              this text\n",
        env!("CARGO_PKG_VERSION")
    );
}
