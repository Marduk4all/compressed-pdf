//! `tiu-compressed-pdf` – command line interface.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use tiu_compressed_pdf_core::{CancelToken, Config};
use tiu_compressed_pdf_engine::{Engine, ProgressEvent, compressed_path};

#[derive(Parser)]
#[command(
    name = "tiu-compressed-pdf",
    version,
    about = "Compress scanned documents into small MRC PDFs"
)]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Compress files. Output defaults to `<name>-compressed.pdf` next to each input.
    Compress {
        inputs: Vec<PathBuf>,
        /// Output file (only with a single input).
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Built-in profile: archive, standard, smallest, ultra, extreme.
        #[arg(short, long, default_value = "standard")]
        profile: String,
        /// Configuration file (TOML); overrides --profile.
        #[arg(short, long)]
        config: Option<PathBuf>,
        /// Write intermediate images and statistics into this directory.
        #[arg(long)]
        debug_dir: Option<PathBuf>,
        /// Number of worker threads (default: all cores).
        #[arg(short = 'j', long)]
        threads: Option<usize>,
        /// Print a JSON report per file.
        #[arg(long)]
        json: bool,
    },
    /// Print the effective configuration of a profile as TOML.
    DumpConfig {
        #[arg(default_value = "standard")]
        profile: String,
    },
    /// List all registered stage implementations.
    ListStages,
}

fn main() -> ExitCode {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    match run(Cli::parse()) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

fn run(cli: Cli) -> Result<ExitCode, Box<dyn std::error::Error>> {
    match cli.cmd {
        Cmd::DumpConfig { profile } => {
            print!(
                "{}",
                tiu_compressed_pdf_engine::profile(&profile)?.to_toml()?
            );
            Ok(ExitCode::SUCCESS)
        }
        Cmd::ListStages => {
            for (kind, names) in tiu_compressed_pdf_engine::registry().listing() {
                println!("{kind:14} {}", names.join(", "));
            }
            Ok(ExitCode::SUCCESS)
        }
        Cmd::Compress {
            inputs,
            output,
            profile,
            config,
            debug_dir,
            threads,
            json,
        } => {
            if inputs.is_empty() {
                return Err("no input files".into());
            }
            if output.is_some() && inputs.len() > 1 {
                return Err("--output requires exactly one input".into());
            }
            if let Some(n) = threads {
                rayon::ThreadPoolBuilder::new()
                    .num_threads(n)
                    .build_global()?;
            }
            let cfg = match config {
                Some(p) => Config::from_toml(&std::fs::read_to_string(&p)?)?,
                None => tiu_compressed_pdf_engine::profile(&profile)?,
            };
            let mut engine = Engine::new(cfg)?;
            engine.debug_dir = debug_dir;
            let cancel = CancelToken::new();
            let progress = |ev: ProgressEvent| {
                if let ProgressEvent::PageFailed { input, page, error } = ev {
                    eprintln!("{}: page {} failed: {error}", input.display(), page + 1);
                }
            };
            let mut failures = 0;
            for input in &inputs {
                let out = output.clone().unwrap_or_else(|| compressed_path(input));
                match engine.compress_file(input, &out, &progress, &cancel) {
                    Ok(r) => {
                        if json {
                            println!("{}", serde_json::to_string(&r)?);
                        } else {
                            println!(
                                "{} → {}  {} → {} bytes  ({:.1}×){}",
                                input.display(),
                                out.display(),
                                r.input_bytes,
                                r.output_bytes,
                                r.factor(),
                                if r.failed.is_empty() {
                                    String::new()
                                } else {
                                    format!("  {} page(s) failed", r.failed.len())
                                }
                            );
                        }
                        if !r.failed.is_empty() {
                            failures += 1;
                        }
                    }
                    Err(e) => {
                        eprintln!("{}: {e}", input.display());
                        failures += 1;
                    }
                }
            }
            Ok(if failures == 0 {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            })
        }
    }
}
