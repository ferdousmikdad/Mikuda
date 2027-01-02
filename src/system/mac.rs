//! Mac. Inside Mikuda everything is in real pixels; macOS counts in points,
//! so places are turned into points only at the last moment.

mod allowed;
mod app_window;
mod apps;
mod bangla_voice;
mod browser;
mod decode;
mod devices;
mod disks;
mod files;
mod hear;
mod input;
mod keychain;
mod level;
mod library;
mod names;
mod room;
mod screen;
mod seal;
mod sign_in;
mod song;
mod sound;
mod speaker;
mod stage;
mod talk_key;
mod together;
mod watch;
mod you;

use std::{
    path::PathBuf,
    process::{Child, Command},
    sync::{
        Arc, Mutex, MutexGuard,
        atomic::{AtomicBool, Ordering},
        mpsc::{Sender, SyncSender},
    },
    time::{Duration, Instant},
};

use super::{
    Abilities, AskBox, Caught, CloseAsked, Files, Front, Launch, LocalEngine, Media, OpenWindow,
    Playing, Shell, Speaker, Stage, System, Thing, Touch, WindowAction, saw::Saw, single_file,
};
use crate::{
    guard::Inbox,
    input::Input,
    screen::{Monitor, Picture, Rect},
    settings,
    voice::settings::TalkKey,
};

/// Our private mark on everything we send: "MKDA".
const MARK: i64 = 0x4D4B_4441;

/// The check of the user's hands runs now, so it may move the mouse.
static CHECKING: AtomicBool = AtomicBool::new(false);
/// What macOS allows, asked at most once a second: it is asked for often.
static KNOWN: Mutex<Option<(Instant, Abilities)>> = Mutex::new(None);

fn known() -> MutexGuard<'static, Option<(Instant, Abilities)>> {
    KNOWN.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct Mac;

/// The address in the home network. Nothing is sent to find it.
fn own_address() -> Option<std::net::IpAddr> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    // Only asks which way it would go.
    socket.connect("192.0.2.1:9").ok()?;
    let own = socket.local_addr().ok()?.ip();
    matches!(own, std::net::IpAddr::V4(own) if own.is_private()).then_some(own)
}

impl System for Mac {
    fn guarded_folders(&self) -> Vec<PathBuf> {
        let mut all: Vec<PathBuf> = [
            "/System",
            "/Library",
            "/Applications",
            "/usr",
            "/bin",
            "/sbin",
            "/etc",
            "/private",
            "/var",
            "/opt",
        ]
        .iter()
        .map(PathBuf::from)
        .collect();
        all.extend(std::env::home_dir().map(|home| home.join("Library")));
        all
    }

    fn update_file(&self) -> Option<&'static str> {
        Some("Mikuda.dmg")
    }
    fn name(&self) -> &'static str {
        "Mac"
    }

    /// "No" until the check in the setup has shown, on this Mac, that the
    /// user's hand stops Mikuda. See `control_check`.
    fn abilities(&self) -> Abilities {
        const FRESH: Duration = Duration::from_secs(1);
        let mut known = known();
        let mut can = match *known {
            Some((at, can)) if at.elapsed() < FRESH => can,
            _ => {
                let on = CHECKING.load(Ordering::Relaxed) || self.control_checked() == Some(true);
                let can = Abilities {
                    see: on && allowed::screen(),
                    control: on && allowed::control(),
                    watch_user: on && allowed::input(),
                    // Background needs no screen, but Stop by the keys must work.
                    browse: on && allowed::input(),
                };
                *known = Some((Instant::now(), can));
                can
            }
        };
        // The watcher must have known a real hand as one since Mikuda started.
        can.watch_user &= watch::hand_seen();
        can
    }

    fn now(&self) -> Duration {
        static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        START.get_or_init(Instant::now).elapsed()
    }

    fn sleep(&self, time: Duration) {
        std::thread::sleep(time);
    }

    fn monitors(&self) -> Result<Vec<Monitor>, String> {
        screen::monitors()
    }

    fn capture(&self, monitor: &Monitor) -> Result<Picture, String> {
        screen::capture(monitor)
    }

    fn capture_only(
        &self,
        monitor: &Monitor,
        windows: &[String],
    ) -> Option<Result<Picture, String>> {
        Some(screen::capture_only(monitor, windows))
    }

    fn capture_small(&self, monitor: &Monitor, longest: u32) -> Option<Result<Picture, String>> {
        Some(screen::capture_small(monitor, longest))
    }

    fn near_address(&self) -> Option<std::net::IpAddr> {
        own_address()
    }

    fn can_ask_you(&self) -> bool {
        true
    }

    fn is_it_you(&self, why: &str) -> Result<(), String> {
        you::is_it_you(why)
    }

    fn layers(&self) -> Option<Vec<crate::sight::Layer>> {
        screen::layers()
    }

    /// The window itself says it, which is much quicker than its list.
    fn page(&self, window: &Front) -> Option<String> {
        names::page(window).or_else(|| {
            self.things(window)?
                .into_iter()
                .filter(|thing| thing.kind == "field")
                .find_map(|thing| thing.address)
        })
    }

    fn own_title(&self, id: &str) -> Option<String> {
        names::own_title(id)
    }

    fn ready_screen(&self) {
        screen::get_ready();
    }

    fn hidden_browser(&self) -> Option<PathBuf> {
        [
            "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
            "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
            "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
        ]
        .into_iter()
        .map(PathBuf::from)
        .find(|file| file.is_file())
    }

    /// Through `open`, so macOS starts the app itself, with its permissions.
    fn start_again(&self) -> bool {
        let Some(app) = std::env::current_exe().ok().and_then(|file| {
            file.ancestors()
                .find(|folder| folder.extension().is_some_and(|kind| kind == "app"))
                .map(std::path::Path::to_path_buf)
        }) else {
            return false;
        };
        std::process::Command::new("/usr/bin/open")
            .arg("-n")
            .arg(app)
            .args(["--args", "app", "--again"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .is_ok()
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
        watch::start(inbox)
    }

    fn watching(&self) -> bool {
        watch::alive()
    }

    fn hands_down(&self) -> bool {
        input::anything_down()
    }

    fn touches(&self) -> Vec<Touch> {
        watch::touches()
    }

    fn name_at(&self, x: i32, y: i32) -> Option<String> {
        names::name_at(x, y)
    }

    fn area_at(&self, x: i32, y: i32) -> Option<Rect> {
        names::area_at(x, y)
    }

    fn can_point(&self) -> bool {
        true
    }

    fn point_key(&self) -> Option<(super::point_key::Pointing, bool)> {
        let mut hold = super::point_key::hold();
        // A letting go that was not seen, as while a password is typed.
        if !watch::pointing_key_down() {
            hold.up(self.now());
        }
        Some(hold.read(self.now()))
    }

    fn watch_tab(&self, when: Option<(Duration, Duration)>) -> bool {
        watch::watch_tab(when)
    }

    fn free_area(&self, monitor: &Monitor) -> Rect {
        screen::free_area(monitor)
    }

    /// From the very top: the middle of the menu bar is nearly always empty.
    fn notch_area(&self, monitor: &Monitor) -> Rect {
        let free = screen::free_area(monitor);
        Rect {
            y: monitor.area.y,
            height: free.y + free.height - monitor.area.y,
            ..free
        }
    }

    fn notch(&self, monitor: &Monitor) -> Option<Rect> {
        screen::notch(monitor)
    }

    fn animations(&self) -> bool {
        !objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldReduceMotion()
    }

    fn files(&self) -> Option<&dyn Files> {
        Some(&files::Finder)
    }

    /// Outside disks and network shares are under /Volumes.
    fn recycle_bin_here(&self, file: &std::path::Path) -> bool {
        file.is_absolute() && !file.starts_with("/Volumes")
    }

    fn knows_voices(&self) -> bool {
        true
    }

    fn who_process(&self, folder: &std::path::Path) -> Result<(), String> {
        let library = library::Library::load(folder)?;
        super::who_process::serve(folder, &|name| library.find(name))
    }

    fn ear_process(
        &self,
        library: &std::path::Path,
        model: &std::path::Path,
    ) -> Result<(), String> {
        let library = library::Library::load(library)?;
        super::ear_process::serve(model, &|name| library.find(name))
    }

    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        seal::seal(plain)
    }

    fn unseal(&self, sealed: &[u8]) -> Result<Vec<u8>, String> {
        seal::unseal(sealed)
    }

    fn starts_with_system(&self) -> Option<bool> {
        Some(sign_in::starts())
    }

    fn start_with_system(&self, on: bool) -> Result<(), String> {
        sign_in::start(on)
    }

    fn show_running(&self) -> bool {
        app_window::show_running()
    }

    fn add_browser_helper(&self, name: &str, file: &std::path::Path) -> Result<(), String> {
        browser::add_helper(name, file)
    }

    fn start_browser(&self) -> Result<(), String> {
        browser::start()
    }

    fn watch_me(&self, out: Option<SyncSender<Saw>>) -> bool {
        watch::watch_me(out)
    }

    fn menus(&self, window: &Front, _stop: &dyn Fn() -> bool) -> Option<Vec<super::Command>> {
        names::menus(window)
    }

    fn text_box(&self, window: &Front) -> Option<super::TextBox> {
        names::text_box(window)
    }

    fn things(&self, window: &Front) -> Option<Vec<Thing>> {
        names::in_window(window)
    }

    fn windows(&self) -> Vec<OpenWindow> {
        // Mikuda's own window is never listed, so the first one is the window
        // the user had before it.
        // Those on other screens come last.
        let ours = app_window::ours().map(|(pid, _)| pid);
        let here = screen::listed().into_iter().map(|window| (false, window));
        let there = screen::elsewhere().into_iter().map(|window| (true, window));
        here.chain(there)
            .filter(|(_, window)| !window.title.is_empty() && Some(window.pid) != ours)
            .enumerate()
            .map(|(at, (elsewhere, window))| OpenWindow {
                front: at == 0 && !elsewhere,
                elsewhere,
                id: window.number.to_string(),
                title: window.title,
                app: window.app,
                minimized: false,
            })
            .collect()
    }

    fn window(&self, action: WindowAction, id: &str) -> bool {
        names::act(action, id)
    }

    /// macOS's own shortcuts, the same as a swipe with three fingers.
    fn screen_keys(&self, next: bool) -> Option<&'static str> {
        Some(if next { "ctrl+right" } else { "ctrl+left" })
    }

    fn open(&self, launch: &Launch) -> Result<(), String> {
        apps::open(launch)
    }

    fn open_photoshop(&self, script: &std::path::Path) -> Result<(), String> {
        apps::open_photoshop(script)
    }

    fn photoshop_asks(&self) -> Option<Vec<AskBox>> {
        names::asks(apps::photoshop_pid())
    }

    fn answer_photoshop(&self, asked: &AskBox, button: &str) {
        if let Some(pid) = apps::photoshop_pid() {
            names::answer(pid, asked.clone(), button.into());
        }
    }

    fn apps(&self) -> Vec<(String, Launch)> {
        apps::list()
    }

    fn is_ours(&self, front: &Front) -> bool {
        app_window::ours().is_some_and(|(pid, _)| {
            screen::listed()
                .iter()
                .any(|window| window.pid == pid && window.number.to_string() == front.id)
        })
    }

    fn text_app(&self) -> &'static str {
        "TextEdit"
    }

    fn keep_with_us(&self, child: &Child) {
        together::keep(child);
    }

    fn microphones(&self) -> Vec<(String, String)> {
        devices::microphones()
    }

    fn microphone(&self, device: Option<&str>, out: SyncSender<Caught>) -> Option<Box<dyn Send>> {
        Some(sound::microphone(device, out))
    }

    fn others_playing(&self) -> bool {
        devices::others_playing()
    }

    fn copied_picture(&self) -> Option<Vec<u8>> {
        stage::copied_picture()
    }

    fn now_playing(&self, cover: bool) -> Option<Playing> {
        song::now_playing(cover)
    }

    fn media(&self, key: Media) -> bool {
        song::press(key)
    }

    fn volume(&self, to: crate::system::Volume) -> Option<u8> {
        level::volume(to)
    }

    fn battery(&self) -> Option<(u8, bool)> {
        level::battery()
    }

    fn missing(&self) -> Option<String> {
        // After an update macOS can show a switch as on and still mean the
        // older Mikuda.
        let page = |name: &str| {
            Some(format!(
                "macOS must allow it first. In System Settings, Privacy & Security, {name}: \
                 turn Mikuda on. If it is on already, remove it with the minus and add it again \
                 with the plus. Then quit me and open me again."
            ))
        };
        if !allowed::screen() {
            page("Screen & System Audio Recording")
        } else if !allowed::control() {
            page("Accessibility")
        } else if !allowed::input() {
            page("Input Monitoring")
        } else if self.control_checked() != Some(true) {
            Some("First do the short test in my setup: Settings, First setup, Run it again.".into())
        } else if !watch::hand_seen() {
            Some("Move your mouse a little, then ask me again.".into())
        } else {
            None
        }
    }

    fn can_hear_playing(&self) -> bool {
        true
    }

    fn hear_playing(&self, out: SyncSender<Caught>) -> Option<Box<dyn Send>> {
        Some(hear::playing(out))
    }

    fn search_folders(&self) -> Vec<PathBuf> {
        disks::folders()
    }

    /// The file of the window in front. macOS keeps no list that a program
    /// may read, but the app itself says which file it has open.
    fn recent_files(&self) -> Vec<PathBuf> {
        names::open_file().into_iter().collect()
    }

    fn video_tool(&self) -> Option<&'static str> {
        Some("yt-dlp_macos")
    }

    fn ai_build(&self) -> Option<crate::brain::get::Build> {
        Some(if cfg!(target_arch = "aarch64") {
            crate::brain::get::Build {
                claude: "darwin-arm64",
                codex: "aarch64-apple-darwin",
            }
        } else {
            crate::brain::get::Build {
                claude: "darwin-x64",
                codex: "x86_64-apple-darwin",
            }
        })
    }

    fn signed_by(&self, file: &std::path::Path, maker: &str) -> Result<(), String> {
        let rule = format!("=anchor apple generic and certificate leaf[subject.OU] = \"{maker}\"");
        let right = std::process::Command::new("/usr/bin/codesign")
            .args(["--verify", "--strict", "-R", &rule])
            .arg(file)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
        right
            .then_some(())
            .ok_or("Its maker's signature is not right, so I do not use it.".into())
    }

    fn make_runnable(&self, file: &std::path::Path) -> Result<(), String> {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755))
            .map_err(|_| "macOS did not let me make it a program.".into())
    }

    fn decode_sound(
        &self,
        file: &std::path::Path,
        stop: &dyn Fn() -> bool,
    ) -> Result<(Vec<f32>, u32), String> {
        decode::decode(file, stop)
    }

    fn speaker(&self) -> Option<Arc<dyn Speaker>> {
        Some(speaker::speaker())
    }

    fn say_bangla(&self, sentence: &str) -> Option<Vec<f32>> {
        bangla_voice::say(sentence)
    }

    fn speaks(&self) -> bool {
        true
    }

    fn voice_library(&self) -> &'static str {
        crate::voice::MAC_LIBRARY
    }

    fn voice_process(&self, folder: &std::path::Path) -> Result<(), String> {
        let library = library::Library::load(folder)?;
        super::voice_process::serve(folder, self.quick_cores(), &|name| library.find(name))
    }

    fn unpack(
        &self,
        archive: &std::path::Path,
        names: &[String],
        into: &std::path::Path,
    ) -> Result<(), String> {
        library::unpack(archive, names, into)
    }

    fn sound_devices(&self) -> (bool, bool) {
        sound::devices()
    }

    fn talk_key(&self, key: TalkKey, out: Sender<bool>) -> Result<(), String> {
        talk_key::watch(key, out)
    }

    /// Ctrl+Space changes the keyboard's language on a Mac.
    fn usual_talk_key(&self) -> &'static str {
        "alt+space"
    }

    /// In the app, beside Mikuda itself. Else the one `installer/mac/whisper.sh`
    /// built, put into Mikuda's folder by hand.
    fn ears(&self) -> Option<PathBuf> {
        const NAME: &str = "whisper-server";
        std::env::current_exe()
            .ok()
            .map(|us| us.with_file_name(NAME))
            .filter(|file| file.is_file())
            .or_else(|| Some(self.big_folder()?.join("whisper").join(NAME)))
    }

    /// Apple chips also have slow cores. With those in the same job the quick
    /// ones wait for them, and a sentence took 9 s instead of 0.6 s.
    fn quick_cores(&self) -> usize {
        sound::quick_cores().unwrap_or(4)
    }

    fn settings_in_front(&self) -> Option<Rect> {
        allowed::settings_are_in_front()
            .then(screen::front)?
            .map(|front| front.area)
    }

    fn microphone_allowed(&self) -> Option<bool> {
        Some(sound::permission() == sound::Permission::Yes)
    }

    fn open_microphone_settings(&self) -> Result<(), String> {
        // Until macOS has asked, Mikuda is not in the list there.
        if sound::permission() == sound::Permission::NotAsked {
            sound::ask();
            return Ok(());
        }
        // No shell: a fixed address given to `open`.
        let opened = Command::new("/usr/bin/open")
            .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Microphone")
            .status();
        match opened {
            Ok(status) if status.success() => Ok(()),
            _ => Err("I could not open the microphone settings.".into()),
        }
    }

    fn input_allowed(&self) -> Option<bool> {
        Some(allowed::input())
    }

    fn open_input_settings(&self) -> Result<(), String> {
        allowed::open_input()
    }

    fn screen_allowed(&self) -> Option<bool> {
        Some(allowed::screen())
    }

    fn open_screen_settings(&self) -> Result<(), String> {
        allowed::open_screen()
    }

    fn control_allowed(&self) -> Option<bool> {
        Some(allowed::control())
    }

    fn open_control_settings(&self) -> Result<(), String> {
        allowed::open_control()
    }

    fn control_checked(&self) -> Option<bool> {
        Some(settings::get(self, "control_checked").as_deref() == Some("true"))
    }

    fn checking_control(&self, on: bool) {
        CHECKING.store(on, Ordering::Relaxed);
        *known() = None;
    }

    fn stage(&self, hidden: bool) -> Result<Box<dyn Stage>, String> {
        stage::make(hidden)
    }

    fn copy(&self, text: &str) -> Result<(), String> {
        stage::copy(text)
    }

    fn data_folder(&self) -> Option<PathBuf> {
        Some(std::env::home_dir()?.join("Library/Application Support/Mikuda"))
    }

    fn big_folder(&self) -> Option<PathBuf> {
        self.data_folder()
    }

    fn secret(&self, name: &str) -> Option<String> {
        keychain::secret(name)
    }

    fn keep_secret(&self, name: &str, value: Option<&str>) -> Result<(), String> {
        keychain::keep_secret(name, value)
    }

    /// An app opened from Finder knows only the system's own folders, not
    /// where Homebrew, npm and the like put programs such as Codex.
    fn find_programs(&self) {
        let Some(home) = std::env::home_dir() else {
            return;
        };
        let mut folders: Vec<PathBuf> = std::env::var_os("PATH")
            .map(|path| std::env::split_paths(&path).collect())
            .unwrap_or_default();
        let mut usual = vec![
            home.join(".local/bin"),
            "/opt/homebrew/bin".into(),
            "/usr/local/bin".into(),
            home.join(".npm-global/bin"),
            home.join(".bun/bin"),
            home.join(".volta/bin"),
            home.join(".cargo/bin"),
        ];
        if let Ok(versions) = std::fs::read_dir(home.join(".nvm/versions/node")) {
            usual.extend(versions.flatten().map(|one| one.path().join("bin")));
        }
        for folder in usual {
            if folder.is_dir() && !folders.contains(&folder) {
                folders.push(folder);
            }
        }
        if let Ok(path) = std::env::join_paths(folders) {
            // SAFETY: called first in `main`, before any other thread.
            unsafe { std::env::set_var("PATH", path) };
        }
    }

    fn local_engine(&self) -> Option<LocalEngine> {
        cfg!(target_arch = "aarch64").then_some(LocalEngine::MacMetal)
    }

    fn memory(&self) -> Option<u64> {
        Some(room::memory())
    }

    fn free_space(&self, folder: &std::path::Path) -> Option<u64> {
        room::free_space(folder)
    }

    fn only_one(&self, close: bool) -> Option<CloseAsked> {
        single_file::claim_in(&self.data_folder()?, close)
    }

    fn local_time(&self) -> Option<u32> {
        let offset = objc2_foundation::NSTimeZone::localTimeZone().secondsFromGMT();
        let here = i64::try_from(self.calendar()).ok()? + i64::try_from(offset).ok()?;
        u32::try_from(here.rem_euclid(86_400)).ok()
    }

    fn beep(&self) {
        objc2_app_kit::NSBeep();
    }

    fn font(&self) -> Option<&'static str> {
        Some("Helvetica Neue")
    }

    fn app_window(
        &self,
        first: &str,
        _quick: &str,
        _shell: std::sync::mpsc::Sender<Shell>,
    ) -> Result<bool, String> {
        app_window::open(first)
    }

    fn opened_as_app(&self) -> bool {
        std::env::current_exe()
            .is_ok_and(|file| file.to_string_lossy().contains(".app/Contents/MacOS/"))
    }

    fn main_key(&self) -> &'static str {
        "cmd"
    }
}
