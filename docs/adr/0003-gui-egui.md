# ADR-0003: GUI with egui/eframe

Status: accepted, implemented in M4 (eframe 0.37, glow backend, rfd 0.18 with xdg-portal)

egui/eframe (MIT/Apache): simplest path to a small window; slint rejected for licensing, iced for API churn. The GUI is minimal: "Load files…" button (rfd, xdg portal on Linux), status list, cancel, settings dialog. Output `name-compressed.pdf` next to the input. Update: drag & drop added (large drop zone, folders allowed); design and red palette follow the sibling projects TIU Audio Leveler / TIU Audio Ducker (`theme.rs`). macOS app bundle via `scripts/macos-app.sh`, Linux desktop entry via `scripts/linux-desktop.sh`, Windows without console (`windows_subsystem`).

Files dropped on the app icon: command-line arguments (Linux `%F`, Windows) plus, on macOS, an Apple Event handler for `kAEOpenDocuments` registered at `NSApplicationWillFinishLaunchingNotification` (`open_files.rs`). A custom NSApplicationDelegate is not possible: winit 0.30.13 owns the delegate and panics if it is replaced. Info.plist declares PDF/PNG/JPEG/TIFF/folders with rank `Alternate`. This module is the only `unsafe` code (Objective-C runtime calls).
