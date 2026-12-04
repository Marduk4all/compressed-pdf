//! A/B reports and regression checks.

use std::fmt::Write;

use crate::harness::{PageResult, Summary, summarize};

fn pct(a: f64, b: f64) -> String {
    if a == 0.0 {
        "–".into()
    } else {
        format!("{:+.1} %", (b / a - 1.0) * 100.0)
    }
}

/// Markdown comparison of run A (baseline) and run B (candidate).
pub fn ab_report(a: &[PageResult], b: &[PageResult], name_a: &str, name_b: &str) -> String {
    let (sa, sb) = (summarize(a), summarize(b));
    let mut s = String::new();
    let _ = writeln!(s, "# A/B report\n\nA = `{name_a}`, B = `{name_b}`\n");
    let _ = writeln!(s, "| | A | B | Δ |\n|---|---|---|---|");
    let row = |s: &mut String, n: &str, x: f64, y: f64, d: String| {
        let _ = writeln!(s, "| {n} | {x:.4} | {y:.4} | {d} |");
    };
    row(
        &mut s,
        "output bytes",
        sa.output_bytes as f64,
        sb.output_bytes as f64,
        pct(sa.output_bytes as f64, sb.output_bytes as f64),
    );
    row(
        &mut s,
        "mask bytes",
        sa.mask_bytes as f64,
        sb.mask_bytes as f64,
        pct(sa.mask_bytes as f64, sb.mask_bytes as f64),
    );
    row(
        &mut s,
        "background bytes",
        sa.background_bytes as f64,
        sb.background_bytes as f64,
        pct(sa.background_bytes as f64, sb.background_bytes as f64),
    );
    row(
        &mut s,
        "foreground bytes",
        sa.foreground_bytes as f64,
        sb.foreground_bytes as f64,
        pct(sa.foreground_bytes as f64, sb.foreground_bytes as f64),
    );
    row(
        &mut s,
        "mean PSNR",
        sa.mean_psnr,
        sb.mean_psnr,
        format!("{:+.3}", sb.mean_psnr - sa.mean_psnr),
    );
    row(
        &mut s,
        "mean SSIM",
        sa.mean_ssim,
        sb.mean_ssim,
        format!("{:+.4}", sb.mean_ssim - sa.mean_ssim),
    );
    row(
        &mut s,
        "mean SSIM text",
        sa.mean_ssim_text,
        sb.mean_ssim_text,
        format!("{:+.4}", sb.mean_ssim_text - sa.mean_ssim_text),
    );
    row(
        &mut s,
        "mean SSIM other",
        sa.mean_ssim_other,
        sb.mean_ssim_other,
        format!("{:+.4}", sb.mean_ssim_other - sa.mean_ssim_other),
    );
    row(
        &mut s,
        "runtime ms",
        sa.total_millis as f64,
        sb.total_millis as f64,
        pct(sa.total_millis as f64, sb.total_millis as f64),
    );
    let mut pairs: Vec<(&PageResult, &PageResult)> = a
        .iter()
        .filter_map(|x| {
            b.iter()
                .find(|y| y.file == x.file && y.page == x.page)
                .map(|y| (x, y))
        })
        .collect();
    pairs.sort_by(|p, q| {
        (p.1.ssim_text - p.0.ssim_text).total_cmp(&(q.1.ssim_text - q.0.ssim_text))
    });
    let _ = writeln!(
        s,
        "\n## Largest text-quality losses\n\n| page | ΔSSIM text | Δ bytes |\n|---|---|---|"
    );
    for (x, y) in pairs.iter().take(10) {
        let _ = writeln!(
            s,
            "| {} p{} | {:+.4} | {} |",
            x.file,
            x.page + 1,
            y.ssim_text - x.ssim_text,
            pct(x.output_bytes as f64, y.output_bytes as f64)
        );
    }
    s
}

/// Regression thresholds (see PLAN.md §8.3).
pub struct Thresholds {
    pub max_size_increase: f64,
    pub max_mean_text_ssim_drop: f64,
    pub max_page_text_ssim_drop: f64,
}

impl Default for Thresholds {
    fn default() -> Self {
        Thresholds {
            max_size_increase: 0.01,
            max_mean_text_ssim_drop: 0.005,
            max_page_text_ssim_drop: 0.02,
        }
    }
}

/// Returns the list of violations (empty = pass).
pub fn check(baseline: &[PageResult], new: &[PageResult], t: &Thresholds) -> Vec<String> {
    let (sa, sb): (Summary, Summary) = (summarize(baseline), summarize(new));
    let mut v = Vec::new();
    if sb.errors > sa.errors {
        v.push(format!("errors increased: {} → {}", sa.errors, sb.errors));
    }
    if sb.output_bytes as f64 > sa.output_bytes as f64 * (1.0 + t.max_size_increase) {
        v.push(format!(
            "total size {} → {} bytes ({})",
            sa.output_bytes,
            sb.output_bytes,
            pct(sa.output_bytes as f64, sb.output_bytes as f64)
        ));
    }
    if sb.mean_ssim_text < sa.mean_ssim_text - t.max_mean_text_ssim_drop {
        v.push(format!(
            "mean text SSIM {:.4} → {:.4}",
            sa.mean_ssim_text, sb.mean_ssim_text
        ));
    }
    for x in baseline {
        if let Some(y) = new.iter().find(|y| y.file == x.file && y.page == x.page)
            && y.error.is_none()
            && y.ssim_text < x.ssim_text - t.max_page_text_ssim_drop
        {
            v.push(format!(
                "{} p{}: text SSIM {:.4} → {:.4}",
                x.file,
                x.page + 1,
                x.ssim_text,
                y.ssim_text
            ));
        }
    }
    v
}
