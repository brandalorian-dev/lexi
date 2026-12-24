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
            err: format!("lexi: {}\n", on_one_line(why)),
            code: 1,
            ..Self::default()
        }
    }

    /// The command was not written as it has to be.
    fn misused(why: &str, usage: &str) -> Self {
        Self {
            err: format!("lexi: {}\n\n{usage}", on_one_line(why)),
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

/// `text` as part of a line of output. It may come from a file that others made, so it
/// can neither start a line, which would look like Lexi's own, nor control the terminal.
fn on_one_line(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c == '\n' || is_order(c) {
                '\u{fffd}'
            } else {
                c
            }
        })
        .collect()
}

/// Whether a terminal obeys this character instead of showing it: control characters,
/// and those that begin a new line or turn the direction of the text around.
fn is_order(c: char) -> bool {
    (c.is_control() && c != '\n') || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// Prints `text`. Whatever got into it, the terminal is given no orders.
fn print(to: &mut impl Write, text: &str) -> std::io::Result<()> {
    let safe: String = text
        .chars()
        .map(|c| if is_order(c) { '\u{fffd}' } else { c })
        .collect();
    to.write_all(safe.as_bytes())?;
    to.flush()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_terminal_is_not_given_orders() {
        let mut out = Vec::new();
        super::print(&mut out, "a\u{1b}[2J\u{9b}\nb\u{202e}").unwrap();
        assert_eq!(out, "a\u{fffd}[2J\u{fffd}\nb\u{fffd}".as_bytes());
        assert_eq!(super::on_one_line("a\nb\u{2028}é"), "a\u{fffd}b\u{fffd}é");
    }
}
