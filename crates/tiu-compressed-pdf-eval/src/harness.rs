//! Runs a configuration over a corpus and collects per-page results.

use std::path::{Path, PathBuf};
use std::time::Instant;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use tiu_compressed_pdf_core::{CancelToken, NoDebug, PageImage};
use tiu_compressed_pdf_engine::Engine;
use tiu_compressed_pdf_pdf::{DocumentMeta, PdfWriter, WriterOptions};

use crate::metrics::compare;
use crate::reconstruct::reconstruct;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PageResult {
    pub file: String,
    pub category: String,
    pub page: usize,
    pub kind: String,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub mask_bytes: usize,
    pub background_bytes: usize,
    pub foreground_bytes: usize,
    pub psnr: f64,
    pub ssim: f64,
    pub ssim_text: f64,
    pub ssim_other: f64,
    pub millis: u64,
    pub error: Option<String>,
}

/// Collects input files: plain files as given, directories recursively
/// (png/jpg/jpeg/tif/tiff/pdf), sorted for determinism.
pub fn collect_inputs(paths: &[PathBuf]) -> Vec<PathBuf> {
    fn walk(p: &Path, out: &mut Vec<PathBuf>) {
        if p.is_dir() {
            if let Ok(rd) = std::fs::read_dir(p) {
                let mut v: Vec<_> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
                v.sort();
                for e in v {
                    walk(&e, out);
                }
            }
        } else if let Some(ext) = p.extension().and_then(|e| e.to_str())
            && ["png", "jpg", "jpeg", "tif", "tiff", "pdf"]
                .contains(&ext.to_ascii_lowercase().as_str())
        {
            out.push(p.to_path_buf());
        }
    }
    let mut out = Vec::new();
    for p in paths {
        if p.is_file() {
            out.push(p.clone());
        } else {
            walk(p, &mut out);
        }
    }
    out
}

fn single_page_pdf(page: &tiu_compressed_pdf_core::MrcPage) -> Result<u64, String> {
    let mut w = PdfWriter::new(
        Vec::new(),
        WriterOptions {
            object_streams: true,
            keep_font_programs: false,
        },
    )
    .map_err(|e| e.to_string())?;
    w.add_page(page).map_err(|e| e.to_string())?;
    Ok(w.finish(&DocumentMeta::default())
        .map_err(|e| e.to_string())?
        .len() as u64)
}

/// Evaluates all pages of all inputs. Pages are processed in parallel;
/// results are returned in input order.
pub fn run(engine: &Engine, inputs: &[PathBuf], save_images: Option<&Path>) -> Vec<PageResult> {
    let mut jobs = Vec::new();
    for f in inputs {
        let n = tiu_compressed_pdf_io::open(f, engine.config().working.default_dpi)
            .map(|s| s.page_count())
            .unwrap_or(0);
        let bytes = std::fs::metadata(f).map(|m| m.len()).unwrap_or(0);
        for p in 0..n.max(1) {
            jobs.push((f.clone(), p, bytes / n.max(1) as u64));
        }
    }
    jobs.par_iter()
        .map(|(f, page, input_bytes)| {
            let category = f
                .parent()
                .and_then(|p| p.file_name())
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let mut r = PageResult {
                file: f.display().to_string(),
                category,
                page: *page,
                kind: String::new(),
                input_bytes: *input_bytes,
                output_bytes: 0,
                mask_bytes: 0,
                background_bytes: 0,
                foreground_bytes: 0,
                psnr: 0.0,
                ssim: 0.0,
                ssim_text: 0.0,
                ssim_other: 0.0,
                millis: 0,
                error: None,
            };
            let res = (|| -> Result<(), String> {
                let input = tiu_compressed_pdf_io::open(f, engine.config().working.default_dpi)
                    .map_err(|e| e.to_string())?
                    .page(*page)
                    .map_err(|e| e.to_string())?;
                let orig = input.image.luma();
                let size = input.image.size();
                let t = Instant::now();
                let out = engine
                    .pipeline()
                    .run_page(input, &mut NoDebug, &CancelToken::new())
                    .map_err(|e| e.to_string())?;
                r.millis = t.elapsed().as_millis() as u64;
                r.kind = format!(
                    "{:?}",
                    out.stats
                        .kind
                        .unwrap_or(tiu_compressed_pdf_core::PageKind::Mixed)
                );
                r.mask_bytes = out.stats.mask_bytes;
                r.background_bytes = out.stats.background_bytes;
                r.foreground_bytes = out.stats.foreground_bytes;
                r.output_bytes = single_page_pdf(&out)?;
                let rec = reconstruct(&out, size)?;
                if let Some(dir) = save_images {
                    use tiu_compressed_pdf_core::debug::{DebugImage, DebugSink};
                    let stem = f
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let mut sink = tiu_compressed_pdf_engine::DirDebugSink::new(
                        dir.to_path_buf(),
                        format!("{stem}_p{:03}", page + 1),
                    );
                    sink.image(
                        "recon",
                        "page",
                        DebugImage::Page(&PageImage::Rgb(rec.image.clone())),
                    );
                }
                let q = compare(&orig, &PageImage::Rgb(rec.image).luma(), &rec.ink);
                r.psnr = q.psnr;
                r.ssim = q.ssim;
                r.ssim_text = q.ssim_text;
                r.ssim_other = q.ssim_other;
                Ok(())
            })();
            r.error = res.err();
            r
        })
        .collect()
}

/// Aggregate over pages without errors.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Summary {
    pub pages: usize,
    pub errors: usize,
    pub input_bytes: u64,
    pub output_bytes: u64,
    pub mask_bytes: u64,
    pub background_bytes: u64,
    pub foreground_bytes: u64,
    pub mean_psnr: f64,
    pub mean_ssim: f64,
    pub mean_ssim_text: f64,
    pub mean_ssim_other: f64,
    pub total_millis: u64,
}

pub fn summarize(rs: &[PageResult]) -> Summary {
    let ok: Vec<&PageResult> = rs.iter().filter(|r| r.error.is_none()).collect();
    let n = ok.len().max(1) as f64;
    Summary {
        pages: ok.len(),
        errors: rs.len() - ok.len(),
        input_bytes: ok.iter().map(|r| r.input_bytes).sum(),
        output_bytes: ok.iter().map(|r| r.output_bytes).sum(),
        mask_bytes: ok.iter().map(|r| r.mask_bytes as u64).sum(),
        background_bytes: ok.iter().map(|r| r.background_bytes as u64).sum(),
        foreground_bytes: ok.iter().map(|r| r.foreground_bytes as u64).sum(),
        mean_psnr: ok.iter().map(|r| r.psnr.min(60.0)).sum::<f64>() / n,
        mean_ssim: ok.iter().map(|r| r.ssim).sum::<f64>() / n,
        mean_ssim_text: ok.iter().map(|r| r.ssim_text).sum::<f64>() / n,
        mean_ssim_other: ok.iter().map(|r| r.ssim_other).sum::<f64>() / n,
        total_millis: ok.iter().map(|r| r.millis).sum(),
    }
}

/// Writes `pages.csv`, `pages.json` and `summary.json` into `dir`.
pub fn write_results(dir: &Path, rs: &[PageResult]) -> std::io::Result<Summary> {
    std::fs::create_dir_all(dir)?;
    let mut csv = String::from(
        "file,category,page,kind,input_bytes,output_bytes,mask_bytes,background_bytes,foreground_bytes,psnr,ssim,ssim_text,ssim_other,millis,error\n",
    );
    for r in rs {
        csv.push_str(&format!(
            "\"{}\",{},{},{},{},{},{},{},{},{:.3},{:.5},{:.5},{:.5},{},\"{}\"\n",
            r.file,
            r.category,
            r.page + 1,
            r.kind,
            r.input_bytes,
            r.output_bytes,
            r.mask_bytes,
            r.background_bytes,
            r.foreground_bytes,
            r.psnr,
            r.ssim,
            r.ssim_text,
            r.ssim_other,
            r.millis,
            r.error.clone().unwrap_or_default()
        ));
    }
    std::fs::write(dir.join("pages.csv"), csv)?;
    std::fs::write(
        dir.join("pages.json"),
        serde_json::to_string_pretty(rs).unwrap_or_default(),
    )?;
    let s = summarize(rs);
    std::fs::write(
        dir.join("summary.json"),
        serde_json::to_string_pretty(&s).unwrap_or_default(),
    )?;
    Ok(s)
}
