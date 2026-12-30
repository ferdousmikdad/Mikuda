//! Mikuda's windows: see-through panels, above everything, on every desktop
//! and over full-screen apps, with no icon in the Dock. They never take the
//! keyboard except for the text box. All of it on the program's first thread.

use std::sync::atomic::{AtomicBool, Ordering};

use objc2::{
    MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained, runtime::AnyObject,
};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSColor, NSEvent,
    NSEventMask, NSEventModifierFlags, NSEventType, NSPanel, NSPasteboard, NSPasteboardTypeString,
    NSRunningApplication, NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask, NSWorkspace,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGBitmapContextCreateImage, CGColorSpace, CGDisplayBounds, CGEvent,
    CGEventField, CGImageAlphaInfo, CGMainDisplayID,
};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSString};

use super::{screen::Screens, watch};
use crate::{
    screen::{Picture, Rect},
    system::{Piece, Stage, Typed},
};

/// Lowest first.
const PIECES: [Piece; 8] = [
    Piece::Drawing,
    Piece::Outline,
    Piece::Side,
    Piece::Bar,
    Piece::Character,
    Piece::Cursor,
    Piece::Pill,
    Piece::Mark,
];
/// The screen saver's level: above full-screen apps and the menu bar.
const LEVEL: isize = 1000;
const LONGEST_PASTE: usize = 8000;

const ENTER: u16 = 36;
const PAD_ENTER: u16 = 76;
const BACKSPACE: u16 = 51;
const ESC: u16 = 53;
const V: u16 = 9;

/// Whether the text box may take the keyboard now.
static KEYBOARD: AtomicBool = AtomicBool::new(false);
/// The user clicked Mikuda in the Dock (or opened the app again) since the
/// last pump.
static DOCK_CLICKED: AtomicBool = AtomicBool::new(false);

/// macOS's "open again" message, which comes only from the Dock or from
/// opening the app while it runs: never when Mikuda comes to the front by
/// itself, as when its text box takes the keyboard.
const CORE_EVENTS: u32 = u32::from_be_bytes(*b"aevt");
const REOPEN: u32 = u32::from_be_bytes(*b"rapp");

define_class!(
    #[unsafe(super(objc2_foundation::NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "MikudaDockClick"]
    struct DockClick;

    impl DockClick {
        #[unsafe(method(reopen:reply:))]
        fn reopen(&self, _event: *mut AnyObject, _reply: *mut AnyObject) {
            DOCK_CLICKED.store(true, Ordering::Relaxed);
        }
    }
);

impl DockClick {
    /// Listen for the Dock. Kept for as long as the windows are.
    fn listen(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: a plain object of our own, made the usual way.
        let this: Retained<Self> = unsafe { msg_send![super(this), init] };
        let manager = objc2_foundation::NSAppleEventManager::sharedAppleEventManager();
        // SAFETY: the method has the form macOS calls, and `this` lives as
        // long as the stage.
        // Sent by name, as the method needs a library Mikuda does not have.
        let handler: &AnyObject = &this;
        let _: () = unsafe {
            msg_send![
                &manager,
                setEventHandler: handler,
                andSelector: objc2::sel!(reopen:reply:),
                forEventClass: CORE_EVENTS,
                andEventID: REOPEN
            ]
        };
        this
    }
}

define_class!(
    #[unsafe(super(NSPanel, NSWindow, objc2_app_kit::NSResponder, objc2_foundation::NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "MikudaPanel"]
    struct Panel;

    impl Panel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            KEYBOARD.load(Ordering::Relaxed)
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main(&self) -> bool {
            false
        }
    }
);

impl Panel {
    fn make(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        let frame = CGRect {
            origin: CGPoint { x: 0.0, y: 0.0 },
            size: CGSize {
                width: 1.0,
                height: 1.0,
            },
        };
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        // SAFETY: the usual way to make a window, with plain values.
        unsafe {
            msg_send![super(this), initWithContentRect: frame, styleMask: style, backing: NSBackingStoreType::Buffered, defer: false]
        }
    }
}

struct Window {
    panel: Retained<Panel>,
    visible: bool,
    through: bool,
    /// In pixels.
    area: Rect,
}

pub struct Mac {
    mtm: MainThreadMarker,
    windows: Vec<Window>,
    /// The app in front before the text box.
    before: Option<Retained<NSRunningApplication>>,
    /// Whether the text box had the keyboard at the last pump.
    had_keyboard: bool,
    _dock: Retained<DockClick>,
}

/// Screen recorders see these windows. Mikuda's own pictures leave its
/// whole app out, so nothing needs painting over here.
pub fn make(_hidden: bool) -> Result<Box<dyn Stage>, String> {
    let mtm = MainThreadMarker::new().ok_or("My windows must be made on the first thread.")?;
    let app = NSApplication::sharedApplication(mtm);
    // An icon in the Dock: a click on it brings the window (see `pump`).
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    // Once, before any event is read.
    app.finishLaunching();
    // After finishLaunching, which sets its own.
    let dock = DockClick::listen(mtm);
    let windows = PIECES
        .iter()
        .enumerate()
        .map(|(i, piece)| {
            let panel = Panel::make(mtm);
            panel.setOpaque(false);
            panel.setBackgroundColor(Some(&NSColor::clearColor()));
            panel.setHasShadow(false);
            panel.setLevel(LEVEL + i as isize);
            panel.setHidesOnDeactivate(false);
            // SAFETY: a plain setting of our own window.
            unsafe { panel.setReleasedWhenClosed(false) };
            panel.setCollectionBehavior(
                NSWindowCollectionBehavior::CanJoinAllSpaces
                    | NSWindowCollectionBehavior::FullScreenAuxiliary
                    | NSWindowCollectionBehavior::Stationary
                    | NSWindowCollectionBehavior::IgnoresCycle,
            );
            let through = matches!(piece, Piece::Cursor | Piece::Outline | Piece::Drawing);
            panel.setIgnoresMouseEvents(through);
            if let Some(view) = panel.contentView() {
                view.setWantsLayer(true);
            }
            Window {
                panel,
                visible: false,
                through,
                area: Rect {
                    x: 0,
                    y: 0,
                    width: 0,
                    height: 0,
                },
            }
        })
        .collect();
    Ok(Box::new(Mac {
        mtm,
        windows,
        before: None,
        had_keyboard: false,
        _dock: dock,
    }))
}

/// The picture as an image the system can show. It is red, green, blue and
/// how solid, already multiplied.
fn image(
    picture: &Picture,
) -> Option<objc2_core_foundation::CFRetained<objc2_core_graphics::CGImage>> {
    let (w, h) = (picture.width as usize, picture.height as usize);
    if w == 0 || h == 0 || picture.pixels.len() < w * h * 4 {
        return None;
    }
    let mut pixels = picture.pixels.clone();
    let space = CGColorSpace::new_device_rgb()?;
    // SAFETY: the buffer is as large as the sizes given and lives until the
    // image, which copies it, is made.
    unsafe {
        let context = CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            w,
            h,
            8,
            w * 4,
            Some(&space),
            CGImageAlphaInfo::PremultipliedLast.0,
        )?;
        CGBitmapContextCreateImage(Some(&context))
    }
}

impl Mac {
    fn window(&mut self, piece: Piece) -> &mut Window {
        let at = PIECES.iter().position(|p| *p == piece).unwrap_or(0);
        &mut self.windows[at]
    }

    /// Tell the watcher where clicks land on Mikuda.
    fn tell_watcher(&self) {
        let places = self
            .windows
            .iter()
            .filter(|w| w.visible && !w.through)
            .map(|w| w.area)
            .collect();
        watch::set_ours(places);
    }

    fn text_box(&self) -> &Panel {
        // The character is always there; the bar may not be yet.
        &self.windows[PIECES
            .iter()
            .position(|p| *p == Piece::Character)
            .unwrap_or(0)]
        .panel
    }

    /// What a key on the text box means.
    fn typed(&self, event: &NSEvent) -> Option<Typed> {
        let code = event.keyCode();
        let real = event.CGEvent().is_some_and(|cg| {
            CGEvent::integer_value_field(Some(&cg), CGEventField::EventSourceUnixProcessID) == 0
        });
        let command = event
            .modifierFlags()
            .contains(NSEventModifierFlags::Command);
        Some(match code {
            ENTER | PAD_ENTER => Typed::Enter { real },
            ESC => Typed::Escape,
            BACKSPACE => Typed::Backspace,
            V if command => Typed::Text(paste()?),
            _ if command => return None,
            _ => {
                let text: String = event
                    .characters()?
                    .to_string()
                    .chars()
                    .filter(|c| !c.is_control() && !('\u{F700}'..='\u{F8FF}').contains(c))
                    .collect();
                if text.is_empty() {
                    return None;
                }
                Typed::Text(text)
            }
        })
    }
}

fn paste() -> Option<String> {
    let text = NSPasteboard::generalPasteboard()
        // SAFETY: a constant of the system.
        .stringForType(unsafe { NSPasteboardTypeString })?
        .to_string();
    Some(text.chars().take(LONGEST_PASTE).collect())
}

/// The picture on the clipboard as PNG: as it is, or made from the TIFF
/// macOS keeps for most copied pictures.
pub fn copied_picture() -> Option<Vec<u8>> {
    use objc2_app_kit::{
        NSBitmapImageFileType, NSBitmapImageRep, NSPasteboardTypePNG, NSPasteboardTypeTIFF,
    };
    /// Larger is not a picture to design with.
    const MOST: usize = 30 * 1024 * 1024;
    let board = NSPasteboard::generalPasteboard();
    // SAFETY: constants of the system.
    let (png, tiff) = unsafe { (NSPasteboardTypePNG, NSPasteboardTypeTIFF) };
    let bytes = match board.dataForType(png) {
        Some(data) => data.to_vec(),
        None => {
            let tiff = board.dataForType(tiff)?;
            let picture = NSBitmapImageRep::imageRepWithData(&tiff)?;
            // SAFETY: an empty dictionary of settings.
            let made = unsafe {
                picture.representationUsingType_properties(
                    NSBitmapImageFileType::PNG,
                    &objc2_foundation::NSDictionary::new(),
                )
            }?;
            made.to_vec()
        }
    };
    (bytes.len() <= MOST && bytes.starts_with(b"\x89PNG")).then_some(bytes)
}

/// Put text on the clipboard.
pub fn copy(text: &str) -> Result<(), String> {
    let board = NSPasteboard::generalPasteboard();
    board.clearContents();
    // SAFETY: a constant of the system.
    if board.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString }) {
        Ok(())
    } else {
        Err("macOS did not let me use the clipboard.".into())
    }
}

impl Stage for Mac {
    fn show(&mut self, piece: Piece, at: (i32, i32), picture: &Picture) -> bool {
        let Some(image) = image(picture) else {
            return false;
        };
        let screens = Screens::now();
        let top_left = screens.to_points(at.0, at.1);
        let scale = screens.scale_at(top_left);
        let size = CGSize {
            width: f64::from(picture.width) / scale,
            height: f64::from(picture.height) / scale,
        };
        // Window places count from the bottom left of the main screen here.
        let main_height = CGDisplayBounds(CGMainDisplayID()).size.height;
        let frame = CGRect {
            origin: CGPoint {
                x: top_left.x,
                y: main_height - top_left.y - size.height,
            },
            size,
        };
        let window = self.window(piece);
        window.panel.setFrame_display(frame, false);
        let Some(layer) = window.panel.contentView().and_then(|view| view.layer()) else {
            return false;
        };
        layer.setContentsScale(scale);
        // SAFETY: an image is a valid thing for a layer to show.
        unsafe {
            layer.setContents(Some(&*std::ptr::from_ref(&*image).cast::<AnyObject>()));
        }
        window.area = Rect {
            x: at.0,
            y: at.1,
            width: picture.width,
            height: picture.height,
        };
        if !window.visible {
            window.panel.orderFrontRegardless();
            window.visible = true;
            // Each one goes above the one before, by its level.
        }
        self.tell_watcher();
        true
    }

    fn hide(&mut self, piece: Piece) {
        let window = self.window(piece);
        if window.visible {
            window.panel.orderOut(None);
            window.visible = false;
            self.tell_watcher();
        }
    }

    fn pass_through(&mut self, piece: Piece, on: bool) {
        let window = self.window(piece);
        window.panel.setIgnoresMouseEvents(on);
        window.through = on;
        self.tell_watcher();
    }

    fn pump(&mut self) -> Vec<Typed> {
        let app = NSApplication::sharedApplication(self.mtm);
        let mut typed = Vec::new();
        let box_number = self.text_box().windowNumber();
        loop {
            // SAFETY: plain values; this is the first thread.
            let event = unsafe {
                app.nextEventMatchingMask_untilDate_inMode_dequeue(
                    NSEventMask::Any,
                    Some(&NSDate::distantPast()),
                    NSDefaultRunLoopMode,
                    true,
                )
            };
            let Some(event) = event else { break };
            let ours = event
                .window(self.mtm)
                .is_some_and(|window| window.windowNumber() == box_number);
            if event.r#type() == NSEventType::KeyDown && ours {
                // Read here, so the box never beeps at a key.
                typed.extend(self.typed(&event));
                continue;
            }
            app.sendEvent(&event);
        }
        // Only the window that runs is brought to the front. A new one is
        // never opened: its first address works once, and closing the window
        // closes Mikuda anyway.
        if DOCK_CLICKED.swap(false, Ordering::Relaxed) {
            super::app_window::show_running();
        }
        let has_keyboard = self.text_box().isKeyWindow();
        if self.had_keyboard && !has_keyboard {
            typed.push(Typed::Left);
        }
        self.had_keyboard = has_keyboard;
        typed
    }

    fn take_keyboard(&mut self) -> bool {
        let front = NSWorkspace::sharedWorkspace().frontmostApplication();
        if front
            .as_ref()
            .is_some_and(|app| app.processIdentifier() as u32 != std::process::id())
        {
            self.before = front;
        }
        KEYBOARD.store(true, Ordering::Relaxed);
        let panel = self.text_box();
        // A panel that does not activate takes the keys without taking the
        // app in front away.
        panel.makeKeyWindow();
        let ours = panel.isKeyWindow();
        if !ours {
            KEYBOARD.store(false, Ordering::Relaxed);
        }
        // Anything typed before now was not meant for the box.
        self.had_keyboard = ours;
        ours
    }

    fn give_keyboard_back(&mut self) {
        let had = self.text_box().isKeyWindow();
        KEYBOARD.store(false, Ordering::Relaxed);
        self.text_box().resignKeyWindow();
        self.had_keyboard = false;
        // Only if the user has not switched apps.
        if had && let Some(before) = self.before.take() {
            #[allow(deprecated)] // The newer way needs macOS 14.
            before.activateWithOptions(objc2_app_kit::NSApplicationActivationOptions::empty());
        }
    }
}

impl Drop for Mac {
    fn drop(&mut self) {
        for window in &self.windows {
            window.panel.orderOut(None);
        }
        watch::set_ours(Vec::new());
    }
}
