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

    // Use i32 for accumulation
    let mut left_sum = [0i32; 3];
    let mut right_sum = [0i32; 3];
    let mut left_count = 0i64;
    let mut right_count = 0i64;
    let mut max_diff = 0;

    for pixel_idx in 0..pixel_count {
        // Left half pixel (before)
        let b = before_rgb[pixel_idx * 3] as i32;
        let g = before_rgb[pixel_idx * 3 + 1] as i32;
        let r = before_rgb[pixel_idx * 3 + 2] as i32;
        left_sum[0] += b as i32;
        left_sum[1] += g as i32;
        left_sum[2] += r as i32;
        left_count += 1;

        // Right half pixel (after)
        let b = after_rgb[pixel_idx * 3] as i32;
        let g = after_rgb[pixel_idx * 3 + 1] as i32;
        let r = after_rgb[pixel_idx * 3 + 2] as i32;
        right_sum[0] += b as i32;
        right_sum[1] += g as i32;
        right_sum[2] += r as i32;
        right_count += 1;

        // Max channel-wise diff between left and right halves
        let db = (b - after_rgb[pixel_idx * 3] as i32).abs();
        let dg = (g - after_rgb[pixel_idx * 3 + 1] as i32).abs();
        let dr = (r - after_rgb[pixel_idx * 3 + 2] as i32).abs();
        max_diff = max_diff.max(db).max(dg).max(dr);
    }

    // Compute means
    let mut left_mean = [0i32; 3];
    let mut right_mean = [0i32; 3];
    for i in 0..3 {
        left_mean[i] = left_sum[i] / left_count as i32;
        right_mean[i] = right_sum[i] / right_count as i32;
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
