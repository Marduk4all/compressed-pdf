//! 8-bit interleaved images.

use crate::error::StageError;
use crate::geom::Size;

/// Row alignment in bytes; leaves room for SIMD kernels without API changes.
const ROW_ALIGN: usize = 32;

/// Interleaved 8-bit image with `C` channels (1 = gray, 3 = RGB).
/// Rows are padded to `stride` bytes; padding bytes are always zero.
#[derive(Clone, PartialEq, Eq)]
pub struct Image8<const C: usize> {
    data: Vec<u8>,
    size: Size,
    stride: usize,
}

pub type GrayImage = Image8<1>;
pub type RgbImage = Image8<3>;

impl<const C: usize> std::fmt::Debug for Image8<C> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Image8<{C}>({}x{})", self.size.width, self.size.height)
    }
}

impl<const C: usize> Image8<C> {
    /// New image filled with `fill` in every channel.
    pub fn new_filled(size: Size, fill: u8) -> Self {
        let stride = (size.width as usize * C).div_ceil(ROW_ALIGN) * ROW_ALIGN;
        let mut img = Image8 {
            data: vec![0; stride * size.height as usize],
            size,
            stride,
        };
        if fill != 0 {
            for y in 0..size.height {
                img.row_mut(y).fill(fill);
            }
        }
        img
    }

    /// New black image.
    pub fn new(size: Size) -> Self {
        Self::new_filled(size, 0)
    }

    /// Builds an image from tightly packed rows (`width * C` bytes per row).
    pub fn from_packed(size: Size, packed: &[u8]) -> Result<Self, StageError> {
        let row_len = size.width as usize * C;
        if packed.len() != row_len * size.height as usize {
            return Err(StageError::InvalidInput(format!(
                "buffer has {} bytes, expected {}",
                packed.len(),
                row_len * size.height as usize
            )));
        }
        let mut img = Self::new(size);
        for (y, src) in packed.chunks_exact(row_len.max(1)).enumerate() {
            img.row_mut(y as u32).copy_from_slice(src);
        }
        Ok(img)
    }

    pub fn size(&self) -> Size {
        self.size
    }
    pub fn width(&self) -> u32 {
        self.size.width
    }
    pub fn height(&self) -> u32 {
        self.size.height
    }
    pub fn stride(&self) -> usize {
        self.stride
    }

    /// Pixel bytes of row `y` (without padding).
    pub fn row(&self, y: u32) -> &[u8] {
        let start = y as usize * self.stride;
        &self.data[start..start + self.size.width as usize * C]
    }

    pub fn row_mut(&mut self, y: u32) -> &mut [u8] {
        let start = y as usize * self.stride;
        let len = self.size.width as usize * C;
        &mut self.data[start..start + len]
    }

    pub fn pixel(&self, x: u32, y: u32) -> [u8; C] {
        let i = y as usize * self.stride + x as usize * C;
        let mut p = [0u8; C];
        p.copy_from_slice(&self.data[i..i + C]);
        p
    }

    pub fn set_pixel(&mut self, x: u32, y: u32, p: [u8; C]) {
        let i = y as usize * self.stride + x as usize * C;
        self.data[i..i + C].copy_from_slice(&p);
    }

    /// Tightly packed copy (`width * C` bytes per row), as encoders expect.
    pub fn to_packed(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.size.width as usize * C * self.size.height as usize);
        for y in 0..self.size.height {
            out.extend_from_slice(self.row(y));
        }
        out
    }
}

/// A page raster: gray pages stay gray end-to-end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageImage {
    Gray(GrayImage),
    Rgb(RgbImage),
}

impl PageImage {
    pub fn size(&self) -> Size {
        match self {
            PageImage::Gray(i) => i.size(),
            PageImage::Rgb(i) => i.size(),
        }
    }
    pub fn channels(&self) -> usize {
        match self {
            PageImage::Gray(_) => 1,
            PageImage::Rgb(_) => 3,
        }
    }
    /// Luminance (BT.601 integer weights 77/150/29).
    pub fn luma(&self) -> GrayImage {
        match self {
            PageImage::Gray(g) => g.clone(),
            PageImage::Rgb(rgb) => map_rgb_to_gray(rgb, |p| {
                ((77 * p[0] as u32 + 150 * p[1] as u32 + 29 * p[2] as u32 + 128) >> 8) as u8
            }),
        }
    }
    /// Minimum of R, G, B: makes colored ink on light paper dark.
    pub fn min_channel(&self) -> GrayImage {
        match self {
            PageImage::Gray(g) => g.clone(),
            PageImage::Rgb(rgb) => map_rgb_to_gray(rgb, |p| p[0].min(p[1]).min(p[2])),
        }
    }
    /// Pixel as RGB regardless of storage.
    pub fn rgb_at(&self, x: u32, y: u32) -> [u8; 3] {
        match self {
            PageImage::Gray(g) => {
                let v = g.pixel(x, y)[0];
                [v, v, v]
            }
            PageImage::Rgb(c) => c.pixel(x, y),
        }
    }
}

fn map_rgb_to_gray(rgb: &RgbImage, f: impl Fn(&[u8]) -> u8) -> GrayImage {
    let mut out = GrayImage::new(rgb.size());
    for y in 0..rgb.height() {
        let src = rgb.row(y);
        for (d, s) in out.row_mut(y).iter_mut().zip(src.as_chunks::<3>().0) {
            *d = f(s);
        }
    }
    out
}
