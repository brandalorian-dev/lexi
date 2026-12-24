//! `lexi`: Lexi's command-line tool.

mod pack;

use std::ffi::OsString;
use std::io::{ErrorKind, Write};
use std::process::ExitCode;

const USAGE: &str = "\
Usage: lexi <command>

Commands:
  pack         Write vocabulary packs: start, check, show and build them

Options:
  -h, --help     Show this help
  -V, --version  Show the version
";

/// What a command says, and whether it did what was asked.
#[derive(Debug, Default)]
struct Outcome {
    out: String,
    err: String,
    code: u8,
}

impl Outcome {
    fn said(out: impl Into<String>) -> Self {
        Self {
            out: out.into(),
            ..Self::default()
        }
    }

    fn failed(why: &str) -> Self {
        Self {
            err: format!("lexi: {why}\n"),
            code: 1,
            ..Self::default()
        }
    }

    /// The command was not written as it has to be.
    fn misused(why: &str, usage: &str) -> Self {
        Self {
            err: format!("lexi: {why}\n\n{usage}"),
            code: 2,
            ..Self::default()
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let outcome = run(&args);
    let printed = print(&mut std::io::stdout().lock(), &outcome.out);
    // Nothing is left to say it with if this fails too.
    let _ = print(&mut std::io::stderr().lock(), &outcome.err);
    match printed {
        Err(e) if e.kind() != ErrorKind::BrokenPipe => ExitCode::FAILURE,
        // With `| head` the rest is not wanted, which is no error.
        _ => ExitCode::from(outcome.code),
    }
}

fn run(args: &[OsString]) -> Outcome {
    let Some((first, rest)) = args.split_first() else {
        return Outcome::said(USAGE);
    };
    match first.to_str() {
        Some("--help" | "-h" | "help") => Outcome::said(USAGE),
        Some("--version" | "-V") => Outcome::said(format!("lexi {}\n", lexi_core::version())),
        Some("pack") => pack::run(rest),
        _ => Outcome::misused(
            &format!("there is no command \"{}\"", first.to_string_lossy()),
            USAGE,
        ),
    }
}

/// Prints `text`, which may hold names from files that others made: a terminal would
/// obey some of the characters that cannot be seen.
fn print(to: &mut impl Write, text: &str) -> std::io::Result<()> {
    let safe: String = text
        .chars()
        .map(|c| {
            if c.is_control() && c != '\n' {
                '\u{fffd}'
            } else {
                c
            }
        })
        .collect();
    to.write_all(safe.as_bytes())?;
    to.flush()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_terminal_is_not_given_orders() {
        let mut out = Vec::new();
        super::print(&mut out, "a\u{1b}[2J\u{9b}\nb").unwrap();
        assert_eq!(out, "a\u{fffd}[2J\u{fffd}\nb".as_bytes());
    }
}
