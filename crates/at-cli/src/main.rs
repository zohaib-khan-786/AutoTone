//! `autotone` — the command line interface (docs/02 §1, roadmap P1-6).
//!
//! Implemented today: `dump-preview` (P0-7 verification tool), `golden`
//! (P0-8 harness) and `render --demo` (P1-2 stage proof). The remaining
//! product commands (`auto`, `analyze`, `export`, `bench`) land with their
//! roadmap tasks.

#![forbid(unsafe_code)]

mod demo;
mod golden;
mod pngio;
mod preview;

use std::path::Path;
use std::process::ExitCode;

const HELP: &str = "\
autotone — automatic photo correction engine

USAGE:
    autotone <COMMAND> [ARGS]

COMMANDS:
    dump-preview <raw> <out.png>    half-size decode, fixed +1 EV, sRGB OETF
    golden [--update]               compare/refresh the synthetic-chart goldens
    render <file> --demo <out.png>  side-by-side before/after of the chain
    (auto, analyze, export, bench land in later roadmap tasks)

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
        Some("dump-preview") => match (args.next(), args.next(), args.next()) {
            (Some(input), Some(output), None) => {
                dump_preview(Path::new(&input), Path::new(&output))
            }
            _ => {
                eprintln!("error: usage: autotone dump-preview <raw> <out.png>");
                ExitCode::from(2)
            }
        },
        Some("render") => match (args.next(), args.next(), args.next()) {
            (Some(input), Some(flag), Some(output)) if flag == "--demo" => {
                render_demo(Path::new(&input), Path::new(&output))
            }
            _ => {
                eprintln!("error: usage: autotone render <file> --demo <out.png>");
                ExitCode::from(2)
            }
        },
        Some("golden") => {
            let mut update = false;
            for arg in args {
                match arg.as_str() {
                    "--update" => update = true,
                    other => {
                        eprintln!("error: unknown golden option `{other}`");
                        return ExitCode::from(2);
                    }
                }
            }
            match golden::run(update) {
                Ok(0) => ExitCode::SUCCESS,
                Ok(_) => ExitCode::FAILURE,
                Err(message) => {
                    eprintln!("error: {message}");
                    ExitCode::FAILURE
                }
            }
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

fn render_demo(input: &Path, output: &Path) -> ExitCode {
    println!("note: {}", demo::DEMO_NOTE);
    match demo::render_side_by_side(input, output) {
        Ok((width, height)) => {
            println!("{}x{} each side -> {}", width, height, output.display());
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {}: {message}", input.display());
            ExitCode::FAILURE
        }
    }
}

fn dump_preview(input: &Path, output: &Path) -> ExitCode {
    match preview::dump_preview(input, output) {
        Ok((width, height)) => {
            println!("{width}x{height} -> {}", output.display());
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {}: {message}", input.display());
            ExitCode::FAILURE
        }
    }
}
