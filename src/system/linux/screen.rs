//! Monitors, pictures of them, the windows, the front one and the pointer, on
//! X11. X11 already counts in pixels, so places need no change.

use x11rb::{
    connection::Connection,
    protocol::{
        randr::ConnectionExt as _,
        xproto::{
            AtomEnum, ClientMessageEvent, ConnectionExt as _, EventMask, ImageFormat, ImageOrder,
            MapState, Window, WindowClass,
        },
    },
};

use super::xorg::{self, Xorg};
use crate::{
    screen::{Monitor, Picture, Rect},
    sight::Layer,
    system::{Front, OpenWindow, WindowAction},
};

fn gone() -> String {
    "The X11 server did not answer.".into()
}

pub fn monitors() -> Result<Vec<Monitor>, String> {
    let x = xorg::get().ok_or("There is no X11 screen here.")?;
    let reply = x
        .conn
        .randr_get_monitors(x.root, true)
        .ok()
        .and_then(|cookie| cookie.reply().ok());
    let mut found: Vec<Monitor> = match reply {
        Some(reply) if !reply.monitors.is_empty() => reply
            .monitors
            .iter()
            .enumerate()
            .map(|(at, one)| {
                let name = x
                    .conn
                    .get_atom_name(one.name)
                    .ok()
                    .and_then(|cookie| cookie.reply().ok())
                    .map(|reply| String::from_utf8_lossy(&reply.name).into_owned())
                    .filter(|name| !name.is_empty())
                    .unwrap_or_else(|| format!("screen {}", at + 1));
                Monitor {
                    id: name,
                    area: Rect {
                        x: i32::from(one.x),
                        y: i32::from(one.y),
                        width: i32::from(one.width),
                        height: i32::from(one.height),
                    },
                    dpi: dpi(one.width, one.width_in_millimeters),
                }
            })
            .collect(),
        // No RandR: the whole screen as one.
        _ => {
            let screen = &x.conn.setup().roots[0];
            vec![Monitor {
                id: "screen".into(),
                area: Rect {
                    x: 0,
                    y: 0,
                    width: i32::from(screen.width_in_pixels),
                    height: i32::from(screen.height_in_pixels),
                },
                dpi: dpi(
                    screen.width_in_pixels,
                    u32::from(screen.width_in_millimeters),
                ),
            }]
        }
    };
    found.retain(|monitor| monitor.area.width > 0 && monitor.area.height > 0);
    found.sort_by_key(|monitor| (monitor.area.x, monitor.area.y));
    if found.is_empty() {
        return Err("X11 shows no screen.".into());
    }
    Ok(found)
}

/// From the size the screen says it has. Many say nothing true, so anything
/// strange is 96, which is 100%.
fn dpi(pixels: u16, millimetres: u32) -> u32 {
    if millimetres < 50 {
        return 96;
    }
    let dpi = (f64::from(pixels) * 25.4 / f64::from(millimetres)).round() as u32;
    if (72..=400).contains(&dpi) {
        // Screens are scaled in quarters.
        let quarters = ((f64::from(dpi) / 96.0) * 4.0).round().max(4.0);
        (quarters * 24.0) as u32
    } else {
        96
    }
}

pub fn capture(monitor: &Monitor) -> Result<Picture, String> {
    let x = xorg::get().ok_or("There is no X11 screen here.")?;
    let area = monitor.area;
    let reply = x
        .conn
        .get_image(
            ImageFormat::Z_PIXMAP,
            x.root,
            i16::try_from(area.x).map_err(|_| gone())?,
            i16::try_from(area.y).map_err(|_| gone())?,
            u16::try_from(area.width).map_err(|_| gone())?,
            u16::try_from(area.height).map_err(|_| gone())?,
            !0,
        )
        .map_err(|_| gone())?
        .reply()
        .map_err(|_| "X11 gave no picture of the screen.".to_string())?;
    let setup = x.conn.setup();
    let bits = setup
        .pixmap_formats
        .iter()
        .find(|format| format.depth == reply.depth)
        .map_or(0, |format| format.bits_per_pixel);
    to_picture(
        &reply.data,
        area.width,
        area.height,
        bits,
        setup.image_byte_order == ImageOrder::MSB_FIRST,
    )
}

/// X11's pixels to ours: blue, green, red and a full alpha.
fn to_picture(
    data: &[u8],
    width: i32,
    height: i32,
    bits: u8,
    msb: bool,
) -> Result<Picture, String> {
    if bits != 32 {
        return Err("This screen uses colours I cannot read yet.".into());
    }
    let count = usize::try_from(width * height).map_err(|_| gone())?;
    if data.len() < count * 4 {
        return Err("X11 gave a broken picture.".into());
    }
    let mut pixels = Vec::with_capacity(count * 4);
    for pixel in data.as_chunks::<4>().0.iter().take(count) {
        let [b, g, r] = if msb {
            [pixel[3], pixel[2], pixel[1]]
        } else {
            [pixel[0], pixel[1], pixel[2]]
        };
        pixels.extend_from_slice(&[b, g, r, 255]);
    }
    Ok(Picture {
        width,
        height,
        pixels,
        covered: Vec::new(),
    })
}

pub fn pointer() -> (i32, i32) {
    xorg::get()
        .and_then(|x| x.conn.query_pointer(x.root).ok()?.reply().ok())
        .map_or((0, 0), |reply| {
            (i32::from(reply.root_x), i32::from(reply.root_y))
        })
}

fn numbers(x: &Xorg, window: Window, name: u32) -> Vec<u32> {
    x.conn
        .get_property(false, window, name, AtomEnum::ANY, 0, 4096)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .and_then(|reply| reply.value32().map(Iterator::collect))
        .unwrap_or_default()
}

fn text(x: &Xorg, window: Window, name: u32) -> Option<String> {
    let reply = x
        .conn
        .get_property(false, window, name, AtomEnum::ANY, 0, 1024)
        .ok()?
        .reply()
        .ok()?;
    let text = String::from_utf8_lossy(&reply.value).trim().to_string();
    (!text.is_empty()).then_some(text)
}

fn title(x: &Xorg, window: Window) -> String {
    text(x, window, x.atoms._NET_WM_NAME)
        .or_else(|| text(x, window, AtomEnum::WM_NAME.into()))
        .unwrap_or_default()
}

/// The program's name, from its process, else from the window's class.
fn app(x: &Xorg, window: Window) -> String {
    let from_process = numbers(x, window, x.atoms._NET_WM_PID)
        .first()
        .and_then(|pid| std::fs::read_to_string(format!("/proc/{pid}/comm")).ok())
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty());
    from_process
        .or_else(|| {
            let class = text(x, window, AtomEnum::WM_CLASS.into())?;
            class.split('\0').nth(1).map(str::to_string)
        })
        .unwrap_or_default()
}

fn area(x: &Xorg, window: Window) -> Option<Rect> {
    let size = x.conn.get_geometry(window).ok()?.reply().ok()?;
    let place = x
        .conn
        .translate_coordinates(window, x.root, 0, 0)
        .ok()?
        .reply()
        .ok()?;
    Some(Rect {
        x: i32::from(place.dst_x),
        y: i32::from(place.dst_y),
        width: i32::from(size.width),
        height: i32::from(size.height),
    })
}

fn active(x: &Xorg) -> Option<Window> {
    numbers(x, x.root, x.atoms._NET_ACTIVE_WINDOW)
        .first()
        .copied()
        .filter(|window| *window != 0)
}

pub fn front() -> Option<Front> {
    let x = xorg::get()?;
    let window = active(x)?;
    Some(Front {
        id: window.to_string(),
        app: app(x, window),
        title: title(x, window),
        area: area(x, window)?,
        // X11 takes our input for every app, also those of other users.
        elevated: false,
    })
}

/// The windows with a button on the taskbar, front first.
fn listed(x: &Xorg) -> Vec<Window> {
    let skip = [
        x.atoms._NET_WM_WINDOW_TYPE_DOCK,
        x.atoms._NET_WM_WINDOW_TYPE_DESKTOP,
    ];
    let mut all = numbers(x, x.root, x.atoms._NET_CLIENT_LIST_STACKING);
    all.reverse();
    all.retain(|window| {
        !numbers(x, *window, x.atoms._NET_WM_WINDOW_TYPE)
            .iter()
            .any(|kind| skip.contains(kind))
    });
    all
}

/// The listed window inside a frame of the window manager.
fn inside(x: &Xorg, frame: Window, clients: &[Window], deep: usize) -> Option<Window> {
    if clients.contains(&frame) {
        return Some(frame);
    }
    if deep == 0 {
        return None;
    }
    let tree = x.conn.query_tree(frame).ok()?.reply().ok()?;
    tree.children
        .into_iter()
        .find_map(|child| inside(x, child, clients, deep - 1))
}

/// All that shows, front to back. `None` if X11 does not answer.
pub fn layers() -> Option<Vec<Layer>> {
    let x = xorg::get()?;
    let clients = numbers(x, x.root, x.atoms._NET_CLIENT_LIST_STACKING);
    let tree = x.conn.query_tree(x.root).ok()?.reply().ok()?;
    let mut found = Vec::new();
    // X11 lists the lowest first.
    for top in tree.children.into_iter().rev() {
        let Some(state) = x
            .conn
            .get_window_attributes(top)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
        else {
            continue;
        };
        if state.map_state != MapState::VIEWABLE || state.class == WindowClass::INPUT_ONLY {
            continue;
        }
        let Some(area) = area(x, top).filter(|area| area.width > 1 && area.height > 1) else {
            continue;
        };
        let client = inside(x, top, &clients, 3);
        let window = client.unwrap_or(top);
        let program = numbers(x, window, x.atoms._NET_WM_PID)
            .first()
            .copied()
            .unwrap_or_default();
        if program == std::process::id() {
            continue;
        }
        // The window manager says which window a box was opened from.
        let owner = numbers(x, window, AtomEnum::WM_TRANSIENT_FOR.into())
            .first()
            .copied()
            .filter(|owner| *owner != 0 && *owner != x.root);
        found.push(Layer {
            id: window.to_string(),
            program,
            app: app(x, window),
            title: title(x, window),
            area,
            // Without a program it cannot be told whose menu it is.
            part: client.is_none() && program != 0,
            owner: owner.map(|owner| owner.to_string()),
        });
    }
    Some(found)
}

pub fn windows() -> Vec<OpenWindow> {
    let Some(x) = xorg::get() else {
        return Vec::new();
    };
    let front = active(x);
    listed(x)
        .into_iter()
        .map(|window| OpenWindow {
            id: window.to_string(),
            title: title(x, window),
            app: app(x, window),
            minimized: numbers(x, window, x.atoms._NET_WM_STATE)
                .contains(&x.atoms._NET_WM_STATE_HIDDEN),
            front: Some(window) == front,
            elsewhere: false,
        })
        .filter(|window| !window.title.is_empty())
        .collect()
}

/// Asks the window manager, as a taskbar would. Only windows it lists.
pub fn act(action: WindowAction, id: &str) -> bool {
    let Some(x) = xorg::get() else {
        return false;
    };
    let Some(window) = id.parse::<Window>().ok().filter(|w| listed(x).contains(w)) else {
        return false;
    };
    // 2: we act for the user, as a taskbar does.
    let (kind, data) = match action {
        WindowAction::Show => (x.atoms._NET_ACTIVE_WINDOW, [2, 0, 0, 0, 0]),
        // 3: put away.
        WindowAction::Minimize => (x.atoms.WM_CHANGE_STATE, [3, 0, 0, 0, 0]),
        // 1: add.
        WindowAction::Maximize => (
            x.atoms._NET_WM_STATE,
            [
                1,
                x.atoms._NET_WM_STATE_MAXIMIZED_VERT,
                x.atoms._NET_WM_STATE_MAXIMIZED_HORZ,
                2,
                0,
            ],
        ),
        WindowAction::Close => (x.atoms._NET_CLOSE_WINDOW, [0, 2, 0, 0, 0]),
    };
    let message = ClientMessageEvent::new(32, window, kind, data);
    let sent = x
        .conn
        .send_event(
            false,
            x.root,
            EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY,
            message,
        )
        .is_ok();
    sent && x.conn.flush().is_ok()
}

/// The part of a monitor the panels leave free.
pub fn free_area(monitor: &Monitor) -> Rect {
    let Some(x) = xorg::get() else {
        return monitor.area;
    };
    match numbers(x, x.root, x.atoms._NET_WORKAREA).as_slice() {
        [left, top, width, height, ..] => {
            let work = Rect {
                x: *left as i32,
                y: *top as i32,
                width: *width as i32,
                height: *height as i32,
            };
            overlap(monitor.area, work).unwrap_or(monitor.area)
        }
        _ => monitor.area,
    }
}

fn overlap(a: Rect, b: Rect) -> Option<Rect> {
    let left = a.x.max(b.x);
    let top = a.y.max(b.y);
    let right = (a.x + a.width).min(b.x + b.width);
    let bottom = (a.y + a.height).min(b.y + b.height);
    (right > left && bottom > top).then_some(Rect {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_become_blue_green_red_with_full_alpha() {
        let lsb = [1, 2, 3, 0, 4, 5, 6, 0];
        let picture = to_picture(&lsb, 2, 1, 32, false).unwrap();
        assert_eq!(picture.pixels, vec![1, 2, 3, 255, 4, 5, 6, 255]);
        let msb = [0, 3, 2, 1];
        let picture = to_picture(&msb, 1, 1, 32, true).unwrap();
        assert_eq!(picture.pixels, vec![1, 2, 3, 255]);
    }

    #[test]
    fn a_short_or_strange_picture_is_refused() {
        assert!(to_picture(&[0; 4], 2, 1, 32, false).is_err());
        assert!(to_picture(&[0; 6], 2, 1, 24, false).is_err());
    }

    #[test]
    fn dots_per_inch_from_the_size_and_in_quarters() {
        // 1920 pixels on 510 mm: about 96.
        assert_eq!(dpi(1920, 510), 96);
        // 3840 on 600 mm: about 163, so 175%.
        assert_eq!(dpi(3840, 600), 168);
        // Nothing true said.
        assert_eq!(dpi(1920, 0), 96);
        assert_eq!(dpi(1920, 10_000), 96);
    }

    #[test]
    fn the_free_part_stays_inside_the_monitor() {
        let monitor = Rect {
            x: 1920,
            y: 0,
            width: 1920,
            height: 1080,
        };
        let work = Rect {
            x: 0,
            y: 32,
            width: 3840,
            height: 1048,
        };
        assert_eq!(
            overlap(monitor, work),
            Some(Rect {
                x: 1920,
                y: 32,
                width: 1920,
                height: 1048
            })
        );
    }
}
