# ADR-0003: GUI with egui/eframe

Status: accepted (planning), implemented in M4

egui/eframe (MIT/Apache): simplest path to a small window; slint rejected for licensing, iced for API churn. The GUI is minimal: "Load files…" button (rfd, xdg portal on Linux), status list, cancel, settings dialog. Output `name-compressed.pdf` next to the input. Drag & drop later.
