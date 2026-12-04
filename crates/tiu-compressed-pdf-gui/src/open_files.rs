//! Dateien, mit denen das Programm geöffnet wird:
//! - Kommandozeile (Linux-Startmenü `%F`, Windows: Datei auf die .exe ziehen),
//! - macOS: Dateien auf das Programm-Icon (Finder/Dock) ziehen oder
//!   „Öffnen mit“ – auch beim Start des Programms.
//!
//! Die Pfade landen in einer Warteschlange; die App holt sie in jedem Frame
//! ab und komprimiert sie sofort.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use eframe::egui;

static QUEUE: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static CTX: OnceLock<egui::Context> = OnceLock::new();

/// Legt Pfade in die Warteschlange und weckt die Oberfläche.
pub fn push(paths: impl IntoIterator<Item = PathBuf>) {
    if let Ok(mut q) = QUEUE.lock() {
        q.extend(paths);
    }
    if let Some(ctx) = CTX.get() {
        ctx.request_repaint();
    }
}

/// Holt alle wartenden Pfade.
pub fn take() -> Vec<PathBuf> {
    QUEUE
        .lock()
        .map(|mut q| std::mem::take(&mut *q))
        .unwrap_or_default()
}

/// Damit Ereignisse von außen ein Neuzeichnen auslösen.
pub fn set_context(ctx: &egui::Context) {
    let _ = CTX.set(ctx.clone());
}

/// Vor `eframe::run_native` aufrufen.
pub fn install() {
    push(
        std::env::args_os()
            .skip(1)
            .map(PathBuf::from)
            .filter(|p| !p.as_os_str().to_string_lossy().starts_with("-psn_")),
    );
    #[cfg(target_os = "macos")]
    macos::install();
}

#[cfg(target_os = "macos")]
mod macos {
    //! macOS liefert abgelegte Dateien als Apple-Event „Dokumente öffnen“
    //! (`kAEOpenDocuments`), nicht über die Kommandozeile. winit verwendet den
    //! App-Delegate selbst (ein eigener Delegate bringt winit 0.30 zum Absturz),
    //! deshalb wird direkt ein Handler beim NSAppleEventManager registriert.
    //! Zeitpunkt: `NSApplicationWillFinishLaunchingNotification` – AppKit hat dann
    //! seine Standard-Handler installiert, eigene ersetzen sie (Apple-Doku), und das
    //! Ereignis beim Start (Datei auf das Icon gezogen) ist noch nicht zugestellt.
    //!
    //! `unsafe`: Objective-C-Laufzeitaufrufe (Klasse deklarieren, Observer und
    //! Event-Handler registrieren). Kein Speicherzugriff über Rohzeiger.
    #![allow(unsafe_code)]

    use std::path::PathBuf;

    use objc2::rc::Retained;
    use objc2::runtime::{NSObject, NSObjectProtocol};
    use objc2::{ClassType, DeclaredClass, declare_class, msg_send, msg_send_id, mutability, sel};
    use objc2_app_kit::NSApplicationWillFinishLaunchingNotification;
    use objc2_foundation::{
        MainThreadMarker, NSAppleEventDescriptor, NSAppleEventManager, NSNotification,
        NSNotificationCenter,
    };

    const K_CORE_EVENT_CLASS: u32 = u32::from_be_bytes(*b"aevt");
    const K_AE_OPEN_DOCUMENTS: u32 = u32::from_be_bytes(*b"odoc");
    const KEY_DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");

    declare_class!(
        struct OpenHandler;

        unsafe impl ClassType for OpenHandler {
            type Super = NSObject;
            type Mutability = mutability::MainThreadOnly;
            const NAME: &'static str = "TiuCompressedPdfOpenHandler";
        }

        impl DeclaredClass for OpenHandler {}

        unsafe impl NSObjectProtocol for OpenHandler {}

        unsafe impl OpenHandler {
            #[method(willFinishLaunching:)]
            fn will_finish_launching(&self, _note: &NSNotification) {
                // Nicht in objc2-foundation 0.2 generiert (AEEventClass aus
                // CoreServices): direkter Nachrichtenaufruf, FourCharCode = u32.
                unsafe {
                    let mgr = NSAppleEventManager::sharedAppleEventManager();
                    let _: () = msg_send![
                        &*mgr,
                        setEventHandler: self,
                        andSelector: sel!(handleOpenDocuments:withReplyEvent:),
                        forEventClass: K_CORE_EVENT_CLASS,
                        andEventID: K_AE_OPEN_DOCUMENTS
                    ];
                }
            }

            #[method(handleOpenDocuments:withReplyEvent:)]
            fn handle_open_documents(&self, event: &NSAppleEventDescriptor, _reply: &NSAppleEventDescriptor) {
                let mut paths = Vec::new();
                let list: Option<Retained<NSAppleEventDescriptor>> =
                    unsafe { msg_send_id![event, paramDescriptorForKeyword: KEY_DIRECT_OBJECT] };
                if let Some(list) = list {
                    let n = unsafe { list.numberOfItems() };
                    for i in 1..=n {
                        let path = unsafe { list.descriptorAtIndex(i) }
                            .and_then(|item| unsafe { item.fileURLValue() })
                            .and_then(|url| unsafe { url.path() });
                        if let Some(p) = path {
                            paths.push(PathBuf::from(p.to_string()));
                        }
                    }
                }
                super::push(paths);
            }
        }
    );

    pub fn install() {
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let handler: Retained<OpenHandler> =
            unsafe { msg_send_id![super(mtm.alloc().set_ivars(())), init] };
        unsafe {
            NSNotificationCenter::defaultCenter().addObserver_selector_name_object(
                &handler,
                sel!(willFinishLaunching:),
                Some(NSApplicationWillFinishLaunchingNotification),
                None,
            );
        }
        // Event-Manager und Notification-Center halten das Objekt nicht fest.
        std::mem::forget(handler);
    }
}
