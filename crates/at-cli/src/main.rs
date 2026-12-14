//! `autotone` — the command line interface (docs/02 §1, roadmap P1-6).
//!
//! Planned subcommands: `auto`, `analyze`, `render`, `export`, `golden`,
//! `bench`. They land with P1-6; this entry point only handles the global
//! `--version` / `--help` contract so the binary is honest about what exists
//! today.

#![forbid(unsafe_code)]

use std::process::ExitCode;

const HELP: &str = "\
autotone — automatic photo correction engine

USAGE:
    autotone <COMMAND> [ARGS]

COMMANDS:
    (not available yet — the CLI commands land in roadmap task P1-6)

OPTIONS:
    -V, --version    print version
    -h, --help       print this help
";

fn main() -> ExitCode {
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("-V") | Some("--version") => {
            println!("autotone {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Some("-h") | Some("--help") => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("error: unknown command `{other}`");
            eprint!("{HELP}");
            ExitCode::from(2)
        }
        None => {
            eprint!("{HELP}");
            ExitCode::from(2)
        }
    }
}
