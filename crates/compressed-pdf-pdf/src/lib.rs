//! PDF output for MRC pages.
//!
//! A small streaming writer: image streams are written as soon as a page is
//! added; the small dictionaries (catalog, pages, page, info) are collected
//! into object streams and indexed by a cross-reference stream (PDF 1.5).
//! Output is deterministic: no dates, `/ID` is a hash of the content.
//! See ADR-0004 and ADR-0005.

mod document;
mod object;
mod writer;

pub use document::{Document, Replacement, write_document};
pub use object::{Dict, Obj};
pub use writer::{DocumentMeta, PdfError, PdfWriter, WriterOptions};
