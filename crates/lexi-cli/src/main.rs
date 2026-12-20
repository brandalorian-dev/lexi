//! `lexi`: Lexi's command-line tool. Commands arrive with later milestones
//! (`lexi pack` in M8).

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None | Some("--help" | "-h") => {
            println!("{}", usage());
            ExitCode::SUCCESS
        }
        Some("--version" | "-V") => {
            println!("lexi {}", lexi_core::version());
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("lexi: unknown command '{other}'\n\n{}", usage());
            ExitCode::from(2)
        }
    }
}

fn usage() -> String {
    format!(
        "lexi {}\n\nUsage: lexi [--help | --version]\n\nNo commands yet.",
        lexi_core::version()
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn usage_names_the_version() {
        assert!(super::usage().contains(lexi_core::version()));
    }
}
