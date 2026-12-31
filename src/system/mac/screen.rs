//! Screens, pictures of them, the front window and the pointer.
//!
//! macOS counts in points; Mikuda in pixels. [`super::super::layout`] lays
//! the screens edge to edge in pixels, and every place is turned into points
//! only at the last moment.

use std::{
    ffi::{c_char, c_void},
    ptr::NonNull,
    sync::{Mutex, MutexGuard, OnceLock, mpsc},
    time::{Duration, Instant},
};

use block2::RcBlock;
use objc2::AnyThread;
use objc2::rc::{Retained, autoreleasepool};
use objc2_app_kit::NSWorkspace;
use objc2_core_foundation::{CFArray, CFNumber, CFRetained, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGDirectDisplayID, CGDisplayBounds,
    CGDisplayCopyDisplayMode, CGDisplayMirrorsDisplay, CGDisplayMode, CGEvent,
    CGGetActiveDisplayList, CGImage, CGImageAlphaInfo, CGImageByteOrderInfo,
    CGWindowListCopyWindowInfo, CGWindowListOption,
};
use objc2_foundation::{NSArray, NSDictionary, NSError, NSNumber, NSString};
use objc2_screen_capture_kit::{
    SCContentFilter, SCRunningApplication, SCScreenshotManager, SCShareableContent,
    SCStreamConfiguration, SCWindow,
};

use crate::{
    screen::{Monitor, Picture, Rect},
    sight::Layer,
    system::{
        Front,
        layout::{self, Points},
    },
};

/// How long the system may take to give a picture.
const WAIT: Duration = Duration::from_secs(3);

/// The screens in points, in a fixed order, with their places in pixels.
pub struct Screens {
    pub ids: Vec<CGDirectDisplayID>,
    pub points: Vec<Points>,
    pub pixels: Vec<Rect>,
}

impl Screens {
    pub fn now() -> Self {
        let mut ids = [0; 16];
        let mut count = 0;
        // SAFETY: the list is as long as the number passed with it.
        unsafe { CGGetActiveDisplayList(ids.len() as u32, ids.as_mut_ptr(), &mut count) };
        let mut ids: Vec<CGDirectDisplayID> = ids[..count as usize]
            .iter()
            .copied()
            // A mirror shows what another one shows.
            .filter(|id| CGDisplayMirrorsDisplay(*id) == 0)
            .collect();
        ids.sort_unstable();
        let points: Vec<Points> = ids
            .iter()
            .map(|id| {
                let bounds = CGDisplayBounds(*id);
                let mode = CGDisplayCopyDisplayMode(*id);
                let wide = CGDisplayMode::pixel_width(mode.as_deref()) as f64;
                let scale = if bounds.size.width > 0.0 && wide > 0.0 {
                    wide / bounds.size.width
                } else {
                    1.0
                };
                Points {
                    x: bounds.origin.x,
                    y: bounds.origin.y,
                    width: bounds.size.width,
                    height: bounds.size.height,
                    scale,
                }
            })
            .collect();
        let pixels = layout::lay_out(&points);
        Self {
            ids,
            points,
            pixels,
        }
    }

    pub fn to_points(&self, x: i32, y: i32) -> CGPoint {
        let (x, y) = layout::to_points(&self.points, &self.pixels, x, y);
        CGPoint { x, y }
    }

    pub fn to_pixels(&self, place: CGPoint) -> (i32, i32) {
        layout::to_pixels(&self.points, &self.pixels, place.x, place.y)
    }

    /// Pixels a point where a place in points is.
    pub fn scale_at(&self, place: CGPoint) -> f64 {
        let (x, y) = self.to_pixels(place);
        self.pixels
            .iter()
            .position(|rect| rect.contains(x, y))
            .map_or(1.0, |i| self.points[i].scale)
    }

    pub fn rect(&self, area: CGRect) -> Rect {
        let (x, y) = self.to_pixels(area.origin);
        let scale = self.scale_at(area.origin);
        Rect {
            x,
            y,
            width: (area.size.width * scale).round() as i32,
            height: (area.size.height * scale).round() as i32,
        }
    }
}

pub fn monitors() -> Result<Vec<Monitor>, String> {
    let screens = Screens::now();
    let found: Vec<Monitor> = screens
        .ids
        .iter()
        .zip(&screens.points)
        .zip(&screens.pixels)
        .map(|((id, points), area)| Monitor {
            id: id.to_string(),
            area: *area,
            dpi: (96.0 * points.scale).round() as u32,
        })
        .collect();
    if found.is_empty() {
        return Err("macOS shows no screen.".into());
    }
    Ok(found)
}

/// Waits for an answer that comes on another thread.
fn wait<T>(ask: impl FnOnce(mpsc::Sender<T>)) -> Option<T> {
    let (tx, rx) = mpsc::channel();
    ask(tx);
    rx.recv_timeout(WAIT).ok()
}

/// What can be captured, and Mikuda itself among it.
fn content() -> Result<Retained<SCShareableContent>, String> {
    let found = wait(|tx| {
        let block = RcBlock::new(move |content: *mut SCShareableContent, _: *mut NSError| {
            // SAFETY: the system passes a valid object or none.
            let content = unsafe { Retained::retain(content) };
            let _ = tx.send(content);
        });
        // SAFETY: the block lives as long as the system needs it.
        unsafe { SCShareableContent::getShareableContentWithCompletionHandler(&block) };
    });
    found.flatten().ok_or_else(|| {
        "I may not see the screen. Allow Mikuda in System Settings, Privacy & Security, \
         Screen Recording."
            .to_string()
    })
}

/// What a picture of one monitor holds. Asking macOS for it takes longer than
/// the picture itself, so it is kept for a moment.
struct Ready {
    monitor: Monitor,
    filter: Retained<SCContentFilter>,
    at: Instant,
}

// SAFETY: the filter is never changed after it was made.
unsafe impl Send for Ready {}

static READY: Mutex<Vec<Ready>> = Mutex::new(Vec::new());
const KEPT: Duration = Duration::from_secs(10);

fn ready() -> MutexGuard<'static, Vec<Ready>> {
    READY.lock().unwrap_or_else(|e| e.into_inner())
}

/// Ask macOS now, beside, what a picture of each monitor holds, so the next
/// capture skips it. One at a time.
pub fn get_ready() {
    static GOING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering;
    if GOING.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        autoreleasepool(|_| {
            if let Ok(all) = content() {
                *CONTENT.lock().unwrap_or_else(|e| e.into_inner()) = Some(Content {
                    all,
                    at: Instant::now(),
                });
            }
        });
        if let Ok(monitors) = monitors() {
            for monitor in monitors {
                // A fresh one, so it lasts the whole time it is kept.
                ready().retain(|kept| kept.monitor != monitor);
                let _ = autoreleasepool(|_| filter(&monitor).map(|_| ()));
            }
        }
        GOING.store(false, Ordering::SeqCst);
    });
}

/// The monitor without Mikuda's own windows, and whether it was kept.
pub fn filter(monitor: &Monitor) -> Result<(Retained<SCContentFilter>, bool), String> {
    {
        let mut ready = ready();
        ready.retain(|kept| kept.at.elapsed() < KEPT);
        if let Some(kept) = ready.iter().find(|kept| kept.monitor == *monitor) {
            return Ok((kept.filter.clone(), true));
        }
    }
    let content = content()?;
    // SAFETY: plain questions to objects the system gave.
    let display = unsafe { content.displays() }
        .to_vec()
        .into_iter()
        .find(|display| unsafe { display.displayID() }.to_string() == monitor.id)
        .ok_or("That screen is gone.")?;
    let ours: Vec<Retained<SCRunningApplication>> = unsafe { content.applications() }
        .to_vec()
        .into_iter()
        .filter(|app| unsafe { app.processID() } as u32 == std::process::id())
        .collect();
    // SAFETY: a new object from objects the system gave.
    let filter = unsafe {
        SCContentFilter::initWithDisplay_excludingApplications_exceptingWindows(
            SCContentFilter::alloc(),
            &display,
            // Mikuda's own windows stay out of the picture.
            &NSArray::from_retained_slice(&ours),
            &NSArray::<SCWindow>::new(),
        )
    };
    // Without Mikuda in it, one of its windows could show up later.
    if !ours.is_empty() {
        ready().push(Ready {
            monitor: monitor.clone(),
            filter: filter.clone(),
            at: Instant::now(),
        });
    }
    Ok((filter, false))
}

pub fn capture(monitor: &Monitor) -> Result<Picture, String> {
    capture_as(monitor, (monitor.area.width, monitor.area.height))
}

/// macOS makes it small itself, before it gives it away.
pub fn capture_small(monitor: &Monitor, longest: u32) -> Result<Picture, String> {
    let side = |side: i32| side.max(1) as usize;
    let (width, height) = crate::jpeg::smaller(
        side(monitor.area.width),
        side(monitor.area.height),
        longest as usize,
    );
    capture_as(monitor, (width as i32, height as i32))
}

fn capture_as(monitor: &Monitor, size: (i32, i32)) -> Result<Picture, String> {
    autoreleasepool(|_| {
        let (filter_now, kept) = filter(monitor)?;
        match picture(size, &filter_now) {
            Err(_) if kept => {
                ready().clear();
                picture(size, &filter(monitor)?.0)
            }
            done => done,
        }
    })
}

/// What macOS last said can be captured. Asking takes longer than a picture.
struct Content {
    all: Retained<SCShareableContent>,
    at: Instant,
}

// SAFETY: it is never changed after macOS gave it.
unsafe impl Send for Content {}

static CONTENT: Mutex<Option<Content>> = Mutex::new(None);

/// A picture with only these windows in it. macOS leaves out all others.
pub fn capture_only(monitor: &Monitor, windows: &[String]) -> Result<Picture, String> {
    autoreleasepool(|_| {
        let mut kept = CONTENT.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(content) = kept.as_ref().filter(|kept| kept.at.elapsed() < KEPT)
            && let Some(filter) = only(&content.all, monitor, windows)
            && let Ok(picture) = picture((monitor.area.width, monitor.area.height), &filter)
        {
            return Ok(picture);
        }
        let all = content()?;
        let filter = only(&all, monitor, windows);
        *kept = Some(Content {
            all,
            at: Instant::now(),
        });
        drop(kept);
        let filter = filter.ok_or("The window went away. Look again.")?;
        picture((monitor.area.width, monitor.area.height), &filter)
    })
}

/// `None` if the screen or one of the windows is not known yet.
fn only(
    content: &SCShareableContent,
    monitor: &Monitor,
    windows: &[String],
) -> Option<Retained<SCContentFilter>> {
    // SAFETY: plain questions to objects the system gave.
    let display = unsafe { content.displays() }
        .to_vec()
        .into_iter()
        .find(|display| unsafe { display.displayID() }.to_string() == monitor.id)?;
    let all = unsafe { content.windows() }.to_vec();
    let wanted: Vec<Retained<SCWindow>> = windows
        .iter()
        .map(|id| {
            all.iter()
                .find(|window| unsafe { window.windowID() }.to_string() == *id)
                .cloned()
        })
        .collect::<Option<_>>()?;
    // SAFETY: a new object from objects the system gave.
    Some(unsafe {
        SCContentFilter::initWithDisplay_includingWindows(
            SCContentFilter::alloc(),
            &display,
            &NSArray::from_retained_slice(&wanted),
        )
    })
}

fn picture((width, height): (i32, i32), filter: &SCContentFilter) -> Result<Picture, String> {
    // SAFETY: a new object, set up before it is used.
    let config = unsafe {
        let config = SCStreamConfiguration::new();
        config.setWidth(width as usize);
        config.setHeight(height as usize);
        config.setShowsCursor(false);
        config
    };
    let pixels = wait(|tx| {
        let block = RcBlock::new(move |image: *mut CGImage, _: *mut NSError| {
            let _ = tx.send(NonNull::new(image).and_then(|image| {
                // SAFETY: the image is valid while this block runs.
                read(unsafe { image.as_ref() }, width, height)
            }));
        });
        // SAFETY: the block lives as long as the system needs it.
        unsafe {
            SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
                filter,
                &config,
                Some(&block),
            );
        }
    });
    let pixels = pixels.flatten().ok_or(
        "The screen could not be captured. Allow Mikuda in System Settings, Privacy & \
         Security, Screen Recording.",
    )?;
    let picture = Picture {
        width,
        height,
        pixels,
        covered: Vec::new(),
    };
    if picture.is_black() {
        return Err("The screen came out black. It may be protected or locked.".into());
    }
    Ok(picture)
}

/// The image drawn into blue, green, red and one more, row by row, as on
/// Windows.
fn read(image: &CGImage, width: i32, height: i32) -> Option<Vec<u8>> {
    let (w, h) = (width as usize, height as usize);
    let mut pixels = vec![0_u8; w * h * 4];
    let space = CGColorSpace::new_device_rgb()?;
    let info = CGImageByteOrderInfo::Order32Little.0 | CGImageAlphaInfo::NoneSkipFirst.0;
    // SAFETY: the buffer is as large as the sizes given, and outlives the
    // context, which is dropped here.
    unsafe {
        let context = CGBitmapContextCreate(
            pixels.as_mut_ptr().cast(),
            w,
            h,
            8,
            w * 4,
            Some(&space),
            info,
        )?;
        let all = CGRect {
            origin: CGPoint { x: 0.0, y: 0.0 },
            size: CGSize {
                width: width as f64,
                height: height as f64,
            },
        };
        CGContext::draw_image(Some(&context), all, Some(image));
    }
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel[3] = 255;
    }
    Some(pixels)
}

fn number(entry: &NSDictionary<NSString, objc2::runtime::AnyObject>, key: &str) -> Option<f64> {
    let value = entry.objectForKey(&NSString::from_str(key))?;
    let value = value.downcast::<NSNumber>().ok()?;
    Some(value.doubleValue())
}

fn text(entry: &NSDictionary<NSString, objc2::runtime::AnyObject>, key: &str) -> Option<String> {
    let value = entry.objectForKey(&NSString::from_str(key))?;
    Some(value.downcast::<NSString>().ok()?.to_string())
}

/// One window on screen, as the window list gives it.
pub struct Listed {
    pub number: u32,
    pub pid: i32,
    pub app: String,
    pub title: String,
    /// In points.
    pub area: CGRect,
}

/// The normal windows on screen, front first. Titles need Screen Recording.
/// The bars of a full-screen window are not windows of their own.
pub fn listed() -> Vec<Listed> {
    autoreleasepool(|_| {
        let all = list();
        let bars = bars(&Screens::now().points, &shapes(&all));
        all.into_iter()
            .zip(bars)
            .filter_map(|(window, bar)| bar.is_none().then_some(window))
            .collect()
    })
}

fn shapes(all: &[Listed]) -> Vec<(i32, CGRect)> {
    all.iter().map(|one| (one.pid, one.area)).collect()
}

/// In full screen macOS cuts some windows, such as Chrome's, into the page and
/// the bars above it, each a window in its list. For every bar: which window
/// it belongs to.
///
/// Only when the pieces are as wide as the screen, begin at its very top,
/// where no usual window can be, and end at its bottom.
fn bars(screens: &[Points], all: &[(i32, CGRect)]) -> Vec<Option<usize>> {
    const OFF: f64 = 2.0;
    let mut found = vec![None; all.len()];
    for screen in screens {
        let bottom = |area: &CGRect| area.origin.y + area.size.height;
        let wide = |area: &CGRect| {
            (area.origin.x - screen.x).abs() <= OFF
                && (area.size.width - screen.width).abs() <= OFF
                && area.origin.y >= screen.y - OFF
        };
        for (main, (pid, page)) in all.iter().enumerate() {
            let is_page = wide(page)
                && page.origin.y > screen.y + OFF
                && page.size.height >= screen.height / 2.0
                && (bottom(page) - screen.y - screen.height).abs() <= OFF;
            if !is_page {
                continue;
            }
            let above: Vec<usize> = (0..all.len())
                .filter(|&i| {
                    let (owner, area) = &all[i];
                    owner == pid
                        && wide(area)
                        && area.size.height <= screen.height / 3.0
                        && area.origin.y < page.origin.y - OFF
                })
                .collect();
            // Together they must fill everything above the page.
            let mut filled = screen.y;
            while let Some(more) = above
                .iter()
                .map(|&i| &all[i].1)
                .filter(|area| area.origin.y <= filled + OFF)
                .map(bottom)
                .find(|end| *end > filled + OFF)
            {
                filled = more;
            }
            if filled >= page.origin.y - OFF {
                for i in above {
                    found[i] = Some(main);
                }
            }
        }
    }
    found
}

/// A smaller window on another screen is a tooltip or a part of another one.
const WINDOW_FROM: f64 = 200.0;

/// The windows on the Mac's other screens: full-screen apps and other
/// desktops. macOS lists hidden and closed windows with them, so each is
/// asked where it is. None if macOS does not tell.
pub fn elsewhere() -> Vec<Listed> {
    autoreleasepool(|_| {
        let all = list_with(CGWindowListOption::OptionAll);
        all.into_iter()
            .filter(|window| {
                window.area.size.width >= WINDOW_FROM
                    && window.area.size.height >= WINDOW_FROM
                    && !window.title.is_empty()
            })
            .filter(|window| only_elsewhere(window.number))
            .collect()
    })
}

type Connection = unsafe extern "C" fn() -> i32;
type SpacesOf = unsafe extern "C" fn(i32, i32, *const c_void) -> *mut CFArray;

unsafe extern "C" {
    fn dlopen(path: *const c_char, how: i32) -> *mut c_void;
    fn dlsym(library: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// macOS has no public way to ask which screen a window is on. This one is
/// looked up while running: if a later macOS drops it, the other screens are
/// just not listed.
fn space_calls() -> Option<(Connection, SpacesOf)> {
    static CALLS: OnceLock<Option<(Connection, SpacesOf)>> = OnceLock::new();
    *CALLS.get_or_init(|| {
        const NOW: i32 = 2;
        // SAFETY: fixed names; the types are those these functions have had
        // since macOS 10.7, and a missing one gives null.
        unsafe {
            let library = dlopen(
                c"/System/Library/PrivateFrameworks/SkyLight.framework/SkyLight".as_ptr(),
                NOW,
            );
            if library.is_null() {
                return None;
            }
            let connection = dlsym(library, c"CGSMainConnectionID".as_ptr());
            let spaces = dlsym(library, c"CGSCopySpacesForWindows".as_ptr());
            if connection.is_null() || spaces.is_null() {
                return None;
            }
            Some((
                std::mem::transmute::<*mut c_void, Connection>(connection),
                std::mem::transmute::<*mut c_void, SpacesOf>(spaces),
            ))
        }
    })
}

/// Whether this window is on another screen and not on one that shows now.
fn only_elsewhere(number: u32) -> bool {
    const SHOWN: i32 = 5;
    const OTHERS: i32 = 6;
    let Some((connection, spaces)) = space_calls() else {
        return false;
    };
    let window = CFArray::from_retained_objects(&[CFNumber::new_i64(i64::from(number))]);
    let count = |which| {
        // SAFETY: the array lives through the call; the answer is ours.
        let found = unsafe { spaces(connection(), which, std::ptr::from_ref(&*window).cast()) };
        NonNull::new(found).map_or(0, |found| unsafe { CFRetained::from_raw(found) }.count())
    };
    count(OTHERS) > 0 && count(SHOWN) == 0
}

fn list() -> Vec<Listed> {
    let screens = Screens::now();
    list_with(CGWindowListOption::OptionOnScreenOnly)
        .into_iter()
        .filter(|window| on_a_screen(&screens, window.area))
        .collect()
}

/// A full-screen app keeps its toolbar just outside the screen, in front of
/// its real window.
fn on_a_screen(screens: &Screens, area: CGRect) -> bool {
    screens.points.iter().any(|screen| {
        area.origin.x < screen.x + screen.width
            && screen.x < area.origin.x + area.size.width
            && area.origin.y < screen.y + screen.height
            && screen.y < area.origin.y + area.size.height
    })
}

/// So see-through that nobody sees it.
const UNSEEN: f64 = 0.05;

/// All that shows, front to back, without Mikuda's own. macOS keeps some
/// empty sheets over the whole screen for the Dock and the like: they are
/// left out, as a picture never holds them (see `capture_only`).
pub fn layers() -> Option<Vec<Layer>> {
    autoreleasepool(|_| {
        let options =
            CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
        let screens = Screens::now();
        let largest = screens
            .points
            .iter()
            .map(|screen| screen.width * screen.height)
            .fold(0.0, f64::max);
        let mut found = Vec::new();
        let mut places = Vec::new();
        for entry in entries(options)? {
            let level = number(&entry, "kCGWindowLayer").unwrap_or(0.0);
            let seen = number(&entry, "kCGWindowAlpha").unwrap_or(1.0);
            let Some(window) = listed_from(&entry) else {
                continue;
            };
            let size = window.area.size.width * window.area.size.height;
            let sheet = level != 0.0 && size > largest / 2.0;
            if window.pid as u32 == std::process::id()
                || seen < UNSEEN
                || level < 0.0
                || sheet
                || !on_a_screen(&screens, window.area)
            {
                continue;
            }
            // A menu can never be taken for a window or its bar.
            places.push((if level == 0.0 { window.pid } else { -1 }, window.area));
            found.push(Layer {
                id: window.number.to_string(),
                program: window.pid as u32,
                app: window.app,
                title: window.title,
                area: screens.rect(window.area),
                part: level != 0.0,
                owner: None,
            });
        }
        // The bars of a full-screen window belong to it.
        for (i, page) in bars(&screens.points, &places).into_iter().enumerate() {
            if let Some(page) = page {
                found[i].part = true;
                found[i].owner = Some(found[page].id.clone());
            }
        }
        Some(found)
    })
}

type Entry = Retained<NSDictionary<NSString, objc2::runtime::AnyObject>>;

fn entries(options: CGWindowListOption) -> Option<Vec<Entry>> {
    let list = CGWindowListCopyWindowInfo(options, 0)?;
    // SAFETY: a CFArray of CFDictionary is the same object as an NSArray of
    // NSDictionary.
    let list: &NSArray<NSDictionary<NSString, objc2::runtime::AnyObject>> =
        unsafe { &*(std::ptr::from_ref::<CFArray>(&list).cast()) };
    Some(list.to_vec())
}

fn list_with(which: CGWindowListOption) -> Vec<Listed> {
    entries(which | CGWindowListOption::ExcludeDesktopElements)
        .unwrap_or_default()
        .iter()
        .filter(|entry| number(entry, "kCGWindowLayer") == Some(0.0))
        .filter(|entry| number(entry, "kCGWindowAlpha").is_none_or(|seen| seen >= UNSEEN))
        .filter_map(|entry| listed_from(entry))
        .collect()
}

fn listed_from(entry: &NSDictionary<NSString, objc2::runtime::AnyObject>) -> Option<Listed> {
    let bounds = entry.objectForKey(&NSString::from_str("kCGWindowBounds"))?;
    let bounds = bounds.downcast::<NSDictionary>().ok()?;
    // SAFETY: the bounds hold numbers under these names.
    let bounds: &NSDictionary<NSString, objc2::runtime::AnyObject> =
        unsafe { &*(std::ptr::from_ref(&*bounds).cast()) };
    Some(Listed {
        number: number(entry, "kCGWindowNumber")? as u32,
        pid: number(entry, "kCGWindowOwnerPID")? as i32,
        app: text(entry, "kCGWindowOwnerName").unwrap_or_default(),
        title: text(entry, "kCGWindowName").unwrap_or_default(),
        area: CGRect {
            origin: CGPoint {
                x: number(bounds, "X")?,
                y: number(bounds, "Y")?,
            },
            size: CGSize {
                width: number(bounds, "Width")?,
                height: number(bounds, "Height")?,
            },
        },
    })
}

fn both(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect {
        x,
        y,
        width: (a.x + a.width).max(b.x + b.width) - x,
        height: (a.y + a.height).max(b.y + b.height) - y,
    }
}

pub fn front() -> Option<Front> {
    let (pid, name) = autoreleasepool(|_| {
        let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        let name = app.localizedName().map(|name| name.to_string());
        Some((app.processIdentifier(), name.unwrap_or_default()))
    })?;
    let screens = Screens::now();
    let all = autoreleasepool(|_| list());
    let bars = bars(&screens.points, &shapes(&all));
    let at = (0..all.len()).find(|&i| all[i].pid == pid && bars[i].is_none())?;
    // With its bars, when it is in full screen.
    let mut area = screens.rect(all[at].area);
    for (i, _) in bars.iter().enumerate().filter(|(_, of)| **of == Some(at)) {
        area = both(area, screens.rect(all[i].area));
    }
    let window = all.into_iter().nth(at)?;
    Some(Front {
        id: window.number.to_string(),
        app: name,
        title: window.title,
        area,
        // A Mac app that runs as another user still takes our input.
        elevated: false,
    })
}

pub fn pointer() -> (i32, i32) {
    let place = CGEvent::new(None).map_or(CGPoint { x: 0.0, y: 0.0 }, |event| {
        CGEvent::location(Some(&event))
    });
    Screens::now().to_pixels(place)
}

/// What the menu bar and Dock cover on each screen, in points: left, top,
/// right, bottom. Only the first thread may ask AppKit, so it is kept here
/// for the others.
static GAPS: Mutex<Vec<Edges>> = Mutex::new(Vec::new());

struct Edges {
    id: CGDirectDisplayID,
    gaps: [f64; 4],
    /// The real notch: how far from the left, how wide and how high.
    notch: Option<[f64; 3]>,
}

fn gaps() -> MutexGuard<'static, Vec<Edges>> {
    GAPS.lock().unwrap_or_else(|e| e.into_inner())
}

fn ask_gaps(mtm: objc2::MainThreadMarker) -> Vec<Edges> {
    let key = NSString::from_str("NSScreenNumber");
    objc2_app_kit::NSScreen::screens(mtm)
        .iter()
        .filter_map(|screen| {
            let id = screen
                .deviceDescription()
                .objectForKey(&key)?
                .downcast::<NSNumber>()
                .ok()?
                .unsignedIntValue();
            // Counted from the bottom left here.
            let (all, free) = (screen.frame(), screen.visibleFrame());
            let gaps = [
                free.origin.x - all.origin.x,
                (all.origin.y + all.size.height) - (free.origin.y + free.size.height),
                (all.origin.x + all.size.width) - (free.origin.x + free.size.width),
                free.origin.y - all.origin.y,
            ];
            // The free places beside the notch are empty on a screen without one.
            let (left, right) = (
                screen.auxiliaryTopLeftArea(),
                screen.auxiliaryTopRightArea(),
            );
            let from = left.origin.x + left.size.width;
            let notch = [
                from - all.origin.x,
                right.origin.x - from,
                screen.safeAreaInsets().top,
            ];
            let real = left.size.width > 0.0 && right.size.width > 0.0;
            Some(Edges {
                id,
                gaps,
                notch: (real && notch.iter().all(|n| *n > 0.0)).then_some(notch),
            })
        })
        .collect()
}

/// The part of a monitor that the menu bar and the Dock do not cover.
pub fn free_area(monitor: &Monitor) -> Rect {
    if let Some(mtm) = objc2::MainThreadMarker::new() {
        *gaps() = ask_gaps(mtm);
    }
    let scale = f64::from(monitor.dpi) / 96.0;
    let found = monitor.id.parse::<CGDirectDisplayID>().ok().and_then(|id| {
        gaps()
            .iter()
            .find(|edges| edges.id == id)
            .map(|edges| edges.gaps)
    });
    match found {
        Some(gaps) => layout::inset(monitor.area, gaps, scale),
        None => monitor.area,
    }
}

/// Where the screen's real notch is. `free_area` asked macOS for it.
pub fn notch(monitor: &Monitor) -> Option<Rect> {
    let id: CGDirectDisplayID = monitor.id.parse().ok()?;
    let [x, width, height] = gaps().iter().find(|edges| edges.id == id)?.notch?;
    let real = |points: f64| (points * f64::from(monitor.dpi) / 96.0).round() as i32;
    Some(Rect {
        x: monitor.area.x + real(x),
        y: monitor.area.y,
        width: real(width),
        height: real(height),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Points = Points {
        x: 0.0,
        y: 0.0,
        width: 1440.0,
        height: 900.0,
        scale: 1.0,
    };

    fn at(pid: i32, x: f64, y: f64, width: f64, height: f64) -> (i32, CGRect) {
        let origin = CGPoint { x, y };
        (
            pid,
            CGRect {
                origin,
                size: CGSize { width, height },
            },
        )
    }

    #[test]
    fn the_bars_of_a_full_screen_window_belong_to_it() {
        // As Chrome was on a real Mac.
        let chrome = [
            at(7, 0.0, 0.0, 1440.0, 158.0),
            at(7, 0.0, 0.0, 1440.0, 41.0),
            at(7, 0.0, 41.0, 1440.0, 81.0),
            at(7, 0.0, 122.0, 1440.0, 778.0),
        ];
        assert_eq!(bars(&[SCREEN], &chrome), [Some(3), Some(3), Some(3), None]);
        assert_eq!(bars(&[SCREEN], &chrome[1..]), [Some(2), Some(2), None]);
    }

    #[test]
    fn other_windows_are_never_taken_for_a_bar() {
        let none = |all: &[(i32, CGRect)]| {
            assert!(bars(&[SCREEN], all).iter().all(Option::is_none), "{all:?}");
        };
        let page = at(7, 0.0, 122.0, 1440.0, 778.0);
        // Another app's.
        none(&[at(8, 0.0, 0.0, 1440.0, 122.0), page]);
        // Under the menu bar: two usual windows, one above the other.
        none(&[at(7, 0.0, 30.0, 1440.0, 92.0), page]);
        // Not as wide, or a hole between them.
        none(&[at(7, 0.0, 0.0, 700.0, 122.0), page]);
        none(&[at(7, 0.0, 0.0, 1440.0, 60.0), page]);
        // Too high for a bar.
        none(&[
            at(7, 0.0, 0.0, 1440.0, 400.0),
            at(7, 0.0, 400.0, 1440.0, 500.0),
        ]);
        // One whole window, and nothing at all.
        none(&[at(7, 0.0, 0.0, 1440.0, 900.0)]);
        none(&[]);
    }
}

#[cfg(test)]
mod speed {
    use super::*;

    /// Only reads. Run by hand on a Mac with a full-screen app:
    /// `cargo test real_other_screens -- --ignored --nocapture`
    #[test]
    #[ignore = "reads the real window list"]
    fn real_other_screens_are_listed() {
        assert!(space_calls().is_some());
        let here: Vec<u32> = listed().iter().map(|window| window.number).collect();
        // Titles are empty if the terminal has no Screen Recording permission.
        for window in list_with(CGWindowListOption::OptionAll) {
            let size = window.area.size;
            let there = only_elsewhere(window.number);
            if there && size.width >= WINDOW_FROM && size.height >= WINDOW_FROM {
                let titled = !window.title.is_empty();
                println!(
                    "{} {}x{}, title: {titled}",
                    window.app, size.width, size.height
                );
            }
            assert!(!(there && here.contains(&window.number)));
        }
    }

    /// Only reads sizes, no titles: `cargo test real_bars -- --ignored --nocapture`
    #[test]
    #[ignore = "reads the real window list"]
    fn real_bars_are_found() {
        let all = list_with(CGWindowListOption::OptionAll);
        for (i, of) in bars(&Screens::now().points, &shapes(&all))
            .into_iter()
            .enumerate()
        {
            if let Some(of) = of {
                let (bar, page) = (&all[i], &all[of]);
                println!(
                    "{}: bar at {}, {} high, of the page at {}, {} high",
                    bar.app,
                    bar.area.origin.y,
                    bar.area.size.height,
                    page.area.origin.y,
                    page.area.size.height
                );
            }
        }
    }

    /// `cargo test first_look_speed -- --ignored --nocapture`, by hand: how
    /// long a first look takes cold, and after `get_ready`. Reads the screen
    /// only, and keeps no picture.
    #[test]
    #[ignore = "reads the real screen"]
    fn first_look_speed() {
        let monitor = monitors().unwrap().remove(0);
        let time = |ready: bool| {
            ready_now().clear();
            if ready {
                get_ready();
                std::thread::sleep(Duration::from_millis(1500));
            }
            let start = Instant::now();
            let _ = capture(&monitor);
            start.elapsed().as_millis()
        };
        for _ in 0..3 {
            println!("cold {} ms, ready {} ms", time(false), time(true));
        }
    }

    fn ready_now() -> MutexGuard<'static, Vec<Ready>> {
        ready()
    }
}
