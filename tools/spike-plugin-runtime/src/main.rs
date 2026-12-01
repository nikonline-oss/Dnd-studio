//! Dev-only fixed corpus. Both modes are disposable-child supervised; no campaign integration.
mod corpus;
mod executor;
mod report;
mod supervisor;
mod worker;

use anyhow::{Result, bail};
use corpus::{Case, Mode};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.as_slice() {
        [worker, mode, case] if worker == "--worker" => worker::run(case.parse()?, mode.parse()?),
        [mode, case] => {
            let mode: Mode = mode.parse()?;
            let cases = if case == "all" {
                Case::ALL.to_vec()
            } else {
                vec![case.parse()?]
            };
            for case in cases {
                println!("{}", serde_json::to_string(&supervisor::run(case, mode)?)?);
            }
            Ok(())
        }
        _ => bail!("usage: runtime-spike <process|thread> <case|all>"),
    }
}
