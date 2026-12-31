//! What a brain may see: the window in front with its own menus and boxes,
//! never the rest of the screen. See `docs/describe/safety.md` 12k.

use std::{
    sync::{Mutex, MutexGuard},
    time::Duration,
};

use crate::{
    jpeg, private,
    screen::{COVER, Monitor, Picture, Rect},
    system::{Front, System},
};

/// Something on the screen, as the system lists it from front to back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Layer {
    pub id: String,
    /// The program it belongs to.
    pub program: u32,
    pub app: String,
    pub title: String,
    pub area: Rect,
    /// A menu, list or tip: never a window of its own.
    pub part: bool,
    /// The window this one was opened from, where the system says so.
    pub owner: Option<String>,
}

pub const NO_WINDOW: &str = "No window is in front, so there is nothing to show.";
pub const UNSURE: &str = "I could not tell for sure which windows are on the screen, so nothing of it \
                      was sent. Look again in a moment.";
const NOT_THERE: &str = "That window is private. Use it at the computer.";
const NOT_HERE: &str = "Nothing of the window in front is on that monitor.";
/// Pictures taken again when windows moved meanwhile.
const TRIES: usize = 5;
const BETWEEN: Duration = Duration::from_millis(40);
/// How long a page's address is believed while the window's title stays.
const KNOWN_FOR: Duration = Duration::from_secs(2);
/// Windows remembered as private by their page's address.
const REMEMBERED: usize = 40;

/// What is told about a private window in front.
pub fn private_in_front(why: &str) -> String {
    format!(
        "The window in front is private ({why}), so nothing of it was sent, and I do nothing in \
         it. Opening an app or going to another window still works."
    )
}

/// The last thing a brain got of the screen, for the user to look at. In
/// memory only.
#[derive(Clone, Default)]
pub struct Sent {
    /// The last picture, as a JPEG, and when, in seconds since 1970.
    pub picture: Option<(Vec<u8>, u64)>,
    /// When only words went last.
    pub words: Option<u64>,
}

#[derive(Default)]
struct Known {
    names: Option<(Duration, Vec<String>)>,
    /// The page last asked for: window, title, when, address.
    page: Option<(String, String, Duration, Option<String>)>,
    /// Windows whose page was private, with their title then.
    private: Vec<(String, String)>,
    /// Browser windows, and whether the browser marks them as private.
    marked: Vec<(String, bool)>,
    sent: Sent,
    tally: Tally,
}

/// What went to AIs since the last line of the history: to whom, and how many
/// pictures of the screen or a page.
#[derive(Default)]
struct Tally {
    to: Vec<String>,
    pictures: u32,
}

/// Keeps for a moment what is asked often.
#[derive(Default)]
pub struct Eyes(Mutex<Known>);

impl Eyes {
    fn known(&self) -> MutexGuard<'_, Known> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn names(&self, system: &dyn System) -> Vec<String> {
        let now = system.now();
        if let Some((at, names)) = &self.known().names
            && now.saturating_sub(*at) < KNOWN_FOR
        {
            return names.clone();
        }
        let names = private::names(system);
        self.known().names = Some((now, names.clone()));
        names
    }

    /// The user changed the list.
    pub fn forget_names(&self) {
        self.known().names = None;
    }

    /// Why this window is private, by its app and title alone. Quick.
    pub fn private_by_title(&self, system: &dyn System, front: &Front) -> Option<&'static str> {
        self.private_named(system, &front.id, &front.app, &front.title)
    }

    pub fn private_named(
        &self,
        system: &dyn System,
        id: &str,
        app: &str,
        title: &str,
    ) -> Option<&'static str> {
        let names = self.names(system);
        if private::is_browser(app) && self.marked(system, id, title) {
            return Some("a private browser window");
        }
        if let Some(why) = private::why(app, title, None, &names) {
            // The page's address may know better: a page about banks.
            let known = self.known();
            let fine = known.page.as_ref().is_some_and(|(was, named, _, address)| {
                was == id
                    && named == title
                    && address.is_some()
                    && private::why(app, title, address.as_deref(), &names).is_none()
            });
            return (!fine).then_some(why);
        }
        self.known()
            .private
            .iter()
            .any(|(was, named)| was == id && named == title)
            .then_some("a bank or payment page")
    }

    /// Why this window is private, or `None`. In a browser the page's address
    /// counts too.
    pub fn private(&self, system: &dyn System, front: &Front) -> Option<&'static str> {
        let names = self.names(system);
        if private::is_browser(&front.app) && self.marked(system, &front.id, &front.title) {
            return Some("a private browser window");
        }
        let address = private::is_browser(&front.app)
            .then(|| self.page(system, front))
            .flatten();
        let why = private::why(&front.app, &front.title, address.as_deref(), &names);
        if why.is_some() && address.is_some() {
            let mut known = self.known();
            let this = (front.id.clone(), front.title.clone());
            if !known.private.contains(&this) {
                known.private.push(this);
                if known.private.len() > REMEMBERED {
                    known.private.remove(0);
                }
            }
        }
        why
    }

    /// Whether the browser itself marks this window as private. Such a window
    /// stays so, and a usual one never becomes one.
    fn marked(&self, system: &dyn System, id: &str, title: &str) -> bool {
        if private::private_browsing(title) {
            return true;
        }
        if let Some((_, marked)) = self.known().marked.iter().find(|(was, _)| was == id) {
            return *marked;
        }
        // Not asked yet, or it did not answer: ask again the next time.
        let Some(own) = system.own_title(id) else {
            return false;
        };
        let marked = private::private_browsing(&own);
        let mut known = self.known();
        known.marked.push((id.to_owned(), marked));
        if known.marked.len() > REMEMBERED {
            known.marked.remove(0);
        }
        marked
    }

    fn page(&self, system: &dyn System, front: &Front) -> Option<String> {
        let now = system.now();
        if let Some((id, title, at, address)) = &self.known().page
            && *id == front.id
            && *title == front.title
            && now.saturating_sub(*at) < KNOWN_FOR
        {
            return address.clone();
        }
        let address = system.page(front);
        self.known().page = Some((front.id.clone(), front.title.clone(), now, address.clone()));
        address
    }

    /// A list just read says which page this window shows.
    pub fn is_private_page(&self, system: &dyn System, front: &Front, address: &str) -> bool {
        private::is_browser(&front.app)
            && private::why(&front.app, &front.title, Some(address), &self.names(system)).is_some()
    }

    pub fn sent_picture(&self, system: &dyn System, file: &[u8]) {
        let mut known = self.known();
        known.sent.picture = Some((file.to_vec(), system.calendar()));
        known.tally.pictures += 1;
    }

    /// The words of a request go to this AI.
    pub fn asked(&self, to: &str) {
        let mut known = self.known();
        if !known.tally.to.iter().any(|one| one == to) {
            known.tally.to.push(to.into());
        }
    }

    /// What went to an AI since this was last asked, for the history.
    pub fn take_told(&self) -> String {
        let Tally { to, pictures } = std::mem::take(&mut self.known().tally);
        if to.is_empty() {
            return "Nothing".into();
        }
        let pictures = match pictures {
            0 => String::new(),
            1 => " and 1 picture".into(),
            many => format!(" and {many} pictures"),
        };
        format!("Words{pictures}, to {}", to.join(" and "))
    }

    pub fn sent_words(&self, system: &dyn System) {
        self.known().sent.words = Some(system.calendar());
    }

    pub fn sent(&self) -> Sent {
        self.known().sent.clone()
    }
}

/// A picture for a brain, and why it shows nothing, if it does not.
pub struct View {
    pub picture: Picture,
    pub hidden: Option<String>,
    /// The windows that were there.
    pub plan: Plan,
}

/// Which layers may be seen, from front to back.
#[derive(Debug, PartialEq, Eq)]
pub struct Plan(Vec<(String, Rect, bool)>);

impl Plan {
    /// The window at a place and where it is, `None` on the desktop. An error
    /// where something private lies.
    pub fn at(&self, (x, y): (i32, i32)) -> Result<Option<(&str, Rect)>, String> {
        match self.0.iter().find(|(_, area, _)| area.contains(x, y)) {
            Some((_, _, false)) => Err(NOT_THERE.into()),
            Some((id, area, true)) => Ok(Some((id, *area))),
            None => Ok(None),
        }
    }
}

/// The window a layer belongs to in the end.
fn root<'a>(layers: &'a [Layer], layer: &'a Layer) -> &'a str {
    let mut id = layer.id.as_str();
    let mut owner = layer.owner.as_deref();
    // A few steps are enough, and a circle cannot catch us.
    for _ in 0..8 {
        let Some(next) = owner.filter(|next| *next != id) else {
            break;
        };
        id = next;
        owner = layers
            .iter()
            .find(|layer| layer.id == id)
            .and_then(|layer| layer.owner.as_deref());
    }
    id
}

/// The front window's own layers: itself, its menus and boxes, and the
/// window a box belongs to. `None` if the front window is not among them.
fn family(layers: &[Layer], front: &Front) -> Option<Vec<bool>> {
    let at = layers.iter().position(|layer| layer.id == front.id)?;
    let first = &layers[at];
    let top = root(layers, first);
    // A sheet without a title, as on a Mac, hangs on the window under it.
    let (x, y) = first.area.middle();
    let holder = first.title.trim().is_empty().then(|| {
        layers.iter().enumerate().skip(at + 1).find(|(_, layer)| {
            layer.program == first.program
                && !layer.part
                && !layer.title.trim().is_empty()
                && layer.area.contains(x, y)
        })
    });
    let holder = holder.flatten().map(|(i, _)| i);
    Some(
        layers
            .iter()
            .enumerate()
            .map(|(i, layer)| {
                i == at
                    || Some(i) == holder
                    || root(layers, layer) == top
                    || (layer.part && layer.program == first.program)
            })
            .collect(),
    )
}

/// The front window's own layers, and the places where something that is not
/// its own lies over it.
pub fn around(system: &dyn System, front: &Front) -> Option<(Vec<Layer>, Vec<Rect>)> {
    let layers = system.layers()?;
    let own = family(&layers, front)?;
    let at = layers.iter().position(|layer| layer.id == front.id)?;
    let over = layers
        .iter()
        .zip(&own)
        .take(at)
        .filter(|(_, own)| !**own)
        .map(|(layer, _)| layer.area)
        .collect();
    let own = layers
        .into_iter()
        .zip(own)
        .filter(|(_, own)| *own)
        .map(|(layer, _)| layer)
        .collect();
    Some((own, over))
}

fn as_front(layer: &Layer) -> Front {
    Front {
        id: layer.id.clone(),
        app: layer.app.clone(),
        title: layer.title.clone(),
        area: layer.area,
        elevated: false,
    }
}

fn touch(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height
}

/// What may be seen now, or why nothing may.
fn plan(
    system: &dyn System,
    eyes: &Eyes,
    front: Option<&Front>,
    everything: bool,
) -> Result<Plan, String> {
    let layers = system.layers().ok_or(UNSURE)?;
    let ours = front.is_some_and(|front| system.is_ours(front));
    let own = front
        .filter(|_| !ours)
        .map(|front| family(&layers, front).ok_or(UNSURE));
    let own = match own {
        Some(Ok(own)) => Some(own),
        // All of the screen may be shown: which one is in front matters less.
        Some(Err(why)) if !everything => return Err(why.into()),
        _ => None,
    };
    if let Some(front) = front.filter(|_| !ours) {
        // A menu or sheet over a private window has no name of its own.
        let private = eyes.private(system, front).or_else(|| {
            layers
                .iter()
                .zip(own.iter().flatten())
                .filter(|(layer, own)| **own && !layer.part && layer.id != front.id)
                .find_map(|(layer, _)| eyes.private(system, &as_front(layer)))
        });
        if let Some(why) = private {
            return Err(private_in_front(why));
        }
    }
    if !everything {
        let own = own.ok_or(NO_WINDOW)?;
        return Ok(Plan(
            layers
                .into_iter()
                .zip(own)
                .map(|(layer, own)| (layer.id, layer.area, own))
                .collect(),
        ));
    }
    let hidden: Vec<bool> = layers
        .iter()
        .map(|layer| !layer.part && eyes.private(system, &as_front(layer)).is_some())
        .collect();
    let programs: Vec<u32> = layers
        .iter()
        .zip(&hidden)
        .filter(|(_, hidden)| **hidden)
        .map(|(layer, _)| layer.program)
        .collect();
    Ok(Plan(
        layers
            .into_iter()
            .zip(hidden)
            .map(|(layer, hidden)| {
                let shown = !hidden && !(layer.part && programs.contains(&layer.program));
                (layer.id, layer.area, shown)
            })
            .collect(),
    ))
}

/// Paint grey what the plan does not allow. Places with no window at all are
/// the desktop: shown only with everything. The picture may be smaller than
/// the monitor: then what is hidden gets a little more room, never less.
fn paint(picture: &mut Picture, monitor: &Monitor, plan: &Plan, everything: bool) {
    let (width, height) = (picture.width, picture.height);
    let small = (width, height) != (monitor.area.width, monitor.area.height);
    // `more` takes the edge outwards, else inwards.
    let edge = |place: i32, size: i32, whole: i32, more: bool, end: bool| {
        if !small {
            return place.clamp(0, size);
        }
        let (at, whole) = (i64::from(place) * i64::from(size), i64::from(whole.max(1)));
        let down = at.div_euclid(whole);
        let up = -(-at).div_euclid(whole);
        let place = match (more, end) {
            (true, false) => down - 1,
            (true, true) => up + 1,
            (false, false) => up,
            (false, true) => down,
        };
        place.clamp(0, i64::from(size)) as i32
    };
    let areas: Vec<(Rect, bool)> = plan
        .0
        .iter()
        .map(|(_, area, shown)| {
            let (x, y) = (area.x - monitor.area.x, area.y - monitor.area.y);
            let (wide, high) = (monitor.area.width, monitor.area.height);
            let more = !*shown;
            let left = edge(x, width, wide, more, false);
            let top = edge(y, height, high, more, false);
            let right = edge(x + area.width, width, wide, more, true);
            let bottom = edge(y + area.height, height, high, more, true);
            let area = Rect {
                x: left,
                y: top,
                width: right - left,
                height: bottom - top,
            };
            (area, *shown)
        })
        .filter(|(area, _)| area.width > 0 && area.height > 0)
        .collect();
    // The edges cut the picture into pieces that are the same all through.
    let edges = |all: &mut dyn Iterator<Item = i32>, end: i32| {
        let mut edges: Vec<i32> = all.chain([0, end]).collect();
        edges.sort_unstable();
        edges.dedup();
        edges
    };
    let across = edges(
        &mut areas.iter().flat_map(|(a, _)| [a.x, a.x + a.width]),
        width,
    );
    let down = edges(
        &mut areas.iter().flat_map(|(a, _)| [a.y, a.y + a.height]),
        height,
    );
    for rows in down.windows(2) {
        for columns in across.windows(2) {
            let top = areas
                .iter()
                .find(|(area, _)| area.contains(columns[0], rows[0]));
            if top.map_or(everything, |(_, shown)| *shown) {
                continue;
            }
            for y in rows[0]..rows[1] {
                let from = ((y * width + columns[0]) * 4) as usize;
                let to = ((y * width + columns[1]) * 4) as usize;
                for pixel in picture.pixels[from..to].as_chunks_mut::<4>().0 {
                    *pixel = COVER;
                }
            }
        }
    }
}

fn nothing(monitor: &Monitor, why: impl Into<String>) -> View {
    let (width, height) = (monitor.area.width, monitor.area.height);
    View {
        picture: Picture {
            width,
            height,
            pixels: COVER.repeat((width * height) as usize),
            covered: Vec::new(),
        },
        hidden: Some(why.into()),
        plan: Plan(Vec::new()),
    }
}

/// A picture of what may be seen on a monitor. The same windows must be there
/// before and after it was taken.
pub fn see(
    system: &dyn System,
    eyes: &Eyes,
    monitor: &Monitor,
    front: Option<&Front>,
    everything: bool,
) -> Result<View, String> {
    see_as(system, eyes, monitor, front, everything, None)
}

/// The same of all that is not private, no longer than `longest`: for the
/// user's own phone.
pub fn see_small(
    system: &dyn System,
    eyes: &Eyes,
    monitor: &Monitor,
    front: Option<&Front>,
    longest: u32,
) -> Result<View, String> {
    see_as(system, eyes, monitor, front, true, Some(longest))
}

/// Which windows there are now, for a hand that is not at this computer.
pub fn windows_now(
    system: &dyn System,
    eyes: &Eyes,
    front: Option<&Front>,
) -> Result<Plan, String> {
    plan(system, eyes, front, true)
}

fn see_as(
    system: &dyn System,
    eyes: &Eyes,
    monitor: &Monitor,
    front: Option<&Front>,
    everything: bool,
    longest: Option<u32>,
) -> Result<View, String> {
    for turn in 0..TRIES {
        if turn > 0 {
            system.sleep(BETWEEN);
        }
        let before = match plan(system, eyes, front, everything) {
            Ok(plan) => plan,
            // A window may just have opened or closed.
            Err(why) if why == UNSURE && turn + 1 < TRIES => continue,
            Err(why) => return Ok(nothing(monitor, why)),
        };
        let shown: Vec<String> = before
            .0
            .iter()
            .filter(|(_, area, shown)| *shown && touch(*area, monitor.area))
            .map(|(id, ..)| id.clone())
            .collect();
        if shown.is_empty() && !everything {
            return Ok(nothing(monitor, NOT_HERE));
        }
        // Where the system can leave the others out, they never are in it.
        let only = (!everything)
            .then(|| system.capture_only(monitor, &shown))
            .flatten();
        let mut picture = match only {
            Some(picture) => picture?,
            None => match longest {
                Some(longest) => match system.capture_small(monitor, longest) {
                    Some(picture) => picture?,
                    None => jpeg::resize(&system.capture(monitor)?, longest),
                },
                None => system.capture(monitor)?,
            },
        };
        if plan(system, eyes, front, everything).is_ok_and(|after| after == before) {
            paint(&mut picture, monitor, &before, everything);
            return Ok(View {
                picture,
                hidden: None,
                plan: before,
            });
        }
    }
    Ok(nothing(monitor, UNSURE))
}

/// Whether the user allows the whole screen for this request, in their words.
pub fn asks_for_everything(request: &str) -> bool {
    const WORDS: [&str; 9] = [
        "you may see everything",
        "you can see everything",
        "see everything on my screen",
        "look at everything",
        "look at the whole screen",
        "look at my whole screen",
        "see the whole screen",
        "পুরো স্ক্রিন দেখ",
        "সব দেখতে পার",
    ];
    let request = request.to_lowercase();
    WORDS.iter().any(|words| request.contains(words))
}

#[cfg(test)]
mod tests;
