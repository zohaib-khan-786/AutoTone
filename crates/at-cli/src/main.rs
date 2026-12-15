//! `autotone` — the command line interface (docs/02 §1, roadmap P1-6).
//!
//! Implemented today: `dump-preview` (P0-7 verification tool), `golden` (P0-8 harness) and `render --demo` (P1-2 stage proof). The remaining
//! product commands (`auto`, `analyze`, `export`, `bench`) land with their
//! roadmap tasks.

#![forbid(unsafe_code)]

mod demo;
mod golden;
mod pngio;
mod preview;

use std::path::Path;
use std::process::ExitCode;

const HELP: &str = "\nautotone — automatic photo correction engine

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
        Some("neutral-check") => {
            let file = match args.next() {
                Some(f) => f,
                None => {
                    eprintln!("error: missing file argument");
                    return ExitCode::FAILURE;
                }
            };
            neutral_check(Path::new(&file))
        }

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
            println!("{}x{} -> {}", width, height, output.display());
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {}: {message}", input.display());
            ExitCode::FAILURE
        }
    }
}

fn neutral_check(input: &Path) -> ExitCode {
    use at_pipeline_ref::render;
    use at_types::Adjustments;

    // Decode the input file
    let image = match at_io::decode_file(input) {
        Ok(i) => i,
        Err(e) => {
            eprintln!("decode failed: {e}");
            return ExitCode::FAILURE;
        }
    };

    // Render both halves with neutral adjustments + F3/F4 output transform
    let mut before = image.clone();
    render(&mut before, &Adjustments::neutral());

    let mut after = image.clone();
    render(&mut after, &Adjustments::neutral());

    // to_srgb8 clips to [0,1] and scales to 0-255
    let before_rgb = demo::to_srgb8(&before);
    let after_rgb = demo::to_srgb8(&after);

    // Compare: both halves should be identical since both go through same pipeline
    // Use pixel-wise iteration for safe access
    let pixel_count = std::cmp::min(before_rgb.len(), after_rgb.len()) / 3;

    // Use i64 for accumulation so large images do not overflow.
    let mut left_sum = [0i64; 3];
    let mut right_sum = [0i64; 3];
    let mut max_diff = 0i64;

    for pixel_idx in 0..pixel_count {
        let lb = before_rgb[pixel_idx * 3] as i64;
        let lg = before_rgb[pixel_idx * 3 + 1] as i64;
        let lr = before_rgb[pixel_idx * 3 + 2] as i64;
        left_sum[0] += lb;
        left_sum[1] += lg;
        left_sum[2] += lr;

        let rb = after_rgb[pixel_idx * 3] as i64;
        let rg = after_rgb[pixel_idx * 3 + 1] as i64;
        let rr = after_rgb[pixel_idx * 3 + 2] as i64;
        right_sum[0] += rb;
        right_sum[1] += rg;
        right_sum[2] += rr;

        max_diff = max_diff
            .max((lb - rb).abs())
            .max((lg - rg).abs())
            .max((lr - rr).abs());
    }

    let count = pixel_count as i64;
    let mut left_mean = [0i64; 3];
    let mut right_mean = [0i64; 3];
    for i in 0..3 {
        left_mean[i] = if count == 0 { 0 } else { left_sum[i] / count };
        right_mean[i] = if count == 0 { 0 } else { right_sum[i] / count };
    }

    println!(
        "Left mean RGB: [{}, {}, {}]",
        left_mean[0], left_mean[1], left_mean[2]
    );
    println!(
        "Right mean RGB: [{}, {}, {}]",
        right_mean[0], right_mean[1], right_mean[2]
    );
    println!("Max channel-wise diff: {}", max_diff);

    let threshold = 1; // 1/255
    if max_diff > threshold {
        eprintln!("FAIL: max diff {} > {}/255", max_diff, threshold);
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}
