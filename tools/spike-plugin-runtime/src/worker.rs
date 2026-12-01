use std::{
    io::{self, Write},
    time::{Duration, Instant},
};

use crate::{
    corpus::{Case, Mode},
    executor,
    report::{Config, Outcome, Report, micros},
};

pub fn run(case: Case, mode: Mode) -> anyhow::Result<()> {
    let started = Instant::now();
    let config = Config::default();
    match case {
        Case::WorkerExit => std::process::exit(17),
        Case::Deadline => std::thread::sleep(Duration::from_secs(30)),
        Case::PipeFlood => {
            io::stdout().write_all(&vec![b'x'; config.max_output_bytes * 4])?;
            return Ok(());
        }
        Case::BadReport => {
            println!("not-json");
            return Ok(());
        }
        _ => {}
    }
    if matches!(
        case,
        Case::ReportVersion | Case::WrongIdentity | Case::ReportMode | Case::ReportConfig
    ) {
        let mut report = Report::new(case, mode, config, Outcome::Ok);
        match case {
            Case::ReportVersion => report.version = 2,
            Case::WrongIdentity => report.case = Case::Healthy,
            Case::ReportMode => {
                report.mode = if mode == Mode::Thread {
                    Mode::Process
                } else {
                    Mode::Thread
                }
            }
            Case::ReportConfig => report.config.interrupt_ms += 1,
            _ => {}
        }
        println!("{}", serde_json::to_string(&report)?);
        return Ok(());
    }
    let execute = move || {
        let setup_us = micros(started.elapsed());
        let mut first = executor::execute(case, mode, config);
        first.helper_setup_wall_us = Some(setup_us);
        if case == Case::FreshState && first.outcome == Outcome::Ok {
            let second = executor::execute(case, mode, config);
            if second.outcome != Outcome::Ok {
                return second;
            }
            first.value = Some(format!(
                "{},{}",
                first.value.as_deref().unwrap_or(""),
                second.value.as_deref().unwrap_or("")
            ));
            first.vm_wall_us = Some(first.vm_wall_us.unwrap_or(0) + second.vm_wall_us.unwrap_or(0));
            first.sampled_vm_bytes = first.sampled_vm_bytes.max(second.sampled_vm_bytes);
        }
        first
    };
    let report = match mode {
        Mode::Process => execute(),
        Mode::Thread => std::thread::spawn(execute)
            .join()
            .unwrap_or_else(|_| Report::new(case, mode, config, Outcome::HostError)),
    };
    println!("{}", serde_json::to_string(&report)?);
    Ok(())
}
