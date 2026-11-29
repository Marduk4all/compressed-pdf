//! Basic geometry types.

use serde::{Deserialize, Serialize};

/// Resolution in dots per inch. Separate x/y because some scanners differ.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dpi {
    pub x: f32,
    pub y: f32,
}

impl Dpi {
    pub const fn uniform(v: f32) -> Self {
        Dpi { x: v, y: v }
    }
    /// Mean of x and y resolution.
    pub fn mean(self) -> f32 {
        (self.x + self.y) / 2.0
    }
    /// Converts a length in millimetres to pixels (rounded, at least 1).
    pub fn mm_to_px(self, mm: f32) -> u32 {
        ((mm / 25.4 * self.mean()).round() as u32).max(1)
    }
}

/// Image size in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

impl Size {
    pub const fn new(width: u32, height: u32) -> Self {
        Size { width, height }
    }
    pub fn area(self) -> u64 {
        self.width as u64 * self.height as u64
    }
    /// Scales by `s`, rounding up, never below 1×1.
    pub fn scaled(self, s: f32) -> Size {
        Size {
            width: ((self.width as f32 * s).ceil() as u32).max(1),
            height: ((self.height as f32 * s).ceil() as u32).max(1),
        }
    }
}

/// Axis-aligned rectangle in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}
