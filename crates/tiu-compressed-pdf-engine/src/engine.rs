//! File-level compression with parallel page processing.

use std::path::{Path, PathBuf};

use rayon::prelude::*;
use serde::Serialize;
use thiserror::Error;
use tiu_compressed_pdf_core::config::BlankPages;
use tiu_compressed_pdf_core::page::{MrcPage, PageKind, PageStats};
use tiu_compressed_pdf_core::{
    CancelToken, Config, ConfigError, InputError, NoDebug, PageError, Pipeline,
};
use tiu_compressed_pdf_pdf::{DocumentMeta, PdfError, PdfWriter, WriterOptions};

use crate::DirDebugSink;

#[derive(Debug, Error)]
pub enum EngineError {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error(transparent)]
    Input(#[from] InputError),
    #[error(transparent)]
    Pdf(#[from] PdfError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("cancelled")]
    Cancelled,
    #[error("the PDF is already compact; no output written")]
    NotSmaller,
    #[error("no page could be compressed ({0})")]
    NoPages(String),
}

/// Progress notifications (sent from worker threads).
#[derive(Clone, Debug)]
pub enum ProgressEvent {
    FileStarted {
        input: PathBuf,
        pages: usize,
    },
    PageDone {
        input: PathBuf,
        page: usize,
    },
    PageFailed {
        input: PathBuf,
        page: usize,
        error: String,
    },
}

#[derive(Clone, Debug, Serialize)]
pub struct PageFailure {
    pub page: usize,
    pub error: String,
}

/// Result of compressing one file.
#[derive(Clone, Debug, Serialize)]
pub struct FileReport {
    pub input: PathBuf,
    pub output: PathBuf,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub pages: Vec<PageStats>,
    pub failed: Vec<PageFailure>,
}

impl FileReport {
    /// Input size divided by output size.
    pub fn factor(&self) -> f64 {
        self.input_bytes as f64 / self.output_bytes.max(1) as f64
    }
}

/// `dir/name.ext` → `dir/name-compressed.pdf`, or `-compressed-2.pdf`, … if taken.
pub fn compressed_path(input: &Path) -> PathBuf {
    let stem = input
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output".into());
    let dir = input.parent().unwrap_or(Path::new(""));
    let mut n = 1;
    loop {
        let name = if n == 1 {
            format!("{stem}-compressed.pdf")
        } else {
            format!("{stem}-compressed-{n}.pdf")
        };
        let p = dir.join(name);
        if !p.exists() {
            return p;
        }
        n += 1;
    }
}

/// Configured compressor. Cheap to share between threads.
pub struct Engine {
    pipeline: Pipeline,
    /// When set, every page writes intermediate results here.
    pub debug_dir: Option<PathBuf>,
}

impl Engine {
    pub fn new(cfg: Config) -> Result<Self, EngineError> {
        let pipeline = crate::registry().build_pipeline(&cfg)?;
        Ok(Engine {
            pipeline,
            debug_dir: None,
        })
    }

    pub fn config(&self) -> &Config {
        self.pipeline.config()
    }

    /// The page pipeline (used by the evaluation harness).
    pub fn pipeline(&self) -> &Pipeline {
        &self.pipeline
    }

    /// Compresses `input` into `output`. Failing pages are skipped and
    /// reported; the file fails only if no page succeeds.
    pub fn compress_file(
        &self,
        input: &Path,
        output: &Path,
        progress: &(dyn Fn(ProgressEvent) + Sync),
        cancel: &CancelToken,
    ) -> Result<FileReport, EngineError> {
        let cfg = self.pipeline.config();
        let input_bytes = std::fs::metadata(input)?.len();
        // PDFs with digitally created pages are rewritten, not rebuilt.
        if let Some(doc) = tiu_compressed_pdf_io::open_digital(input, cfg.working.default_dpi)? {
            return self.compress_digital(doc, input, output, progress, cancel);
        }
        let mut source = tiu_compressed_pdf_io::open(input, cfg.working.default_dpi)?;
        let count = source.page_count();
        progress(ProgressEvent::FileStarted {
            input: input.to_path_buf(),
            pages: count,
        });

        // Process in chunks of `threads` pages: bounded memory, ordered output.
        let chunk = rayon::current_num_threads().max(1);
        let mut pages: Vec<MrcPage> = Vec::new();
        let mut failed = Vec::new();
        let mut index = 0;
        while index < count {
            if cancel.is_cancelled() {
                return Err(EngineError::Cancelled);
            }
            let end = (index + chunk).min(count);
            let mut inputs = Vec::new();
            for i in index..end {
                inputs.push((i, source.page(i)));
            }
            let results: Vec<(usize, Result<MrcPage, String>)> = inputs
                .into_par_iter()
                .map(|(i, inp)| {
                    let r = match inp {
                        Err(e) => Err(e.to_string()),
                        Ok(inp) => {
                            if inp.dpi_assumed {
                                log::warn!(
                                    "{} page {}: no resolution, assuming {} dpi",
                                    input.display(),
                                    i + 1,
                                    cfg.working.default_dpi
                                );
                            }
                            let res = match &self.debug_dir {
                                Some(dir) => {
                                    let stem = input
                                        .file_stem()
                                        .map(|s| s.to_string_lossy().into_owned())
                                        .unwrap_or_default();
                                    let mut sink = DirDebugSink::new(
                                        dir.clone(),
                                        format!("{stem}_p{:03}", i + 1),
                                    );
                                    self.pipeline.run_page(inp, &mut sink, cancel)
                                }
                                None => self.pipeline.run_page(inp, &mut NoDebug, cancel),
                            };
                            res.map_err(|e| match e {
                                PageError::Cancelled => "cancelled".to_string(),
                                other => other.to_string(),
                            })
                        }
                    };
                    match &r {
                        Ok(_) => progress(ProgressEvent::PageDone {
                            input: input.to_path_buf(),
                            page: i,
                        }),
                        Err(e) => progress(ProgressEvent::PageFailed {
                            input: input.to_path_buf(),
                            page: i,
                            error: e.clone(),
                        }),
                    }
                    (i, r)
                })
                .collect();
            for (i, r) in results {
                match r {
                    Ok(p) => {
                        if !(p.stats.kind == Some(PageKind::Blank)
                            && cfg.pdf.blank_pages == BlankPages::Drop)
                        {
                            pages.push(p);
                        }
                    }
                    Err(e) => failed.push(PageFailure { page: i, error: e }),
                }
            }
            index = end;
        }
        if cancel.is_cancelled() {
            return Err(EngineError::Cancelled);
        }
        if pages.is_empty() {
            let first = failed
                .first()
                .map(|f| format!("page {}: {}", f.page + 1, f.error))
                .unwrap_or_else(|| "only blank pages".into());
            return Err(EngineError::NoPages(first));
        }

        // Write to a temp file, then rename: never leaves a half-written PDF.
        let tmp = output.with_extension("pdf.part");
        let file = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
        let write = || -> Result<(), EngineError> {
            let mut w = PdfWriter::new(
                file,
                WriterOptions {
                    object_streams: cfg.pdf.object_streams,
                    keep_font_programs: cfg.pdf.text_layer
                        == tiu_compressed_pdf_core::config::TextLayerMode::KeepFonts,
                },
            )?;
            for p in &pages {
                w.add_page(p)?;
            }
            let meta = DocumentMeta {
                producer: format!("TIU Compressed PDF {}", env!("CARGO_PKG_VERSION")),
                config_json: if cfg.pdf.embed_config {
                    Some(cfg.to_json()?)
                } else {
                    None
                },
            };
            w.finish(&meta)?;
            Ok(())
        };
        if let Err(e) = write() {
            let _ = std::fs::remove_file(&tmp);
            return Err(e);
        }
        std::fs::rename(&tmp, output)?;
        Ok(FileReport {
            input: input.to_path_buf(),
            output: output.to_path_buf(),
            input_bytes,
            output_bytes: std::fs::metadata(output)?.len(),
            pages: pages.into_iter().map(|p| p.stats).collect(),
            failed,
        })
    }
}
