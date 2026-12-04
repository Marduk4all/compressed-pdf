//! Debug sink writing PNG images and JSON statistics into a directory.

use std::fs;
use std::path::PathBuf;

use tiu_compressed_pdf_core::debug::{DebugImage, DebugSink};
use tiu_compressed_pdf_core::{Bitmap, PageImage};

/// Writes `<dir>/<prefix>_<stage>_<name>.png|json`. Errors are logged, never fatal.
pub struct DirDebugSink {
    dir: PathBuf,
    prefix: String,
    stats: serde_json::Map<String, serde_json::Value>,
}

impl DirDebugSink {
    pub fn new(dir: PathBuf, prefix: String) -> Self {
        DirDebugSink {
            dir,
            prefix,
            stats: serde_json::Map::new(),
        }
    }

    fn write_png(
        &self,
        file: &str,
        w: u32,
        h: u32,
        color: png::ColorType,
        depth: png::BitDepth,
        data: &[u8],
    ) {
        let path = self.dir.join(file);
        let res = (|| -> Result<(), Box<dyn std::error::Error>> {
            fs::create_dir_all(&self.dir)?;
            let f = std::io::BufWriter::new(fs::File::create(&path)?);
            let mut enc = png::Encoder::new(f, w, h);
            enc.set_color(color);
            enc.set_depth(depth);
            enc.write_header()?.write_image_data(data)?;
            Ok(())
        })();
        if let Err(e) = res {
            log::warn!("debug output {}: {e}", path.display());
        }
    }
}

fn bits_for_png(b: &Bitmap) -> Vec<u8> {
    // PNG gray 1-bit: 0 = black. Show ink black on white.
    b.inverted().to_packed()
}

impl DebugSink for DirDebugSink {
    fn enabled(&self) -> bool {
        true
    }

    fn image(&mut self, stage: &str, name: &str, img: DebugImage<'_>) {
        let file = format!("{}_{stage}_{name}.png", self.prefix);
        match img {
            DebugImage::Gray(g) => self.write_png(
                &file,
                g.width(),
                g.height(),
                png::ColorType::Grayscale,
                png::BitDepth::Eight,
                &g.to_packed(),
            ),
            DebugImage::Page(PageImage::Gray(g)) => self.write_png(
                &file,
                g.width(),
                g.height(),
                png::ColorType::Grayscale,
                png::BitDepth::Eight,
                &g.to_packed(),
            ),
            DebugImage::Page(PageImage::Rgb(c)) => self.write_png(
                &file,
                c.width(),
                c.height(),
                png::ColorType::Rgb,
                png::BitDepth::Eight,
                &c.to_packed(),
            ),
            DebugImage::Bits(b) => self.write_png(
                &file,
                b.width(),
                b.height(),
                png::ColorType::Grayscale,
                png::BitDepth::One,
                &bits_for_png(b),
            ),
        }
    }

    fn stats(&mut self, stage: &str, name: &str, value: serde_json::Value) {
        self.stats.insert(format!("{stage}.{name}"), value);
    }
}

impl Drop for DirDebugSink {
    fn drop(&mut self) {
        if self.stats.is_empty() {
            return;
        }
        let path = self.dir.join(format!("{}_stats.json", self.prefix));
        let text = serde_json::to_string_pretty(&self.stats).unwrap_or_default();
        if let Err(e) = fs::create_dir_all(&self.dir).and_then(|_| fs::write(&path, text)) {
            log::warn!("debug output {}: {e}", path.display());
        }
    }
}
