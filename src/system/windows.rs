//! Windows. Everything works in real pixels.

mod app_window;
mod bin;
mod browser;
mod decode;
mod files;
mod input;
mod job;
mod level;
mod library;
mod media;
mod menus;
mod names;
mod native_window;
mod open;
mod open_windows;
mod recent;
mod room;
mod screen;
mod seal;
mod setup;
mod single;
mod sound;
mod stage;
mod talk_key;
mod things;
mod unpack;
mod watch;
mod you;

use std::{
    env,
    path::{Path, PathBuf},
    process::Child,
    sync::{
        Arc, OnceLock,
        mpsc::{Sender, SyncSender},
    },
    time::{Duration, Instant},
};

use windows_sys::Win32::UI::{
    HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
    WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW},
};

use super::{
    Abilities, Caught, CloseAsked, Files, Front, Launch, LocalEngine, OpenWindow, Shell, Shown,
    Speaker, Stage, System, Thing, Touch, WindowAction,
};
use crate::{
    guard::Inbox,
    input::Input,
    screen::{Monitor, Picture, Rect},
    voice::settings::TalkKey,
};

/// Our private mark on everything we send: "MKDA".
const MARK: usize = 0x4D4B_4441;

/// Turn on real pixels for the thread that is about to need them.
fn real_pixels() {
    // SAFETY: changes only the calling thread.
    unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub struct Windows;

impl System for Windows {
    fn update_file(&self) -> Option<&'static str> {
        Some("Mikuda-Setup.exe")
    }
    fn name(&self) -> &'static str {
        "Windows"
    }

    /// Tried on the user's real computer on 2026-12-18 (live tests 3 to 9):
    /// watching, pictures, typing, taking over, Esc twice and Confirm.
    fn abilities(&self) -> Abilities {
        Abilities {
            see: true,
            control: true,
            watch_user: true,
            browse: true,
        }
    }

    fn now(&self) -> Duration {
        static START: OnceLock<Instant> = OnceLock::new();
        START.get_or_init(Instant::now).elapsed()
    }

    fn sleep(&self, time: Duration) {
        std::thread::sleep(time);
    }

    fn monitors(&self) -> Result<Vec<Monitor>, String> {
        screen::monitors()
    }

    fn hidden_browser(&self) -> Option<std::path::PathBuf> {
        let roots = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"]
            .into_iter()
            .filter_map(std::env::var_os)
            .map(std::path::PathBuf::from);
        roots
            .flat_map(|root| {
                [
                    root.join("Google\\Chrome\\Application\\chrome.exe"),
                    root.join("Microsoft\\Edge\\Application\\msedge.exe"),
                ]
            })
            .find(|file| file.is_file())
    }

    fn start_again(&self) -> bool {
        use std::os::windows::process::CommandExt;
        /// No console window, and not ended with this one.
        const QUIET: u32 = 0x0800_0000 | 0x0000_0200;
        std::env::current_exe().is_ok_and(|me| {
            std::process::Command::new(me)
                .args(["app", "--again"])
                .creation_flags(QUIET)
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
        // Asked often, so leaving the Desktop is known before Mikuda's own
        // window comes in front.
        open_windows::note_front();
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

    fn watch_tab(&self, when: Option<(Duration, Duration)>) -> bool {
        watch::watch_tab(when)
    }

    fn watch_me(&self, out: Option<SyncSender<super::saw::Saw>>) -> bool {
        watch::watch_me(out)
    }

    fn name_at(&self, x: i32, y: i32) -> Option<String> {
        names::at(x, y)
    }

    fn layers(&self) -> Option<Vec<crate::sight::Layer>> {
        Some(open_windows::layers())
    }

    fn windows(&self) -> Vec<OpenWindow> {
        open_windows::list()
    }

    fn window(&self, action: WindowAction, id: &str) -> bool {
        open_windows::act(action, id)
    }

    fn screen_keys(&self, next: bool) -> Option<&'static str> {
        Some(if next {
            "win+ctrl+right"
        } else {
            "win+ctrl+left"
        })
    }

    fn open(&self, launch: &Launch) -> Result<(), String> {
        open::open(launch)
    }

    fn open_photoshop(&self, script: &Path) -> Result<(), String> {
        open::open_photoshop(script)
    }

    fn stage(&self, hidden: bool) -> Result<Box<dyn Stage>, String> {
        stage::make(hidden)
    }

    fn touches(&self) -> Vec<Touch> {
        watch::touches()
    }

    fn free_area(&self, monitor: &Monitor) -> Rect {
        screen::free_area(monitor)
    }

    fn area_at(&self, x: i32, y: i32) -> Option<Rect> {
        names::area(x, y)
    }

    fn text_box(&self, _window: &Front) -> Option<super::TextBox> {
        names::text_box()
    }

    fn things(&self, window: &Front) -> Option<Vec<Thing>> {
        things::in_window(&window.id)
    }

    fn menus(&self, window: &Front, stop: &dyn Fn() -> bool) -> Option<Vec<super::Command>> {
        menus::read(window, stop)
    }

    fn font(&self) -> Option<&'static str> {
        Some("Segoe UI")
    }

    fn animations(&self) -> bool {
        let mut on: i32 = 1;
        // SAFETY: this question fills one owned whole number.
        unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) };
        on != 0
    }

    fn copy(&self, text: &str) -> Result<(), String> {
        stage::copy(text)
    }

    fn keep_with_us(&self, child: &Child) {
        job::add(child);
    }

    fn microphones(&self) -> Vec<(String, String)> {
        sound::microphones()
    }

    fn microphone(&self, device: Option<&str>, out: SyncSender<Caught>) -> Option<Box<dyn Send>> {
        Some(sound::microphone(device.map(str::to_string), out))
    }

    fn speaker(&self) -> Option<Arc<dyn Speaker>> {
        Some(sound::speaker())
    }

    fn others_playing(&self) -> bool {
        sound::others_playing()
    }

    fn now_playing(&self, cover: bool) -> Option<crate::system::Playing> {
        media::now_playing(cover)
    }

    fn media(&self, key: crate::system::Media) -> bool {
        media::press(key)
    }

    fn volume(&self, to: crate::system::Volume) -> Option<u8> {
        level::volume(to)
    }

    fn battery(&self) -> Option<(u8, bool)> {
        level::battery()
    }

    fn can_hear_playing(&self) -> bool {
        true
    }

    fn hear_playing(&self, out: SyncSender<Caught>) -> Option<Box<dyn Send>> {
        Some(sound::playing(out))
    }

    fn talk_key(&self, key: TalkKey, out: Sender<bool>) -> Result<(), String> {
        talk_key::watch(key, out)
    }

    fn voice_process(&self, folder: &Path) -> Result<(), String> {
        let library = library::Library::load(folder)?;
        super::voice_process::serve(folder, self.quick_cores(), &|name| {
            library
                .find(name)
                .map(|found| found as *const std::ffi::c_void)
        })
    }

    fn speaks(&self) -> bool {
        true
    }

    fn knows_voices(&self) -> bool {
        true
    }

    fn who_process(&self, folder: &Path) -> Result<(), String> {
        let library = library::Library::load(folder)?;
        super::who_process::serve(folder, &|name| {
            library
                .find(name)
                .map(|found| found as *const std::ffi::c_void)
        })
    }

    fn ear_process(&self, library: &Path, model: &Path) -> Result<(), String> {
        let library = library::Library::load(library)?;
        super::ear_process::serve(model, &|name| {
            library
                .find(name)
                .map(|found| found as *const std::ffi::c_void)
        })
    }

    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        seal::seal(plain)
    }

    fn unseal(&self, sealed: &[u8]) -> Result<Vec<u8>, String> {
        seal::unseal(sealed)
    }

    fn big_folder(&self) -> Option<PathBuf> {
        Some(PathBuf::from(env::var_os("LOCALAPPDATA")?).join("Mikuda"))
    }

    fn typed_with(&self, name: &str, value: &str, command: &str) -> String {
        format!("set {name}={value}\n    {command}")
    }

    fn ai_build(&self) -> Option<crate::brain::get::Build> {
        cfg!(target_arch = "x86_64").then_some(crate::brain::get::Build {
            claude: "win32-x64",
            codex: "x86_64-pc-windows-msvc.exe",
        })
    }

    fn local_engine(&self) -> Option<LocalEngine> {
        cfg!(target_arch = "x86_64").then_some(LocalEngine::WindowsVulkan)
    }

    fn memory(&self) -> Option<u64> {
        room::memory()
    }

    fn free_space(&self, folder: &Path) -> Option<u64> {
        room::free_space(folder)
    }

    fn unpack(&self, archive: &Path, names: &[String], into: &Path) -> Result<(), String> {
        unpack::unpack(archive, names, into)
    }

    fn data_folder(&self) -> Option<PathBuf> {
        Some(PathBuf::from(env::var_os("APPDATA")?).join("Mikuda"))
    }

    fn guarded_folders(&self) -> Vec<PathBuf> {
        [
            "SystemRoot",
            "windir",
            "ProgramFiles",
            "ProgramFiles(x86)",
            "ProgramW6432",
            "ProgramData",
            "APPDATA",
            "LOCALAPPDATA",
        ]
        .iter()
        .filter_map(env::var_os)
        .map(PathBuf::from)
        .collect()
    }

    fn apps(&self) -> Vec<(String, Launch)> {
        files::apps()
    }

    fn is_ours(&self, front: &Front) -> bool {
        front
            .id
            .parse::<usize>()
            .is_ok_and(|window| open_windows::ours(window as _))
    }

    fn files(&self) -> Option<&dyn Files> {
        Some(&files::Explorer)
    }

    fn recent_files(&self) -> Vec<PathBuf> {
        recent::files()
    }

    fn video_tool(&self) -> Option<&'static str> {
        Some("yt-dlp.exe")
    }

    fn decode_sound(
        &self,
        file: &Path,
        stop: &dyn Fn() -> bool,
    ) -> Result<(Vec<f32>, u32), String> {
        decode::decode(file, stop)
    }

    /// The user's own folder, and every other drive of this PC. The drive
    /// Windows is on is left out beside the user's folder.
    fn search_folders(&self) -> Vec<PathBuf> {
        use windows_sys::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
        const FIXED: u32 = 3;
        let mut folders: Vec<PathBuf> = env::var_os("USERPROFILE")
            .map(PathBuf::from)
            .into_iter()
            .collect();
        let system = env::var("SystemDrive")
            .unwrap_or_else(|_| "C:".into())
            .to_uppercase();
        // SAFETY: no arguments; a mask of the drives there are.
        let drives = unsafe { GetLogicalDrives() };
        for (number, letter) in ('A'..='Z').enumerate() {
            let drive = format!("{letter}:");
            if drives & (1 << number) == 0 || drive == system {
                continue;
            }
            let root: Vec<u16> = format!("{drive}\\").encode_utf16().chain(Some(0)).collect();
            // SAFETY: the name ends in a zero and lives through the call.
            if unsafe { GetDriveTypeW(root.as_ptr()) } == FIXED {
                folders.push(PathBuf::from(format!("{drive}\\")));
            }
        }
        folders
    }

    /// A drive of this PC: not a USB stick, a network drive or a CD.
    fn recycle_bin_here(&self, file: &std::path::Path) -> bool {
        use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
        const FIXED: u32 = 3;
        let std::path::Component::Prefix(prefix) = file
            .components()
            .next()
            .unwrap_or(std::path::Component::CurDir)
        else {
            return false;
        };
        // Only "C:" and the like: a network path has no Recycle Bin.
        if !matches!(
            prefix.kind(),
            std::path::Prefix::Disk(_) | std::path::Prefix::VerbatimDisk(_)
        ) {
            return false;
        }
        let root: Vec<u16> = format!("{}\\", prefix.as_os_str().to_string_lossy())
            .encode_utf16()
            .chain(Some(0))
            .collect();
        // SAFETY: the name ends in a zero and lives through the call.
        unsafe { GetDriveTypeW(root.as_ptr()) == FIXED }
    }

    fn local_time(&self) -> Option<u32> {
        let mut now = windows_sys::Win32::Foundation::SYSTEMTIME::default();
        // SAFETY: fills the structure passed to it.
        unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut now) };
        Some(u32::from(now.wHour) * 3600 + u32::from(now.wMinute) * 60 + u32::from(now.wSecond))
    }

    fn beep(&self) {
        use windows_sys::Win32::{
            System::Diagnostics::Debug::MessageBeep, UI::WindowsAndMessaging::MB_ICONASTERISK,
        };
        // SAFETY: a plain call.
        unsafe { MessageBeep(MB_ICONASTERISK) };
    }

    fn only_one(&self, close: bool) -> Option<CloseAsked> {
        single::claim(close)
    }

    fn show_running(&self) -> bool {
        native_window::show_running()
    }

    fn app_window(&self, first: &str, quick: &str, shell: Sender<Shell>) -> Result<bool, String> {
        app_window::open(first, quick, shell)
    }

    fn show_window(&self, which: Shown) {
        native_window::show(which);
    }

    fn sound_devices(&self) -> (bool, bool) {
        sound::devices()
    }

    fn can_ask_you(&self) -> bool {
        true
    }

    fn is_it_you(&self, why: &str) -> Result<(), String> {
        you::is_it_you(why)
    }

    fn secret(&self, name: &str) -> Option<String> {
        setup::secret(name)
    }

    fn keep_secret(&self, name: &str, value: Option<&str>) -> Result<(), String> {
        setup::keep_secret(name, value)
    }

    fn starts_with_system(&self) -> Option<bool> {
        Some(setup::starts_with_windows())
    }

    fn start_with_system(&self, on: bool) -> Result<(), String> {
        setup::start_with_windows(on)
    }

    fn microphone_allowed(&self) -> Option<bool> {
        setup::microphone_allowed()
    }

    fn open_microphone_settings(&self) -> Result<(), String> {
        setup::open_microphone_settings()
    }

    fn add_browser_helper(&self, name: &str, file: &Path) -> Result<(), String> {
        browser::add_helper(name, file)
    }

    fn start_browser(&self) -> Result<(), String> {
        browser::start()
    }
}
