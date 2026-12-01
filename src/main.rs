use blackhole_check::{Fault, ci::State, deadline, hooks, init};
use clap::{Parser, Subcommand};
use std::{
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
    time::Duration,
};

#[derive(Parser)]
#[command(name = "blackhole", version)]
struct Args {
    #[command(subcommand)]
    command: Action,
}

#[derive(Subcommand)]
enum Action {
    Init,
    /// Rewrites the judge workflows for this version.
    Upgrade,
    Hook {
        event: hooks::Event,
    },
    Ledger,
    Ci {
        #[arg(long)]
        base: String,
        #[arg(long)]
        head: String,
        #[arg(long)]
        approvals: Option<PathBuf>,
        /// Trusted external directory containing <head SHA>/<base-configured LCOV path>.
        #[arg(long)]
        coverage_dir: Option<PathBuf>,
        /// Write reported findings as tab-separated rule, path and line records.
        #[arg(long)]
        findings: Option<PathBuf>,
        #[arg(long)]
        today: Option<blackhole_check::objections::Date>,
    },
    Object {
        #[arg(long)]
        renew: bool,
        rule: String,
        path: String,
        reason: Option<String>,
    },
    Check {
        paths: Vec<PathBuf>,
    },
    /// Opens a draft pull request of forgeries and reports which ones the blackhole check stopped.
    Canary {
        /// Seconds to wait for the blackhole check.
        #[arg(long, default_value_t = 1200)]
        timeout: u64,
    },
}

// Exit 3: only a person's decision clears the verdict.
const WAITING: u8 = 3;
// Exit 75, EX_TEMPFAIL: the tool could not judge, so the caller retries or reports instead of reading a verdict.
const NO_VERDICT: u8 = 75;

// The tool's own output failing says nothing about the checkout.
struct Output<'a>(io::StdoutLock<'a>);

impl Write for Output<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes).map_err(|e| output(&e))
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush().map_err(|e| output(&e))
    }
}

fn output(error: &io::Error) -> io::Error {
    blackhole_check::no_verdict(format!("cannot write output: {error}"))
}

fn main() -> ExitCode {
    let mut out = Output(io::stdout().lock());
    let command = Args::parse().command;
    let deadline = match &command {
        Action::Check { .. } => Some((1, "checking the repository")),
        Action::Hook { .. } => Some((2, "reading the hook payload")),
        _ => None,
    };
    let _deadline = match deadline
        .map(|(code, activity)| deadline::start(code, activity))
        .transpose()
    {
        Ok(deadline) => deadline,
        Err(e) => {
            let _ = writeln!(
                io::stderr(),
                "blackhole: no verdict: cannot start the deadline: {e}"
            );
            return ExitCode::from(if matches!(command, Action::Hook { .. }) {
                2
            } else {
                NO_VERDICT
            });
        }
    };
    let ci = matches!(command, Action::Ci { .. });
    let result = match command {
        Action::Init => return report(init::run(&mut out)),
        Action::Hook { event } => return hooks::run(event),
        Action::Canary { timeout } => {
            return report(blackhole_check::canary::run(
                Duration::from_secs(timeout),
                &mut out,
            ));
        }
        Action::Check { paths } => blackhole_check::check(&paths, &mut out).map(u8::from),
        Action::Object {
            rule,
            path,
            reason,
            renew,
        } => blackhole_check::object(rule, path, reason.as_deref(), renew).map(|()| 0),
        Action::Ci {
            base,
            head,
            approvals,
            today,
            coverage_dir,
            findings,
        } => blackhole_check::ci::run_with_findings(
            &base,
            &head,
            approvals.as_deref(),
            today,
            coverage_dir.as_deref(),
            findings.as_deref(),
            &mut out,
        )
        .map(|state| match state {
            State::Green => 0,
            State::Red => 1,
            State::Waiting => WAITING,
        }),
        Action::Ledger => blackhole_check::regenerate(&mut out).map(u8::from),
        Action::Upgrade => init::upgrade(&mut out),
    };
    let error = match result {
        Ok(code) => return ExitCode::from(code),
        Err(error) => error,
    };
    // A closed pipe must not change the exit code, which is the verdict.
    let code = match blackhole_check::fault(&error) {
        Fault::Usage => {
            let _ = writeln!(io::stderr().lock(), "blackhole: {error}");
            2
        }
        Fault::Red => {
            let _ = writeln!(out, "blackhole: {error}");
            1
        }
        Fault::NoVerdict if ci => {
            let cause = blackhole_check::diagnostic_text(&error.to_string()).into_owned();
            let _ = writeln!(out, "blackhole ci: no verdict: {cause}");
            NO_VERDICT
        }
        Fault::NoVerdict => {
            let _ = writeln!(io::stderr().lock(), "blackhole: no verdict: {error}");
            NO_VERDICT
        }
    };
    ExitCode::from(code)
}

// Init and the canary print their own result; any error they return is a usage failure.
fn report(result: io::Result<u8>) -> ExitCode {
    result.map_or_else(
        |e| {
            let _ = writeln!(io::stderr().lock(), "blackhole: {e}");
            ExitCode::from(2)
        },
        ExitCode::from,
    )
}
