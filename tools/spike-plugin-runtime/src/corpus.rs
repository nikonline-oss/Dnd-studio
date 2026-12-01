use std::{fmt, str::FromStr};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Process,
    Thread,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Case {
    Healthy,
    Exception,
    Loop,
    Recursion,
    Memory,
    Output,
    Forbidden,
    FreshState,
    WorkerExit,
    Deadline,
    PipeFlood,
    BadReport,
    ReportVersion,
    #[serde(rename = "report_case")]
    WrongIdentity,
    ReportMode,
    ReportConfig,
}

impl Case {
    pub const ALL: [Self; 16] = [
        Self::Exception,
        Self::Loop,
        Self::Recursion,
        Self::Memory,
        Self::Output,
        Self::Forbidden,
        Self::FreshState,
        Self::WorkerExit,
        Self::Deadline,
        Self::PipeFlood,
        Self::BadReport,
        Self::ReportVersion,
        Self::WrongIdentity,
        Self::ReportMode,
        Self::ReportConfig,
        Self::Healthy,
    ];

    pub fn source(self) -> &'static str {
        match self {
            Self::Healthy => "String(6 * 7)",
            Self::Exception => "throw new Error('fixture-exception')",
            Self::Loop => "for (;;) {}",
            Self::Recursion => "function f() { return 1 + f(); } f()",
            Self::Memory => "const a = []; for (;;) a.push(new Array(8192).fill(1))",
            Self::Output => "'x'.repeat(8192)",
            Self::FreshState => {
                "globalThis.counter = (globalThis.counter ?? 0) + 1; String(counter)"
            }
            Self::Forbidden => {
                r#"
                const absent = ['fetch','WebSocket','setTimeout','require','std','os','performance'];
                let blocked = absent.every(k => typeof globalThis[k] === 'undefined');
                for (const f of [() => Date.now(), () => new Date(), () => Math.random()]) {
                    try { f(); blocked = false; } catch (_) {}
                }
                String(blocked)
            "#
            }
            _ => "''",
        }
    }
}

macro_rules! names {
    ($kind:ty, $($name:literal => $variant:ident),+ $(,)?) => {
        impl FromStr for $kind {
            type Err = anyhow::Error;
            fn from_str(value: &str) -> Result<Self, Self::Err> {
                match value {
                    $($name => Ok(Self::$variant),)+
                    _ => anyhow::bail!("unknown {}: {}", stringify!($kind), value),
                }
            }
        }
        impl fmt::Display for $kind {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(match self { $(Self::$variant => $name,)+ })
            }
        }
    };
}
names!(Mode, "process" => Process, "thread" => Thread);
names!(Case, "healthy" => Healthy, "exception" => Exception, "loop" => Loop,
    "recursion" => Recursion, "memory" => Memory, "output" => Output,
    "forbidden" => Forbidden, "fresh-state" => FreshState, "worker-exit" => WorkerExit,
    "deadline" => Deadline, "pipe-flood" => PipeFlood, "bad-report" => BadReport, "report-version" => ReportVersion,
    "report-case" => WrongIdentity, "report-mode" => ReportMode, "report-config" => ReportConfig);
