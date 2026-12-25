//! Names and places of buttons, links and fields, and what can be done with a
//! window, asked through macOS's Accessibility. Questions about names run on
//! their own threads, so a slow app cannot hold up a stop.

use std::{
    collections::BTreeSet,
    ffi::c_void,
    path::PathBuf,
    ptr::NonNull,
    sync::{Mutex, Once, OnceLock, mpsc},
    thread,
    time::{Duration, Instant},
};

use objc2::rc::autoreleasepool;
use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication};
use objc2_core_foundation::{
    CFArray, CFBoolean, CFNumber, CFRetained, CFString, CFType, CFURL, CGPoint, CGRect, CGSize,
};

use super::screen::{self, Listed, Screens};
use crate::{
    risk,
    screen::Rect,
    system::{AskBox, Command, Front, TextBox, Thing, WindowAction, mac_keys, saw},
};

/// For one name.
const NAME_WAIT: Duration = Duration::from_millis(100);
const BOX_WAIT: Duration = Duration::from_millis(400);
/// For a whole window. What was found by `READING` is given.
const LIST_WAIT: Duration = Duration::from_millis(700);
const READING: Duration = Duration::from_millis(550);
/// More than this is noise for a model, and slow to send.
const AT_MOST: usize = 400;
const DEEPEST: usize = 60;
/// How long one app may take for one question, in seconds.
const ONE_ANSWER: f32 = 0.5;

const POINT: u32 = 1;
const SIZE: u32 = 2;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXUIElementCreateSystemWide() -> *mut CFType;
    fn AXUIElementCreateApplication(pid: i32) -> *mut CFType;
    fn AXUIElementGetPid(element: &CFType, pid: *mut i32) -> i32;
    fn AXUIElementCopyElementAtPosition(
        element: &CFType,
        x: f32,
        y: f32,
        found: *mut *mut CFType,
    ) -> i32;
    fn AXUIElementCopyAttributeValue(
        element: &CFType,
        name: &CFString,
        value: *mut *mut CFType,
    ) -> i32;
    fn AXUIElementCopyMultipleAttributeValues(
        element: &CFType,
        names: *const c_void,
        options: u32,
        values: *mut *mut CFType,
    ) -> i32;
    fn AXUIElementSetAttributeValue(element: &CFType, name: &CFString, value: &CFType) -> i32;
    fn AXUIElementPerformAction(element: &CFType, name: &CFString) -> i32;
    fn AXUIElementSetMessagingTimeout(element: &CFType, seconds: f32) -> i32;
    fn AXValueCreate(kind: u32, value: *const c_void) -> *mut CFType;
    fn AXValueGetType(value: &CFType) -> u32;
    fn AXValueGetTypeID() -> usize;
    fn AXValueGetValue(value: &CFType, kind: u32, out: *mut c_void) -> u8;
    fn CFGetTypeID(value: &CFType) -> usize;
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn IsSecureEventInputEnabled() -> u8;
}

type Element = CFRetained<CFType>;

/// Takes over an object that was made or copied for us.
fn own(object: *mut CFType) -> Option<Element> {
    // SAFETY: every caller passes the result of a Create or Copy function.
    NonNull::new(object).map(|object| unsafe { CFRetained::from_raw(object) })
}

fn everything() -> Option<Element> {
    static PATIENCE: Once = Once::new();
    // SAFETY: plain calls; the limit set here holds for all our questions.
    let all = own(unsafe { AXUIElementCreateSystemWide() })?;
    PATIENCE.call_once(|| {
        unsafe { AXUIElementSetMessagingTimeout(&all, ONE_ANSWER) };
    });
    Some(all)
}

fn app(pid: i32) -> Option<Element> {
    everything()?;
    // SAFETY: a plain call; an unknown number only gives errors later.
    own(unsafe { AXUIElementCreateApplication(pid) })
}

fn get(element: &CFType, name: &str) -> Option<Element> {
    let mut value = std::ptr::null_mut();
    // SAFETY: the place for the answer lives through the call.
    let error =
        unsafe { AXUIElementCopyAttributeValue(element, &CFString::from_str(name), &mut value) };
    own(value).filter(|_| error == 0)
}

fn set(element: &CFType, name: &str, value: &CFType) -> bool {
    // SAFETY: a plain call on live objects.
    unsafe { AXUIElementSetAttributeValue(element, &CFString::from_str(name), value) == 0 }
}

fn press(element: &CFType, action: &str) -> bool {
    // SAFETY: a plain call on live objects.
    unsafe { AXUIElementPerformAction(element, &CFString::from_str(action)) == 0 }
}

fn text(value: &CFType) -> Option<String> {
    let text = value.downcast_ref::<CFString>()?.to_string();
    let text = text.trim();
    (!text.is_empty()).then(|| text.to_string())
}

fn list(value: &CFType) -> Vec<Element> {
    let Some(array) = value.downcast_ref::<CFArray>() else {
        return Vec::new();
    };
    // SAFETY: every array Accessibility gives holds CoreFoundation objects.
    let array: &CFArray<CFType> = unsafe { &*std::ptr::from_ref(array).cast() };
    (0..array.len()).filter_map(|at| array.get(at)).collect()
}

/// A place or size out of its wrapping.
fn pair(value: &CFType, kind: u32) -> Option<(f64, f64)> {
    let mut out = [0.0_f64; 2];
    // SAFETY: the kind is checked first; both kinds are two 64-bit numbers.
    unsafe {
        (CFGetTypeID(value) == AXValueGetTypeID()
            && AXValueGetType(value) == kind
            && AXValueGetValue(value, kind, out.as_mut_ptr().cast()) != 0)
            .then_some((out[0], out[1]))
    }
}

fn area(place: &CFType, size: &CFType) -> Option<CGRect> {
    let ((x, y), (width, height)) = (pair(place, POINT)?, pair(size, SIZE)?);
    Some(CGRect {
        origin: CGPoint { x, y },
        size: CGSize { width, height },
    })
}

fn area_of(element: &CFType) -> Option<CGRect> {
    area(&*get(element, "AXPosition")?, &*get(element, "AXSize")?)
}

/// The kinds worth naming to a model, in its words.
fn kind(role: &str, subrole: &str) -> Option<&'static str> {
    Some(match (role, subrole) {
        (_, "AXTabButton") => "tab",
        ("AXButton" | "AXMenuButton" | "AXDisclosureTriangle", _) => "button",
        ("AXLink", _) => "link",
        ("AXTextField" | "AXTextArea", _) => "field",
        ("AXPopUpButton" | "AXComboBox", _) => "choice",
        ("AXCheckBox", _) => "check box",
        ("AXRadioButton", _) => "option",
        ("AXMenuItem" | "AXMenuBarItem", _) => "menu item",
        ("AXRow", "AXOutlineRow") => "tree item",
        ("AXRow", _) => "list item",
        ("AXCell", _) => "cell",
        ("AXSlider", _) => "slider",
        ("AXStaticText", _) => "text",
        _ => return None,
    })
}

/// What was asked of one element, all in one question.
struct Facts {
    kind: Option<&'static str>,
    role: String,
    name: String,
    area: Option<CGRect>,
    children: Vec<Element>,
    address: Option<String>,
    selected: bool,
}

/// In this order in the answer.
const FACTS: [&str; 11] = [
    "AXRole",
    "AXSubrole",
    "AXTitle",
    "AXDescription",
    "AXPosition",
    "AXSize",
    "AXChildren",
    "AXHelp",
    "AXPlaceholderValue",
    "AXURL",
    "AXSelected",
];

fn facts(element: &CFType) -> Option<Facts> {
    let names: Vec<CFRetained<CFString>> =
        FACTS.iter().map(|name| CFString::from_str(name)).collect();
    let names = CFArray::from_retained_objects(&names);
    let mut values = std::ptr::null_mut();
    // SAFETY: the names and the place for the answer live through the call.
    let error = unsafe {
        AXUIElementCopyMultipleAttributeValues(
            element,
            std::ptr::from_ref(&*names).cast(),
            0,
            &mut values,
        )
    };
    let values = list(&*own(values).filter(|_| error == 0)?);
    // What an element does not have comes as an error object, of another type.
    let word = |at: usize| values.get(at).and_then(|value| text(value));
    let role = word(0)?;
    let kind = kind(&role, &word(1).unwrap_or_default());
    let mut name = word(2).or_else(|| word(3));
    // The words of a plain text are its name. What is in a field is never
    // read: it may be private.
    if name.is_none() && role == "AXStaticText" {
        name = get(element, "AXValue").and_then(|value| text(&value));
    }
    let name = name
        .or_else(|| word(8))
        .or_else(|| word(7))
        .unwrap_or_default();
    let address = match kind {
        Some("link") => values
            .get(9)
            .and_then(|value| value.downcast_ref::<CFURL>())
            .map(|url| url.string().to_string()),
        // The page a browser shows.
        Some("field") if name.to_lowercase().contains("address") => {
            get(element, "AXValue").and_then(|value| text(&value))
        }
        _ => None,
    };
    Some(Facts {
        kind,
        role,
        name,
        area: values
            .get(4)
            .zip(values.get(5))
            .and_then(|(place, size)| area(place, size)),
        children: values.get(6).map(|all| list(all)).unwrap_or_default(),
        address,
        selected: values
            .get(10)
            .and_then(|value| value.downcast_ref::<CFBoolean>())
            .is_some_and(CFBoolean::as_bool),
    })
}

type Job = Box<dyn FnOnce() + Send>;

fn worker() -> mpsc::Sender<Job> {
    let (ask, asked) = mpsc::channel::<Job>();
    thread::spawn(move || {
        for job in asked {
            autoreleasepool(|_| job());
        }
    });
    ask
}

fn ask<T: Send + 'static>(
    on: &'static OnceLock<mpsc::Sender<Job>>,
    limit: Duration,
    job: impl FnOnce() -> Option<T> + Send + 'static,
) -> Option<T> {
    let asked = Instant::now();
    let (answer, wait) = mpsc::channel();
    let job = Box::new(move || {
        // Nobody waits for it any more.
        if asked.elapsed() < limit {
            let _ = answer.send(job());
        }
    });
    on.get_or_init(worker).send(job).ok()?;
    wait.recv_timeout(limit).ok().flatten()
}

static NAMES: OnceLock<mpsc::Sender<Job>> = OnceLock::new();
static LISTS: OnceLock<mpsc::Sender<Job>> = OnceLock::new();

/// What is at a place, never one of Mikuda's own windows.
fn at(x: i32, y: i32) -> Option<Element> {
    let place = Screens::now().to_points(x, y);
    let hit = |from: &CFType| {
        let mut found = std::ptr::null_mut();
        // SAFETY: the place for the answer lives through the call.
        let error = unsafe {
            AXUIElementCopyElementAtPosition(from, place.x as f32, place.y as f32, &mut found)
        };
        own(found).filter(|_| error == 0)
    };
    let found = hit(&*everything()?)?;
    let mut pid = 0;
    // SAFETY: the place for the number lives through the call.
    unsafe { AXUIElementGetPid(&found, &mut pid) };
    let us = std::process::id() as i32;
    if pid != us {
        return Some(found);
    }
    // Mikuda's cursor lies over it: ask the app below.
    let below = screen::listed().into_iter().find(|window| {
        let (from, size) = (window.area.origin, window.area.size);
        window.pid != us
            && (from.x..from.x + size.width).contains(&place.x)
            && (from.y..from.y + size.height).contains(&place.y)
    })?;
    hit(&*app(below.pid)?)
}

/// The element's own name, or that of the button, link or the like it is in.
pub fn name_at(x: i32, y: i32) -> Option<String> {
    ask(&NAMES, NAME_WAIT, move || {
        let mut element = at(x, y)?;
        let first = facts(&element)?;
        if first.kind.is_some() && !first.name.is_empty() {
            return Some(first.name);
        }
        for _ in 0..3 {
            element = get(&element, "AXParent")?;
            let around = facts(&element)?;
            if around.kind.is_some() && !around.name.is_empty() {
                return Some(around.name);
            }
        }
        // A group or a picture: better than nothing. Never a window's title.
        let plain = !["AXWindow", "AXApplication", "AXWebArea", "AXScrollArea"]
            .contains(&first.role.as_str());
        (plain && !first.name.is_empty()).then_some(first.name)
    })
}

pub fn area_at(x: i32, y: i32) -> Option<Rect> {
    ask(&NAMES, NAME_WAIT, move || {
        let area = Screens::now().rect(area_of(&*at(x, y)?)?);
        (area.width > 0 && area.height > 0).then_some(area)
    })
}

/// Browsers and apps made like them name what is in a page only when asked to.
fn wake(pid: i32, app: &CFType, name: &str) {
    static WOKEN: Mutex<BTreeSet<i32>> = Mutex::new(BTreeSet::new());
    if !WOKEN.lock().unwrap_or_else(|e| e.into_inner()).insert(pid) {
        return;
    }
    let yes = CFBoolean::new(true);
    set(app, "AXManualAccessibility", yes);
    let name = name.to_lowercase();
    if ["chrome", "chromium", "edge", "brave", "vivaldi", "opera"]
        .iter()
        .any(|browser| name.contains(browser))
    {
        set(app, "AXEnhancedUserInterface", yes);
    }
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= 2.0
}

/// The Accessibility side of a window from the window list.
fn window(app: &CFType, listed: &Listed) -> Option<Element> {
    let all = list(&*get(app, "AXWindows")?);
    let title = |window: &Element| get(window, "AXTitle").and_then(|title| text(&title));
    let same: Vec<Element> = all
        .iter()
        .filter(|window| {
            area_of(window).is_some_and(|area| {
                near(area.origin.x, listed.area.origin.x)
                    && near(area.origin.y, listed.area.origin.y)
                    && near(area.size.width, listed.area.size.width)
                    && near(area.size.height, listed.area.size.height)
            })
        })
        .cloned()
        .collect();
    // Two at one place: the title decides.
    same.iter()
        .find(|window| title(window).as_deref() == Some(listed.title.trim()))
        .or_else(|| same.first())
        .cloned()
        .or_else(|| in_full_screen(app, all, listed))
}

/// The same place, but beginning higher: a page with its bars.
fn holds(window: CGRect, page: CGRect) -> bool {
    let bottom = |area: CGRect| area.origin.y + area.size.height;
    near(window.origin.x, page.origin.x)
        && near(window.size.width, page.size.width)
        && near(bottom(window), bottom(page))
        && window.origin.y <= page.origin.y
}

fn full(window: &CFType) -> bool {
    get(window, "AXFullScreen")
        .and_then(|yes| yes.downcast_ref::<CFBoolean>().map(CFBoolean::value))
        == Some(true)
}

/// Which of these titles is the wanted one: the same, or the only one that
/// goes on with a dash and the name of its app.
fn the_one(titles: &[String], wanted: &str) -> Option<usize> {
    if wanted.is_empty() {
        return None;
    }
    let only = |fits: &dyn Fn(&str) -> bool| {
        let mut found = (0..titles.len()).filter(|&at| fits(&titles[at]));
        let first = found.next()?;
        found.next().is_none().then_some(first)
    };
    if titles.iter().any(|title| title == wanted) {
        return only(&|title| title == wanted);
    }
    only(&|title| {
        title
            .strip_prefix(wanted)
            .is_some_and(|rest| rest.starts_with(" - ") || rest.starts_with(" – "))
    })
}

/// In full screen a window takes no close and no minimize. Bring it out first.
fn out_of_full_screen(window: &CFType) {
    if !full(window) || !set(window, "AXFullScreen", CFBoolean::new(false)) {
        return;
    }
    let until = Instant::now() + SLIDE;
    while full(window) && Instant::now() < until {
        thread::sleep(Duration::from_millis(50));
    }
    // macOS still slides for a moment after it says so.
    thread::sleep(Duration::from_millis(700));
}

/// In full screen the window list has only the page, without its bars, so the
/// sizes differ. Then it is the one full-screen window that holds the page.
fn in_full_screen(app: &CFType, all: Vec<Element>, listed: &Listed) -> Option<Element> {
    let title = |window: &Element| get(window, "AXTitle").and_then(|title| text(&title));
    let mut same: Vec<Element> = all
        .into_iter()
        .filter(|window| {
            full(window) && area_of(window).is_some_and(|area| holds(area, listed.area))
        })
        .collect();
    // More than one on different screens: only this title. A browser may add
    // its own name to it here.
    if same.len() > 1 {
        let titles: Vec<String> = same
            .iter()
            .map(|window| title(window).unwrap_or_default())
            .collect();
        if let Some(at) = the_one(&titles, listed.title.trim()) {
            return Some(same.remove(at));
        }
        // The window in front is also the one the app says has the keys.
        if screen::front().is_none_or(|front| front.id != listed.number.to_string()) {
            return None;
        }
        let keys = get(app, "AXFocusedWindow")?;
        same.retain(|window| **window == *keys);
    }
    (same.len() == 1).then(|| same.remove(0))
}

fn listed(id: &str) -> Option<Listed> {
    let number: u32 = id.parse().ok()?;
    screen::listed()
        .into_iter()
        .find(|window| window.number == number)
}

struct Reading {
    until: Instant,
    screens: Screens,
    things: Vec<Thing>,
}

impl Reading {
    fn over(&self) -> bool {
        self.things.len() >= AT_MOST || Instant::now() >= self.until
    }

    fn keep(&mut self, facts: &Facts) {
        let (Some(kind), Some(area)) = (facts.kind, facts.area) else {
            return;
        };
        if area.size.width < 1.0 || area.size.height < 1.0 {
            return;
        }
        self.things.push(Thing {
            kind,
            name: facts.name.clone(),
            address: facts.address.clone(),
            keys: None,
            area: self.screens.rect(area),
        });
    }

    /// Everything inside that is seen through `shown`.
    fn inside(&mut self, element: &CFType, shown: CGRect, depth: usize) {
        if depth > DEEPEST || self.over() {
            return;
        }
        let Some(facts) = facts(element) else { return };
        let mut shown = shown;
        if let Some(area) = facts.area
            && area.size.width > 0.0
            && area.size.height > 0.0
        {
            let Some(left) = overlap(shown, area) else {
                return;
            };
            // Only these cut off what is in them.
            if matches!(facts.role.as_str(), "AXScrollArea" | "AXWebArea") {
                shown = left;
            }
        }
        self.keep(&facts);
        for child in &facts.children {
            self.inside(child, shown, depth + 1);
        }
    }

    /// The names along the top of the screen, and the menu that is open.
    fn menus(&mut self, bar: &CFType) {
        let Some(bar) = facts(bar) else { return };
        for item in bar.children.iter().filter_map(|item| facts(item)) {
            self.keep(&item);
            if !item.selected {
                continue;
            }
            for menu in item.children.iter().filter_map(|menu| facts(menu)) {
                for choice in menu.children.iter().filter_map(|choice| facts(choice)) {
                    self.keep(&choice);
                }
            }
        }
    }
}

fn overlap(a: CGRect, b: CGRect) -> Option<CGRect> {
    let x = a.origin.x.max(b.origin.x);
    let y = a.origin.y.max(b.origin.y);
    let right = (a.origin.x + a.size.width).min(b.origin.x + b.size.width);
    let bottom = (a.origin.y + a.size.height).min(b.origin.y + b.size.height);
    (right > x && bottom > y).then_some(CGRect {
        origin: CGPoint { x, y },
        size: CGSize {
            width: right - x,
            height: bottom - y,
        },
    })
}

pub fn in_window(front: &Front) -> Option<Vec<Thing>> {
    let id = front.id.clone();
    ask(&LISTS, LIST_WAIT, move || {
        let until = Instant::now() + READING;
        let listed = listed(&id)?;
        let app = app(listed.pid)?;
        wake(listed.pid, &app, &listed.app);
        let mut reading = Reading {
            until,
            screens: Screens::now(),
            things: Vec::new(),
        };
        if let Some(bar) = get(&app, "AXMenuBar") {
            reading.menus(&bar);
        }
        let window = window(&app, &listed).or_else(|| get(&app, "AXFocusedWindow"))?;
        // In full screen the listed window is only the page: its bars too.
        let whole = area_of(&window).filter(|area| holds(*area, listed.area));
        reading.inside(&window, whole.unwrap_or(listed.area), 0);
        Some(reading.things)
    })
}

/// The box that has the keyboard, by its kind and names. What is in it is
/// never read.
pub fn text_box(front: &Front) -> Option<TextBox> {
    // SAFETY: a plain question. On while a password is typed, in any app.
    let guarded = unsafe { IsSecureEventInputEnabled() } != 0;
    if guarded {
        return Some(TextBox {
            secret: true,
            ..TextBox::default()
        });
    }
    let id = front.id.clone();
    ask(&NAMES, BOX_WAIT, move || {
        let listed = listed(&id)?;
        let app = app(listed.pid)?;
        wake(listed.pid, &app, &listed.app);
        let element = get(&app, "AXFocusedUIElement")?;
        let word = |name: &str| get(&element, name).and_then(|value| text(&value));
        let role = word("AXRole")?;
        if !["AXTextField", "AXTextArea", "AXComboBox"].contains(&role.as_str()) {
            return None;
        }
        let hints: Vec<String> = [
            "AXTitle",
            "AXDescription",
            "AXPlaceholderValue",
            "AXHelp",
            "AXDOMIdentifier",
        ]
        .into_iter()
        .filter_map(word)
        .collect();
        let hints = hints.join("; ");
        Some(TextBox {
            secret: word("AXSubrole").as_deref() == Some("AXSecureTextField")
                || risk::secret_field(&hints),
            lines: role == "AXTextArea",
            terminal: risk::terminal(&listed.app, &hints),
        })
    })
}

/// Reading every menu of a big app, on a thread of its own.
const MENUS_WAIT: Duration = Duration::from_secs(12);
const MENUS_READING: Duration = Duration::from_secs(10);
const COMMANDS_AT_MOST: usize = 1500;
/// A menu, a menu in it, and one more.
const MENUS_DEEP: usize = 3;
static MENUS: OnceLock<mpsc::Sender<Job>> = OnceLock::new();

/// A menu command's shortcut, in Mikuda's words.
fn shortcut(item: &CFType) -> Option<String> {
    let number = |name: &str| {
        get(item, name)?
            .downcast_ref::<CFNumber>()
            .and_then(CFNumber::as_i64)
    };
    let signs = get(item, "AXMenuItemCmdChar").and_then(|value| text(&value));
    let by_sign = signs.and_then(|signs| {
        let mut signs = signs.chars();
        let one = signs.next().filter(|_| signs.next().is_none())?;
        one.is_ascii_graphic()
            .then(|| crate::input::Key::Char(one.to_ascii_lowercase()))
    });
    let key = by_sign.or_else(|| {
        let code = number("AXMenuItemCmdVirtualKey")?;
        mac_keys::key(u16::try_from(code).ok()?)
    })?;
    // Command goes with it unless 8 is set.
    let with = number("AXMenuItemCmdModifiers").unwrap_or(0);
    let held = saw::Held {
        ctrl: with & 4 != 0,
        alt: with & 2 != 0,
        shift: with & 1 != 0,
        win: with & 8 == 0,
    };
    Some(saw::written(key, held, true))
}

fn commands(menu: &CFType, path: &[String], until: Instant, out: &mut Vec<Command>) {
    let Some(menu) = facts(menu) else { return };
    for item in &menu.children {
        if out.len() >= COMMANDS_AT_MOST || Instant::now() >= until {
            return;
        }
        let Some(item_facts) = facts(item) else {
            continue;
        };
        // A line between two groups has no name.
        if item_facts.name.is_empty() {
            continue;
        }
        let mut path = path.to_vec();
        path.push(item_facts.name.clone());
        match item_facts.children.first() {
            Some(inside) if path.len() <= MENUS_DEEP => commands(inside, &path, until, out),
            Some(_) => {}
            None => out.push(Command {
                keys: shortcut(item),
                path,
            }),
        }
    }
}

/// Every command in the menus along the top of the screen. macOS gives them
/// without opening one.
pub fn menus(front: &Front) -> Option<Vec<Command>> {
    let id = front.id.clone();
    ask(&MENUS, MENUS_WAIT, move || {
        let until = Instant::now() + MENUS_READING;
        let app = app(listed(&id)?.pid)?;
        let bar = facts(&*get(&app, "AXMenuBar")?)?;
        let mut all = Vec::new();
        // The first is the Apple menu, the same in every app.
        for item in bar.children.iter().skip(1).filter_map(|item| facts(item)) {
            for menu in &item.children {
                commands(menu, std::slice::from_ref(&item.name), until, &mut all);
            }
        }
        Some(all)
    })
}

/// A box that asks something has few parts. Other windows are passed over.
const PARTS_OF_A_BOX: usize = 40;

/// A box, and its buttons by name.
type OpenBox = (AskBox, Vec<(String, Element)>);

/// The words and buttons of a small window, with the buttons themselves.
fn ask_box(window: &CFType) -> Option<OpenBox> {
    fn read(
        element: &Element,
        depth: usize,
        left: &mut usize,
        words: &mut Vec<String>,
        buttons: &mut Vec<(String, Element)>,
    ) -> Option<()> {
        *left = left.checked_sub(1)?;
        let facts = facts(element)?;
        match facts.kind {
            Some("text") => words.extend(facts.name.split_whitespace().map(String::from)),
            // The round buttons of a window have no name.
            Some("button") if !facts.name.is_empty() => {
                buttons.push((facts.name, element.clone()));
            }
            _ => {}
        }
        if depth < 8 {
            for child in &facts.children {
                read(child, depth + 1, left, words, buttons)?;
            }
        }
        Some(())
    }
    let mut left = PARTS_OF_A_BOX;
    let (mut words, mut buttons) = (Vec::new(), Vec::new());
    for child in list(&*get(window, "AXChildren")?) {
        read(&child, 0, &mut left, &mut words, &mut buttons)?;
    }
    if words.is_empty() || buttons.is_empty() {
        return None;
    }
    let mut named: Vec<String> = buttons.iter().map(|(name, _)| name.clone()).collect();
    named.sort();
    let asked = AskBox {
        words: words.join(" "),
        buttons: named,
    };
    Some((asked, buttons))
}

fn boxes(pid: i32) -> Option<Vec<OpenBox>> {
    let app = app(pid)?;
    let windows = list(&*get(&app, "AXWindows")?);
    Some(windows.iter().filter_map(|w| ask_box(w)).collect())
}

/// The boxes of this app that ask something. With no app there are none.
pub fn asks(pid: Option<i32>) -> Option<Vec<AskBox>> {
    let Some(pid) = pid else {
        return Some(Vec::new());
    };
    ask(&LISTS, LIST_WAIT, move || {
        Some(boxes(pid)?.into_iter().map(|(asked, _)| asked).collect())
    })
}

/// Press a button of a box, only if exactly one box is still just like that.
/// Goes on beside, so nobody waits for it.
pub fn answer(pid: i32, asked: AskBox, button: String) {
    let since = Instant::now();
    let job = Box::new(move || {
        if since.elapsed() >= LIST_WAIT {
            return;
        }
        let mut same = boxes(pid).unwrap_or_default();
        same.retain(|(there, _)| *there == asked);
        if let [(_, buttons)] = same.as_slice()
            && let Some((_, element)) = buttons.iter().find(|(name, _)| *name == button)
        {
            press(element, "AXPress");
        }
    });
    let _ = LISTS.get_or_init(worker).send(job);
}

/// The file open in the window in front, as its app gives it. Only its
/// address: nothing in it is read.
pub fn open_file() -> Option<PathBuf> {
    let id = screen::front()?.id;
    ask(&LISTS, LIST_WAIT, move || {
        let listed = listed(&id)?;
        let app = app(listed.pid)?;
        let window = window(&app, &listed)?;
        file_at(&text(&*get(&window, "AXDocument")?)?)
    })
}

/// The title a window gives to Accessibility. The window list leaves out
/// what a browser adds for a private window.
pub fn own_title(id: &str) -> Option<String> {
    let id = id.to_owned();
    ask(&LISTS, LIST_WAIT, move || {
        let listed = listed(&id)?;
        let app = app(listed.pid)?;
        text(&*get(&*window(&app, &listed)?, "AXTitle")?)
    })
}

/// The address of the page a browser's window shows.
pub fn page(front: &Front) -> Option<String> {
    let id = front.id.clone();
    ask(&LISTS, LIST_WAIT, move || {
        let listed = listed(&id)?;
        let app = app(listed.pid)?;
        let window = window(&app, &listed)?;
        text(&*get(&window, "AXDocument")?).filter(|address| !address.is_empty())
    })
}

/// The path of an address that begins with `file:`. A page has another one.
fn file_at(address: &str) -> Option<PathBuf> {
    if !address.starts_with("file:") {
        return None;
    }
    let path = CFURL::from_string(None, &CFString::from_str(address), None)?.to_file_path()?;
    path.is_absolute().then_some(path)
}

/// False if it could not be done.
pub fn act(action: WindowAction, id: &str) -> bool {
    autoreleasepool(|_| {
        if listed(id).is_none() && !go_to(id) {
            return false;
        }
        let done = || -> Option<bool> {
            let listed = listed(id)?;
            let app = app(listed.pid)?;
            let window = window(&app, &listed)?;
            let yes = CFBoolean::new(true);
            Some(match action {
                WindowAction::Show => {
                    press(&window, "AXRaise");
                    set(&window, "AXMain", yes);
                    set(&app, "AXFrontmost", yes);
                    came_forward(id)
                }
                WindowAction::Minimize => {
                    out_of_full_screen(&window);
                    set(&window, "AXMinimized", yes)
                }
                WindowAction::Maximize => fill(&window, &listed),
                WindowAction::Close => {
                    out_of_full_screen(&window);
                    press(&*get(&window, "AXCloseButton")?, "AXPress")
                }
            })
        };
        done().unwrap_or(false)
    })
}

/// How long macOS may take to slide to another screen.
const SLIDE: Duration = Duration::from_millis(2500);

/// Go to the screen this window is on, as a swipe or Command and Tab would.
/// True once it can be seen.
fn go_to(id: &str) -> bool {
    let Some(wanted) = screen::elsewhere()
        .into_iter()
        .find(|window| window.number.to_string() == id)
    else {
        return false;
    };
    let Some(app) = app(wanted.pid) else {
        return false;
    };
    // An app with windows on more screens has them all in its Window menu.
    // Coming to the front alone would stay with the nearest one.
    let picked = window_menu(&app, &wanted.title).is_some_and(|item| press(&item, "AXPress"));
    if let Some(running) = NSRunningApplication::runningApplicationWithProcessIdentifier(wanted.pid)
    {
        #[allow(deprecated)]
        running.activateWithOptions(NSApplicationActivationOptions::empty());
    }
    set(&app, "AXFrontmost", CFBoolean::new(true));
    let until = Instant::now() + SLIDE;
    let mut asked_again = picked;
    loop {
        if screen::listed()
            .iter()
            .any(|window| window.number == wanted.number)
        {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        // In front now, but on another of its screens: its menu may be ready.
        if !asked_again && screen::front().is_some_and(|front| front.app == wanted.app) {
            asked_again = true;
            if let Some(item) = window_menu(&app, &wanted.title) {
                press(&item, "AXPress");
            }
        }
        thread::sleep(Duration::from_millis(40));
    }
}

/// The line for a window in its app's Window menu, only with exactly its
/// title. No other menu is looked at: a page in a History menu can have the
/// same name.
fn window_menu(app: &CFType, title: &str) -> Option<Element> {
    let bar = get(app, "AXMenuBar")?;
    let named = |element: &Element| get(element, "AXTitle").and_then(|name| text(&name));
    let menu = list(&*get(&bar, "AXChildren")?)
        .into_iter()
        .find(|menu| named(menu).as_deref() == Some("Window"))?;
    let inside = list(&*get(&menu, "AXChildren")?).into_iter().next()?;
    let mut same = list(&*get(&inside, "AXChildren")?)
        .into_iter()
        .filter(|item| named(item).as_deref() == Some(title.trim()));
    let item = same.next()?;
    // Two with one title: which is meant is not known.
    same.next().is_none().then_some(item)
}

fn came_forward(id: &str) -> bool {
    let until = Instant::now() + Duration::from_millis(800);
    loop {
        if screen::front().is_some_and(|front| front.id == id) {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        thread::sleep(Duration::from_millis(15));
    }
}

/// As big as its screen, without macOS's own full screen.
fn fill(window: &CFType, listed: &Listed) -> bool {
    let wrapped = |kind, a: f64, b: f64| {
        let value = [a, b];
        // SAFETY: both kinds are two 64-bit numbers, copied by the call.
        own(unsafe { AXValueCreate(kind, value.as_ptr().cast()) })
    };
    let middle = CGPoint {
        x: listed.area.origin.x + listed.area.size.width / 2.0,
        y: listed.area.origin.y + listed.area.size.height / 2.0,
    };
    let Some(screen) = Screens::now().points.into_iter().find(|screen| {
        (screen.x..screen.x + screen.width).contains(&middle.x)
            && (screen.y..screen.y + screen.height).contains(&middle.y)
    }) else {
        return false;
    };
    let moved =
        wrapped(POINT, screen.x, screen.y).is_some_and(|place| set(window, "AXPosition", &place));
    // macOS keeps it below the menu bar, so ask where it really is.
    let top = area_of(window).map_or(screen.y, |area| area.origin.y);
    moved
        && wrapped(SIZE, screen.width, screen.y + screen.height - top)
            .is_some_and(|size| set(window, "AXSize", &size))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, width: f64, height: f64) -> CGRect {
        CGRect {
            origin: CGPoint { x, y },
            size: CGSize { width, height },
        }
    }

    #[test]
    fn only_what_overlaps_is_shown() {
        let shown = rect(0.0, 0.0, 100.0, 100.0);
        assert_eq!(
            overlap(shown, rect(50.0, 60.0, 100.0, 100.0)),
            Some(rect(50.0, 60.0, 50.0, 40.0))
        );
        assert_eq!(overlap(shown, rect(0.0, 100.0, 10.0, 10.0)), None);
    }

    #[test]
    fn two_full_screen_windows_are_told_apart_by_title() {
        let all = |titles: &[&str]| titles.iter().map(|t| (*t).to_owned()).collect::<Vec<_>>();
        let two = all(&[
            "Cats - YouTube - Google Chrome - Rahim",
            "Inbox - Google Chrome",
        ]);
        assert_eq!(the_one(&two, "Cats - YouTube"), Some(0));
        assert_eq!(the_one(&two, "Inbox"), Some(1));
        assert_eq!(the_one(&two, "Cat"), None);
        assert_eq!(the_one(&two, ""), None);
        assert_eq!(the_one(&all(&["Inbox", "Inbox - Mail"]), "Inbox"), Some(0));
        // Which of two is meant is not known.
        assert_eq!(the_one(&all(&["Inbox", "Inbox"]), "Inbox"), None);
        assert_eq!(the_one(&all(&["New - A", "New - B"]), "New"), None);
    }

    #[test]
    fn kinds_have_a_models_words() {
        assert_eq!(kind("AXRadioButton", "AXTabButton"), Some("tab"));
        assert_eq!(kind("AXRadioButton", ""), Some("option"));
        assert_eq!(kind("AXGroup", ""), None);
    }

    #[test]
    fn a_slow_app_holds_nothing_up() {
        static SLOW: OnceLock<mpsc::Sender<Job>> = OnceLock::new();
        let (hold, held) = mpsc::channel::<()>();
        let start = Instant::now();
        let nothing: Option<()> = ask(&SLOW, Duration::from_millis(20), move || {
            let _ = held.recv();
            None
        });
        assert!(nothing.is_none() && start.elapsed() < Duration::from_secs(2));
        drop(hold);
    }

    /// By hand: reads the menus of the app in front, and runs nothing.
    #[test]
    #[ignore = "reads the menus of the real app in front"]
    fn real_menus_are_read() {
        // With the screen locked nothing is in front: any open app will do.
        let front = screen::front()
            .or_else(|| {
                let window = screen::listed().into_iter().next()?;
                Some(Front {
                    id: window.number.to_string(),
                    app: window.app,
                    title: String::new(),
                    area: Screens::now().rect(window.area),
                    elevated: false,
                })
            })
            .expect("an open window");
        let start = Instant::now();
        let all = menus(&front).expect("menus");
        let took = start.elapsed();
        let (guide, count) = crate::learn::guide_of(&all);
        let keys = all.iter().filter(|one| one.keys.is_some()).count();
        println!(
            "{}: {} commands ({keys} with keys) in {took:?}; {count} kept, {} letters",
            front.app,
            all.len(),
            guide.len()
        );
        for line in guide.lines().filter(|line| line.contains(": ")).take(12) {
            println!("{line}");
        }
        assert!(count > 0);
    }
}
