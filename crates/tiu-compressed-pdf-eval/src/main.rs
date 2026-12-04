//! `tiu-compressed-pdf-eval run | ab | check`.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use tiu_compressed_pdf_core::Config;
use tiu_compressed_pdf_eval::harness::{PageResult, collect_inputs, run, write_results};
use tiu_compressed_pdf_eval::report::{Thresholds, ab_report, check};

#[derive(Parser)]
#[command(
    name = "tiu-compressed-pdf-eval",
    about = "Evaluate MRC compression quality and size"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Run a profile/config over inputs (files or directories).
    Run {
        inputs: Vec<PathBuf>,
        #[arg(short, long, default_value = "standard")]
        profile: String,
        #[arg(short, long)]
        config: Option<PathBuf>,
        /// Output directory for pages.csv / pages.json / summary.json.
        #[arg(short, long)]
        out: PathBuf,
        /// Also save every reconstructed page as PNG into `<out>/images`.
        #[arg(long)]
        save_images: bool,
    },
    /// Compare two result directories (A = baseline, B = candidate).
    Ab {
        a: PathBuf,
        b: PathBuf,
        #[arg(short, long)]
        report: Option<PathBuf>,
    },
    /// Fail if `new` regresses against `baseline`.
    Check { baseline: PathBuf, new: PathBuf },
}

fn load(dir: &std::path::Path) -> Result<Vec<PageResult>, Box<dyn std::error::Error>> {
    Ok(serde_json::from_str(&std::fs::read_to_string(
        dir.join("pages.json"),
    )?)?)
}

fn main() -> ExitCode {
    match real_main() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

fn real_main() -> Result<ExitCode, Box<dyn std::error::Error>> {
    match Cli::parse().cmd {
        Cmd::Run {
            inputs,
            profile,
            config,
            out,
            save_images,
        } => {
            let cfg = match config {
                Some(p) => Config::from_toml(&std::fs::read_to_string(p)?)?,
                None => tiu_compressed_pdf_engine::profile(&profile)?,
            };
            let engine = tiu_compressed_pdf_engine::Engine::new(cfg)?;
            let files = collect_inputs(&inputs);
            let img_dir = out.join("images");
            let rs = run(&engine, &files, save_images.then_some(img_dir.as_path()));
            let s = write_results(&out, &rs)?;
            println!("{}", serde_json::to_string_pretty(&s)?);
            for r in rs.iter().filter(|r| r.error.is_some()) {
                eprintln!(
                    "{} p{}: {}",
                    r.file,
                    r.page + 1,
                    r.error.clone().unwrap_or_default()
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Ab { a, b, report } => {
            let md = ab_report(
                &load(&a)?,
                &load(&b)?,
                &a.display().to_string(),
                &b.display().to_string(),
            );
            match report {
                Some(p) => std::fs::write(p, &md)?,
                None => print!("{md}"),
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Check { baseline, new } => {
            let v = check(&load(&baseline)?, &load(&new)?, &Thresholds::default());
            if v.is_empty() {
                println!("ok: no regression");
                Ok(ExitCode::SUCCESS)
            } else {
                for x in &v {
                    println!("REGRESSION: {x}");
                }
                Ok(ExitCode::from(1))
            }
        }
    }
}
