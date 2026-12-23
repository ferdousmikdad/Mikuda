//! Linux. X11 first: there Mikuda can see, act and watch the user's hands.
//! On Wayland it can talk, but not see or act yet. See `docs/describe/linux.md`.

mod app_window;
mod desktop;
mod input;
mod screen;
mod watch;
mod xorg;

use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

use super::{
    Abilities, CloseAsked, Front, Launch, OpenWindow, Shell, System, WindowAction, single_file,
};
use crate::{
    guard::Inbox,
    input::Input,
    screen::{Monitor, Picture, Rect},
    settings,
};
use desktop::Desktop;

const NOT_BUILT: &str = "That is not built on Linux yet.";

/// The check of the user's hands runs now, so it may move the mouse.
static CHECKING: AtomicBool = AtomicBool::new(false);

pub struct Linux;

fn x11() -> bool {
    desktop::current() == Desktop::X11 && xorg::get().is_some()
}

impl System for Linux {
    fn guarded_folders(&self) -> Vec<PathBuf> {
        let mut all: Vec<PathBuf> = [
            "/usr", "/bin", "/sbin", "/lib", "/lib64", "/etc", "/boot", "/proc", "/sys", "/dev",
            "/var", "/opt", "/root", "/snap",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();
        if let Some(home) = std::env::home_dir() {
            all.extend([".config", ".local", ".ssh", ".gnupg"].map(|name| home.join(name)));
        }
        all
    }

    fn name(&self) -> &'static str {
        match desktop::current() {
            Desktop::X11 => "Linux (X11)",
            Desktop::Wayland => "Linux (Wayland)",
            Desktop::None => "Linux (no desktop)",
        }
    }

    /// Only on X11, and "no" until the check in the setup has shown, on this
    /// computer, that the user's hand stops Mikuda.
    fn abilities(&self) -> Abilities {
        if !x11() {
            return Abilities::NONE;
        }
        let on = CHECKING.load(Ordering::Relaxed) || self.control_checked() == Some(true);
        Abilities {
            see: on,
            control: on,
            // The watcher must have known a real hand as one since Mikuda started.
            watch_user: on && watch::hand_seen(),
            browse: false,
        }
    }

    fn now(&self) -> Duration {
        static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        START.get_or_init(Instant::now).elapsed()
    }

    fn sleep(&self, time: Duration) {
        std::thread::sleep(time);
    }

    fn monitors(&self) -> Result<Vec<Monitor>, String> {
        match desktop::current() {
            Desktop::X11 => screen::monitors(),
            Desktop::Wayland => Err(
                "This is a Wayland desktop. Mikuda can talk here, but cannot see the screen yet. \
                 Sign in with an X11 session (\"Ubuntu on Xorg\") to let it see and act."
                    .into(),
            ),
            Desktop::None => Err("There is no desktop here, so there is no screen.".into()),
        }
    }

    fn hidden_browser(&self) -> Option<std::path::PathBuf> {
        [
            "/usr/bin/google-chrome",
            "/usr/bin/chromium",
            "/usr/bin/chromium-browser",
            "/usr/bin/microsoft-edge",
        ]
        .into_iter()
        .map(std::path::PathBuf::from)
        .find(|file| file.is_file())
    }

    fn start_again(&self) -> bool {
        std::env::current_exe().is_ok_and(|me| {
            std::process::Command::new(me)
                .args(["app", "--again"])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
                .is_ok()
        })
    }

    fn capture(&self, monitor: &Monitor) -> Result<Picture, String> {
        screen::capture(monitor)
    }

    fn front(&self) -> Option<Front> {
        screen::front()
    }

    fn pointer(&self) -> (i32, i32) {
        screen::pointer()
    }

    fn send(&self, input: Input) -> Result<(), String> {
        input::send(input)
    }

    fn watch(&self, inbox: Inbox) -> Result<(), String> {
        if !x11() {
            return Err("I can see your hands only on an X11 desktop.".into());
        }
        watch::start(inbox)
    }

    fn watching(&self) -> bool {
        watch::alive()
    }

    fn hands_down(&self) -> bool {
        input::anything_down()
    }

    fn name_at(&self, _: i32, _: i32) -> Option<String> {
        None
    }

    fn free_area(&self, monitor: &Monitor) -> Rect {
        screen::free_area(monitor)
    }

    fn layers(&self) -> Option<Vec<crate::sight::Layer>> {
        screen::layers()
    }

    fn windows(&self) -> Vec<OpenWindow> {
        screen::windows()
    }

    fn window(&self, action: WindowAction, id: &str) -> bool {
        screen::act(action, id)
    }

    fn open(&self, launch: &Launch) -> Result<(), String> {
        launch.check()?;
        match launch {
            Launch::Website(address) => {
                if app_window::xdg_open(address) {
                    Ok(())
                } else {
                    Err("I could not open the browser.".into())
                }
            }
            Launch::App(_) | Launch::Entry(_) => Err(NOT_BUILT.into()),
        }
    }

    fn control_checked(&self) -> Option<bool> {
        x11().then(|| settings::get(self, "control_checked").as_deref() == Some("true"))
    }

    fn checking_control(&self, on: bool) {
        CHECKING.store(on, Ordering::Relaxed);
    }

    fn data_folder(&self) -> Option<PathBuf> {
        let base = std::env::var_os("XDG_DATA_HOME")
            .map(PathBuf::from)
            .filter(|folder| folder.is_absolute())
            .or_else(|| Some(std::env::home_dir()?.join(".local/share")))?;
        Some(base.join("Mikuda"))
    }

    fn big_folder(&self) -> Option<PathBuf> {
        self.data_folder()
    }

    fn only_one(&self, close: bool) -> Option<CloseAsked> {
        single_file::claim_in(&self.data_folder()?, close)
    }

    fn app_window(
        &self,
        first: &str,
        _quick: &str,
        _shell: std::sync::mpsc::Sender<Shell>,
    ) -> Result<bool, String> {
        app_window::open(first)
    }

    fn text_app(&self) -> &'static str {
        "gnome-text-editor"
    }
}

#[cfg(test)]
mod pretend_screen_tests {
    use std::{process::Command, thread::sleep, time::Duration};

    use super::*;
    use crate::{
        guard::{Event, Hand, Whose},
        input::Key,
    };

    fn hands(inbox: &Inbox) -> Vec<(Whose, Hand)> {
        inbox
            .take()
            .into_iter()
            .filter_map(|event| match event {
                Event::Hand { from, what, .. } => Some((from, what)),
                _ => None,
            })
            .collect()
    }

    /// Start `Xvfb :99` first, then run with `DISPLAY=:99 MIKUDA_XVFB=:99`
    /// and no `WAYLAND_DISPLAY`. It refuses any other screen.
    #[test]
    #[ignore = "uses a pretend X11 screen (Xvfb) and xdotool"]
    fn sees_acts_and_knows_whose_input_on_a_pretend_x11_screen() {
        let pretend = std::env::var("MIKUDA_XVFB").expect("MIKUDA_XVFB names the pretend screen");
        assert_eq!(
            std::env::var("DISPLAY").ok(),
            Some(pretend),
            "only on the pretend screen"
        );
        assert_eq!(desktop::current(), Desktop::X11);
        let linux = Linux;

        let monitors = linux.monitors().unwrap();
        assert_eq!(monitors.len(), 1);
        let picture = linux.capture(&monitors[0]).unwrap();
        assert_eq!(
            (picture.width, picture.height),
            (monitors[0].area.width, monitors[0].area.height)
        );

        let inbox = Inbox::default();
        linux.watch(inbox.clone()).unwrap();
        assert!(linux.watching());

        // Ours: the pointer goes there, and none of it is told as a hand.
        linux.send(Input::MoveTo(100, 120)).unwrap();
        linux.send(Input::KeyDown(Key::Esc)).unwrap();
        linux.send(Input::KeyUp(Key::Esc)).unwrap();
        sleep(Duration::from_millis(200));
        assert_eq!(linux.pointer(), (100, 120));
        assert!(linux.watching(), "our keys were seen");
        assert_eq!(hands(&inbox), Vec::new());

        // A letter the keyboard lacks is lent to a spare key and given back.
        linux.send(Input::Text('ক')).unwrap();
        let map = xorg::KeyMap::read(xorg::get().unwrap()).unwrap();
        assert_eq!(map.find(input::letter_symbol('ক')), None);

        // Another program's input is a program, never the user.
        sleep(Duration::from_millis(1200));
        let other = Command::new("xdotool")
            .args(["key", "Escape", "mousemove", "300", "300"])
            .status()
            .unwrap();
        assert!(other.success());
        sleep(Duration::from_millis(300));
        let seen = hands(&inbox);
        assert!(seen.contains(&(Whose::Program, Hand::EscDown)), "{seen:?}");
        assert!(seen.iter().all(|(from, _)| *from == Whose::Program));
        assert!(!linux.hands_down());

        // No real hand was ever seen, and the check was never done: never acts.
        assert!(!linux.abilities().may_act());
    }
}
