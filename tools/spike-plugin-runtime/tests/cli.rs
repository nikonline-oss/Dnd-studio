#![allow(clippy::unwrap_used)]
//! Observable CLI results, not tests of private implementation helpers.
use std::process::Command;

use serde_json::Value;

fn run(mode: &str, case: &str) -> Value {
    let output = Command::new(env!("CARGO_BIN_EXE_runtime-spike"))
        .args([mode, case])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["version"], 1);
    assert_eq!(value["case"], case.replace('-', "_"));
    assert_eq!(value["mode"], mode);
    assert!(value["cpu_us"].is_null());
    assert!(value["peak_rss_bytes"].is_null());
    assert!(value["supervised_wall_us"].as_u64().unwrap() < 5_000_000);
    value
}

#[test]
fn healthy_values_and_fresh_realms_in_both_modes() {
    for mode in ["process", "thread"] {
        let healthy = run(mode, "healthy");
        assert_eq!(healthy["outcome"], "ok");
        assert_eq!(healthy["value"], "42");
        assert!(healthy["vm_wall_us"].as_u64().is_some());
        assert!(healthy["launch_wall_us"].as_u64().is_some());
        assert!(healthy["helper_setup_wall_us"].as_u64().is_some());
        assert!(healthy["sampled_vm_bytes"].as_i64().is_some());
        let fresh = run(mode, "fresh-state");
        assert_eq!(fresh["outcome"], "ok");
        assert_eq!(fresh["value"], "1,1");
    }
}

#[test]
fn guest_errors_are_distinguished_from_resource_interruptions() {
    for mode in ["process", "thread"] {
        for (case, expected) in [
            ("exception", "guest_exception"),
            ("loop", "interrupt"),
            ("recursion", "stack_limit"),
            ("memory", "memory_limit"),
            ("output", "output_limit"),
        ] {
            let report = run(mode, case);
            assert_eq!(report["outcome"], expected, "{case}: {report}");
            assert_eq!(run(mode, "healthy")["value"], "42");
        }
    }
}

#[test]
fn the_fixed_profile_exposes_no_declared_nondeterministic_apis() {
    for mode in ["process", "thread"] {
        let report = run(mode, "forbidden");
        assert_eq!(report["outcome"], "ok");
        assert_eq!(report["value"], "true");
    }
}

#[test]
fn parent_deadline_reaps_the_worker_and_next_invocation_works() {
    for mode in ["process", "thread"] {
        let report = run(mode, "deadline");
        assert_eq!(report["outcome"], "parent_timeout");
        assert!(report["vm_wall_us"].is_null());
        assert_eq!(run(mode, "healthy")["value"], "42");
    }
}

#[test]
fn worker_exit_and_pipe_flood_are_bounded() {
    for mode in ["process", "thread"] {
        assert_eq!(run(mode, "worker-exit")["outcome"], "worker_exit");
        assert_eq!(run(mode, "pipe-flood")["outcome"], "output_limit");
        assert_eq!(run(mode, "healthy")["outcome"], "ok");
    }
}

#[test]
fn malformed_and_mismatched_results_are_rejected() {
    for mode in ["process", "thread"] {
        for case in [
            "bad-report",
            "report-version",
            "report-case",
            "report-mode",
            "report-config",
        ] {
            assert_eq!(
                run(mode, case)["outcome"],
                "invalid_report",
                "{mode}/{case}"
            );
        }
    }
}

#[test]
fn unknown_input_has_no_worker_execution_path() {
    for args in [
        vec!["process", "not-a-case"],
        vec!["not-a-mode", "healthy"],
        vec![],
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_runtime-spike"))
            .args(args)
            .output()
            .unwrap();
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }
}

#[test]
fn corpus_recovers_in_the_same_supervisor_in_both_modes() {
    for mode in ["process", "thread"] {
        let output = Command::new(env!("CARGO_BIN_EXE_runtime-spike"))
            .args([mode, "all"])
            .output()
            .unwrap();
        assert!(output.status.success());
        let text = String::from_utf8(output.stdout).unwrap();
        let lines: Vec<Value> = text
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(lines.len(), 16);
        assert!(
            lines
                .iter()
                .all(|line| line["version"] == 1 && line["mode"] == mode)
        );
        for (case, expected) in [
            ("exception", "guest_exception"),
            ("loop", "interrupt"),
            ("recursion", "stack_limit"),
            ("memory", "memory_limit"),
            ("output", "output_limit"),
            ("forbidden", "ok"),
            ("fresh_state", "ok"),
            ("worker_exit", "worker_exit"),
            ("deadline", "parent_timeout"),
            ("pipe_flood", "output_limit"),
            ("bad_report", "invalid_report"),
            ("report_version", "invalid_report"),
            ("report_case", "invalid_report"),
            ("report_mode", "invalid_report"),
            ("report_config", "invalid_report"),
        ] {
            let report = lines.iter().find(|line| line["case"] == case).unwrap();
            assert_eq!(report["outcome"], expected, "{mode}/{case}: {report}");
        }
        let final_report = lines.last().unwrap();
        assert_eq!(final_report["case"], "healthy");
        assert_eq!(final_report["outcome"], "ok");
        assert_eq!(final_report["value"], "42");
    }
}
