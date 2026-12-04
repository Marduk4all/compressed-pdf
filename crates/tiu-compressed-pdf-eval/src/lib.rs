//! Evaluation harness for the MRC compressor.
//!
//! * [`reconstruct`] composes an [`MrcPage`] back into a raster exactly as a
//!   PDF viewer would (own decoders, bilinear upscaling of images).
//! * [`metrics`] computes PSNR and SSIM on luma, split into text blocks
//!   (8×8 blocks containing ink) and other blocks.
//! * [`harness`] runs a configuration over a corpus and writes CSV/JSON.
//! * [`report`] compares two runs (A/B) and checks against a baseline.

pub mod harness;
pub mod metrics;
pub mod reconstruct;
pub mod report;
