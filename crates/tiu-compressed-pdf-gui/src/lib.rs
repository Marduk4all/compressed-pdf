//! TIU Compressed PDF – Oberfläche: Dateien ablegen oder laden, jede wird zu
//! `<Name>-compressed.pdf` neben dem Original. Einstellungen per Dialog.

#![cfg_attr(test, allow(clippy::unwrap_used))]

pub mod app;
pub mod flags;
pub mod header;
pub mod i18n;
pub mod open_files;
pub mod settings;
pub mod theme;
