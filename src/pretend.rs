//! A desktop and a display that exist only in memory, for tests. Nothing here
//! touches the real mouse, keyboard, files or screen.

use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, mpsc},
    time::Duration,
};

use crate::{
    guard::{Asked, Display, Drawing, Event, Guard, Hand, Inbox, Press, Source, Ticket, Whose},
    input::Input,
    screen::{Monitor, Picture, Rect},
    sight::Layer,
    system::{
        Abilities, AskBox, Caught, Files, Front, Launch, OpenWindow, PIECE, Place, Speaker, System,
        TextBox, Thing, Touch, WindowAction, point_key::Pointing, saw::Saw,
    },
};

/// A folder of the test's own that may be shared with other devices, and its
/// path as the user would write it. On Windows the usual place for such
/// folders is in `AppData`, which is never shared.
pub fn room() -> (tempfile::TempDir, PathBuf) {
    let hidden = |path: &Path| {
        let mut parts = path.components();
        parts.any(|part| match part {
            std::path::Component::Normal(name) => {
                crate::cloud::files::inside::never(&name.to_string_lossy())
            }
            _ => false,
        })
    };
    let usual = fs::canonicalize(std::env::temp_dir()).unwrap();
    let place = if hidden(&crate::job::plain(usual.clone())) {
        // Beside the test program.
        std::env::current_exe().unwrap().parent().unwrap().into()
    } else {
        usual
    };
    let room = tempfile::Builder::new().prefix("bridge").tempdir_in(place);
    let room = room.unwrap();
    let path = crate::job::plain(fs::canonicalize(room.path()).unwrap());
    (room, path)
}

pub fn ms(time: u64) -> Duration {
    Duration::from_millis(time)
}

/// Something that happens during a test.
pub enum Happens {
    Hand(Whose, Hand),
    Click(Whose, Press),
    Lost,
    Resume(Source),
    Change(Change),
}

pub type Change = Box<dyn FnOnce(&mut World) + Send>;
pub type App = Box<dyn FnMut(&mut World, Input) + Send>;

pub fn user(hand: Hand) -> Happens {
    Happens::Hand(Whose::User, hand)
}

pub fn change(what: impl FnOnce(&mut World) + Send + 'static) -> Happens {
    Happens::Change(Box::new(what))
}

pub struct World {
    /// What Windows names in the front window, after the named places.
    pub things: Vec<Thing>,
    /// What the pointing key does, and whether Esc was pressed.
    pub point_key: (Pointing, bool),
    pub clock: Duration,
    pub monitors: Vec<Monitor>,
    pub shade: u8,
    /// Flat areas of one colour (red, green, blue) on the screen.
    pub paint: Vec<(Rect, [u8; 3])>,
    pub front: Option<Front>,
    /// All that shows, front to back. None: only the window in front, on all
    /// of its monitor.
    pub layers: Option<Vec<Layer>>,
    /// The system does not say which windows there are.
    pub no_layers: bool,
    /// Happens during the next capture.
    pub during_capture: Option<Change>,
    /// The page of the browser in front.
    pub page: Option<String>,
    /// What a window calls itself, where that says more.
    pub own_title: Option<String>,
    /// Where the phone can come straight to this computer.
    pub near: Option<std::net::IpAddr>,
    /// Whether the right password is typed, and how often it was asked.
    pub is_you: bool,
    pub asked_you: u32,
    pub pointer: (i32, i32),
    /// Every input, in order.
    pub sent: Vec<(Duration, Input)>,
    pub opened: Vec<Launch>,
    /// The scripts opened in Photoshop.
    pub scripts: Vec<PathBuf>,
    /// The boxes open in Photoshop, and the one that opens with a script.
    pub asks: Option<Vec<AskBox>>,
    pub asks_about_script: Option<AskBox>,
    /// The buttons pressed in them.
    pub answered: Vec<(AskBox, String)>,
    pub copied: Vec<String>,
    pub window_acts: Vec<(WindowAction, String)>,
    /// A window that is shown really comes to the front.
    pub comes_forward: bool,
    pub names: Vec<(Rect, String)>,
    /// Where "Watch me" gets the user's hands, while it runs.
    pub learner: Option<mpsc::SyncSender<Saw>>,
    /// The menus of the app in front. None where they cannot be read.
    pub menus: Option<Vec<crate::system::Command>>,
    pub watch_fails: bool,
    pub watching: bool,
    pub hands_down: bool,
    /// When Tab answers a question, as the guard last said.
    pub tab: Option<(Duration, Duration)>,
    /// Whether Tab can be watched here.
    pub no_tab: bool,
    pub capture_fails: bool,
    pub send_fails: Option<Box<dyn Fn(Input) -> bool + Send>>,
    /// What the app does when it gets an input.
    pub app: Option<App>,
    /// The next capture waits here until the sender is used or dropped.
    pub hang_capture: Option<mpsc::Receiver<()>>,
    /// Due at a time.
    later: Vec<(Duration, Happens)>,
    /// Due right after this many inputs were sent.
    after: Vec<(usize, Happens)>,
    inbox: Option<Inbox>,
    /// Clicks on Mikuda not read yet.
    pub touches: Vec<Touch>,
    /// Sleeping does not move the clock: the test does.
    pub frozen: bool,
    /// Sleeping takes real time too, for two sides that run at once.
    pub real: bool,
    /// The open microphone, and how often it was opened.
    pub microphone: Option<mpsc::SyncSender<Caught>>,
    pub opened_microphone: u32,
    /// The microphones there are, and the one last opened.
    pub microphones: Vec<(String, String)>,
    pub microphone_device: Option<String>,
    /// Deleted files can be taken back here. Off unless a test says so.
    pub bin_here: bool,
    /// Where settings and timers go. None means nowhere.
    pub folder: Option<PathBuf>,
    /// Whether Voice ID is built here. Its model is then in the folder too.
    pub knows_voices: bool,
    /// It speaks as a Mac does, without Voice ID.
    pub mac_voice: bool,
    /// Whisper's program, where it comes with Mikuda.
    pub ears: Option<PathBuf>,
    /// Unpack with the real system, into a temporary folder.
    pub real_unpack: bool,
    /// Which llama.cpp runs here, the memory, and the room on the disk.
    pub local_engine: Option<crate::system::LocalEngine>,
    pub memory: Option<u64>,
    pub free_space: Option<u64>,
    /// Seconds since 1970.
    pub calendar: u64,
    /// Seconds since midnight.
    pub local_time: u32,
    /// The computer's sound, and whether it is off.
    pub volume: (u8, bool),
    pub open: Vec<OpenWindow>,
    pub apps: Vec<(String, Launch)>,
    pub beeps: u32,
    /// Files, in a temporary folder of the test.
    pub drawer: Option<&'static Drawer>,
    /// What the system lists as used lately, newest first.
    pub recent: Vec<PathBuf>,
    /// Where finding files looks.
    pub search_folders: Vec<PathBuf>,
    pub ours: Vec<String>,
    pub abilities: Abilities,
    /// The pretend safe store for keys.
    pub secrets: Vec<(String, String)>,
    pub starts_with_system: bool,
    pub microphone_allowed: Option<bool>,
    /// Whether it may see the user's hands.
    pub input_allowed: Option<bool>,
    pub opened_microphone_settings: u32,
    /// Another app plays sound.
    pub others_playing: bool,
    /// The song it plays, as the system tells it.
    pub now_playing: Option<crate::system::Playing>,
    /// The player's buttons pressed.
    pub media_pressed: Vec<crate::system::Media>,
    /// What the PC plays, in pieces, given when it is heard.
    pub played: Vec<Vec<f32>>,
    /// How often the PC's sound was heard.
    pub heard_playing: u32,
    /// How often a request was said to be coming.
    pub screen_readied: u32,
    /// The control test runs.
    pub checking: bool,
    /// What Chrome was told about the add-on's helper.
    pub helpers: Vec<(String, PathBuf)>,
    pub browsers_started: u32,
    /// Where typed letters go.
    pub text_box: Option<TextBox>,
}

impl World {
    /// This window is in front now, on whichever screen it was.
    pub fn go(&mut self, id: &str) {
        for window in &mut self.open {
            window.front = window.id == id;
        }
        let now = self.open.iter_mut().find(|window| window.front);
        if let Some(now) = now {
            now.elsewhere = false;
            self.front = Some(front(id, &now.app));
        }
    }

    fn happen(&mut self, what: Happens) {
        let at = self.clock;
        let event = match what {
            Happens::Change(change) => return change(self),
            Happens::Hand(from, what) => Event::Hand { from, what, at },
            Happens::Click(from, press) => Event::Click { from, press, at },
            Happens::Lost => Event::Lost,
            Happens::Resume(source) => Event::Resume(source),
        };
        if let Some(inbox) = &self.inbox {
            inbox.push(event);
        }
    }

    fn due(&mut self) {
        while let Some(index) = (0..self.later.len())
            .filter(|i| self.later[*i].0 <= self.clock)
            .min_by_key(|i| self.later[*i].0)
        {
            let (_, what) = self.later.remove(index);
            self.happen(what);
        }
    }

    pub fn inputs(&self) -> Vec<Input> {
        self.sent.iter().map(|(_, input)| *input).collect()
    }
}

pub fn monitor(id: &str, x: i32, y: i32, width: i32, height: i32, dpi: u32) -> Monitor {
    Monitor {
        id: id.into(),
        area: Rect {
            x,
            y,
            width,
            height,
        },
        dpi,
    }
}

pub fn front(id: &str, app: &str) -> Front {
    Front {
        id: id.into(),
        app: app.into(),
        title: app.into(),
        area: Rect {
            x: 100,
            y: 100,
            width: 800,
            height: 500,
        },
        elevated: false,
    }
}

pub struct Pretend(Arc<Mutex<World>>);

impl Pretend {
    pub fn new() -> Self {
        Self(Arc::new(Mutex::new(World {
            scripts: Vec::new(),
            asks: Some(Vec::new()),
            asks_about_script: None,
            answered: Vec::new(),
            clock: ms(10_000),
            monitors: vec![monitor("one", 0, 0, 1280, 720, 96)],
            shade: 100,
            paint: Vec::new(),
            front: Some(front("1", "notepad")),
            layers: None,
            no_layers: false,
            during_capture: None,
            page: None,
            own_title: None,
            near: None,
            is_you: true,
            asked_you: 0,
            pointer: (10, 10),
            sent: Vec::new(),
            opened: Vec::new(),
            copied: Vec::new(),
            comes_forward: false,
            window_acts: Vec::new(),
            names: Vec::new(),
            learner: None,
            menus: None,
            things: Vec::new(),
            point_key: Default::default(),
            watch_fails: false,
            watching: false,
            hands_down: false,
            tab: None,
            no_tab: false,
            capture_fails: false,
            send_fails: None,
            app: None,
            hang_capture: None,
            later: Vec::new(),
            after: Vec::new(),
            inbox: None,
            touches: Vec::new(),
            frozen: false,
            real: false,
            microphone: None,
            opened_microphone: 0,
            microphones: Vec::new(),
            microphone_device: None,
            bin_here: false,
            recent: Vec::new(),
            search_folders: Vec::new(),
            folder: None,
            knows_voices: false,
            mac_voice: false,
            ears: None,
            real_unpack: false,
            local_engine: None,
            memory: None,
            free_space: None,
            calendar: 1_800_000_000,
            local_time: 10 * 3600,
            volume: (50, false),
            open: Vec::new(),
            apps: Vec::new(),
            beeps: 0,
            drawer: None,
            ours: Vec::new(),
            secrets: Vec::new(),
            starts_with_system: false,
            microphone_allowed: Some(true),
            input_allowed: None,
            opened_microphone_settings: 0,
            others_playing: false,
            now_playing: None,
            media_pressed: Vec::new(),
            played: Vec::new(),
            heard_playing: 0,
            screen_readied: 0,
            checking: false,
            abilities: Abilities {
                see: true,
                control: true,
                watch_user: true,
                browse: true,
            },
            helpers: Vec::new(),
            browsers_started: 0,
            text_box: None,
        })))
    }

    pub fn world(&self) -> MutexGuard<'_, World> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The app shows something new after every click and letter.
    pub fn reacts(&self) {
        self.world().app = Some(Box::new(|world, input| {
            if matches!(input, Input::ButtonUp(_) | Input::Text(_)) {
                world.shade = if world.shade > 200 {
                    100
                } else {
                    world.shade + 20
                };
            }
        }));
    }

    /// Something happens this long from now.
    pub fn later(&self, wait: Duration, what: Happens) {
        let mut world = self.world();
        let at = world.clock + wait;
        world.later.push((at, what));
    }

    /// Something happens right after the `count`th input from now.
    pub fn after_inputs(&self, count: usize, what: Happens) {
        let mut world = self.world();
        let at = world.sent.len() + count;
        world.after.push((at, what));
    }

    pub fn now_happens(&self, what: Happens) {
        self.world().happen(what);
    }
}

struct OpenMicrophone(Arc<Mutex<World>>);

impl Drop for OpenMicrophone {
    fn drop(&mut self) {
        self.0.lock().unwrap().microphone = None;
    }
}

/// One piece from a microphone: a hum as loud as asked.
pub fn hum(level: f32) -> Vec<f32> {
    (0..PIECE)
        .map(|n| (n as f32 * 0.4).sin() * level * std::f32::consts::SQRT_2)
        .collect()
}

/// Speakers that play until somebody cuts them off or the test lets them end.
#[derive(Default)]
pub struct Loud {
    count: Mutex<usize>,
    playing: Mutex<bool>,
}

impl Loud {
    /// How many samples were played in all.
    pub fn heard(&self) -> usize {
        *self.count.lock().unwrap()
    }

    pub fn end(&self) {
        *self.playing.lock().unwrap() = false;
    }
}

impl Speaker for Loud {
    fn play(&self, sound: &[f32]) {
        *self.count.lock().unwrap() += sound.len();
        *self.playing.lock().unwrap() = true;
    }

    fn cut(&self) {
        self.end();
    }

    fn playing(&self) -> bool {
        *self.playing.lock().unwrap()
    }
}

impl System for Pretend {
    fn update_file(&self) -> Option<&'static str> {
        Some("Mikuda-Setup.exe")
    }
    fn name(&self) -> &'static str {
        "a pretend desktop"
    }

    fn abilities(&self) -> Abilities {
        self.world().abilities
    }

    fn now(&self) -> Duration {
        self.world().clock
    }

    fn sleep(&self, time: Duration) {
        let mut world = self.world();
        if world.frozen {
            drop(world);
            std::thread::sleep(Duration::from_millis(1));
            return;
        }
        if world.real {
            drop(world);
            std::thread::sleep(time);
            world = self.world();
        }
        world.clock += time;
        world.due();
    }

    fn monitors(&self) -> Result<Vec<Monitor>, String> {
        Ok(self.world().monitors.clone())
    }

    fn capture(&self, monitor: &Monitor) -> Result<Picture, String> {
        let hang = self.world().hang_capture.take();
        if let Some(wait) = hang {
            let _ = wait.recv();
        }
        let mut world = self.world();
        if world.capture_fails {
            return Err("The screen could not be captured.".into());
        }
        let mut picture = Picture::plain(monitor.area.width, monitor.area.height, world.shade);
        for (area, [red, green, blue]) in &world.paint {
            for y in area.y.max(0)..(area.y + area.height).min(picture.height) {
                for x in area.x.max(0)..(area.x + area.width).min(picture.width) {
                    let at = (y as usize * picture.width as usize + x as usize) * 4;
                    picture.pixels[at..at + 3].copy_from_slice(&[*blue, *green, *red]);
                }
            }
        }
        if let Some(change) = world.during_capture.take() {
            change(&mut world);
        }
        Ok(picture)
    }

    fn layers(&self) -> Option<Vec<Layer>> {
        let world = self.world();
        if world.no_layers {
            return None;
        }
        Some(world.layers.clone().unwrap_or_else(|| {
            world
                .front
                .iter()
                .flat_map(|front| {
                    world.monitors.iter().map(|monitor| Layer {
                        id: front.id.clone(),
                        program: 1,
                        app: front.app.clone(),
                        title: front.title.clone(),
                        area: monitor.area,
                        part: false,
                        owner: None,
                    })
                })
                .collect()
        }))
    }

    fn near_address(&self) -> Option<std::net::IpAddr> {
        self.world().near
    }

    fn can_ask_you(&self) -> bool {
        true
    }

    fn is_it_you(&self, _why: &str) -> Result<(), String> {
        let mut world = self.world();
        world.asked_you += 1;
        world
            .is_you
            .then_some(())
            .ok_or_else(|| "No password.".into())
    }

    fn own_title(&self, _id: &str) -> Option<String> {
        self.world().own_title.clone()
    }

    fn page(&self, window: &Front) -> Option<String> {
        let page = self.world().page.clone();
        page.or_else(|| {
            self.things(window)?
                .into_iter()
                .filter(|thing| thing.kind == "field")
                .find_map(|thing| thing.address)
        })
    }

    fn front(&self) -> Option<Front> {
        self.world().front.clone()
    }

    fn pointer(&self) -> (i32, i32) {
        self.world().pointer
    }

    fn send(&self, input: Input) -> Result<(), String> {
        let mut world = self.world();
        if world.send_fails.as_ref().is_some_and(|fails| fails(input)) {
            return Err("refused".into());
        }
        if let Input::MoveTo(x, y) = input {
            world.pointer = (x, y);
        }
        let at = world.clock;
        world.sent.push((at, input));
        if let Some(mut app) = world.app.take() {
            app(&mut world, input);
            world.app = Some(app);
        }
        let count = world.sent.len();
        while let Some(index) = world.after.iter().position(|(n, _)| *n <= count) {
            let (_, what) = world.after.remove(index);
            world.happen(what);
        }
        Ok(())
    }

    fn watch(&self, inbox: Inbox) -> Result<(), String> {
        let mut world = self.world();
        if world.watch_fails {
            return Err("The watchers could not start.".into());
        }
        world.inbox = Some(inbox);
        world.watching = true;
        Ok(())
    }

    fn watching(&self) -> bool {
        self.world().watching
    }

    fn hands_down(&self) -> bool {
        self.world().hands_down
    }

    fn watch_tab(&self, when: Option<(Duration, Duration)>) -> bool {
        let mut world = self.world();
        world.tab = when;
        !world.no_tab
    }

    fn can_point(&self) -> bool {
        true
    }

    fn point_key(&self) -> Option<(Pointing, bool)> {
        let mut world = self.world();
        let now = world.point_key;
        world.point_key.1 = false;
        Some(now)
    }

    fn touches(&self) -> Vec<Touch> {
        std::mem::take(&mut self.world().touches)
    }

    fn watch_me(&self, out: Option<mpsc::SyncSender<Saw>>) -> bool {
        self.world().learner = out;
        true
    }

    fn menus(
        &self,
        _window: &Front,
        stop: &dyn Fn() -> bool,
    ) -> Option<Vec<crate::system::Command>> {
        let menus = self.world().menus.clone();
        menus.filter(|_| !stop())
    }

    fn text_box(&self, _window: &Front) -> Option<TextBox> {
        self.world().text_box
    }

    fn name_at(&self, x: i32, y: i32) -> Option<String> {
        self.world()
            .names
            .iter()
            .find(|(area, _)| area.contains(x, y))
            .map(|(_, name)| name.clone())
    }

    fn area_at(&self, x: i32, y: i32) -> Option<Rect> {
        self.world()
            .names
            .iter()
            .find(|(area, _)| area.contains(x, y))
            .map(|(area, _)| *area)
    }

    /// The named places, as buttons, while a window is in front.
    fn things(&self, _window: &Front) -> Option<Vec<Thing>> {
        let world = self.world();
        world.front.as_ref()?;
        Some(
            world
                .names
                .iter()
                .map(|(area, name)| Thing {
                    kind: "button",
                    name: name.clone(),
                    address: None,
                    keys: None,
                    area: *area,
                })
                .chain(world.things.iter().cloned())
                .collect(),
        )
    }

    fn windows(&self) -> Vec<OpenWindow> {
        self.world().open.clone()
    }

    fn screen_keys(&self, next: bool) -> Option<&'static str> {
        Some(if next { "ctrl+right" } else { "ctrl+left" })
    }

    fn window(&self, action: WindowAction, id: &str) -> bool {
        let mut world = self.world();
        world.window_acts.push((action, id.into()));
        if world.comes_forward && action == WindowAction::Show {
            world.go(id);
        }
        true
    }

    fn copy(&self, text: &str) -> Result<(), String> {
        self.world().copied.push(text.into());
        Ok(())
    }

    fn microphones(&self) -> Vec<(String, String)> {
        self.world().microphones.clone()
    }

    fn microphone(
        &self,
        device: Option<&str>,
        out: mpsc::SyncSender<Caught>,
    ) -> Option<Box<dyn Send>> {
        let mut world = self.world();
        world.microphone_device = device.map(str::to_string);
        world.microphone = Some(out);
        world.opened_microphone += 1;
        Some(Box::new(OpenMicrophone(self.0.clone())))
    }

    fn can_hear_playing(&self) -> bool {
        !self.world().played.is_empty()
    }

    fn ready_screen(&self) {
        self.world().screen_readied += 1;
    }

    fn others_playing(&self) -> bool {
        self.world().others_playing
    }

    fn media(&self, key: crate::system::Media) -> bool {
        self.world().media_pressed.push(key);
        true
    }

    fn volume(&self, to: crate::system::Volume) -> Option<u8> {
        let mut world = self.world();
        let (level, silent) = to.from(world.volume.0);
        world.volume = (level, silent.unwrap_or(world.volume.1));
        Some(level)
    }

    fn battery(&self) -> Option<(u8, bool)> {
        Some((80, false))
    }

    fn now_playing(&self, cover: bool) -> Option<crate::system::Playing> {
        let mut playing = self.world().now_playing.clone()?;
        if !cover {
            playing.cover = None;
        }
        Some(playing)
    }

    /// Gives what the PC plays at once, as far as there is room.
    fn hear_playing(&self, out: mpsc::SyncSender<Caught>) -> Option<Box<dyn Send>> {
        let mut world = self.world();
        world.heard_playing += 1;
        for piece in &world.played {
            let _ = out.try_send(Caught::Sound(piece.clone()));
        }
        Some(Box::new(()))
    }

    fn open(&self, launch: &Launch) -> Result<(), String> {
        self.world().opened.push(launch.clone());
        Ok(())
    }

    fn open_photoshop(&self, script: &Path) -> Result<(), String> {
        let mut world = self.world();
        world.scripts.push(script.into());
        let asked = world.asks_about_script.clone();
        world
            .asks
            .iter_mut()
            .for_each(|all| all.extend(asked.clone()));
        Ok(())
    }

    fn photoshop_asks(&self) -> Option<Vec<AskBox>> {
        self.world().asks.clone()
    }

    /// The box closes, as a real one does.
    fn answer_photoshop(&self, asked: &AskBox, button: &str) {
        let mut world = self.world();
        world.answered.push((asked.clone(), button.into()));
        if let Some(all) = &mut world.asks {
            all.retain(|there| there != asked);
        }
    }

    fn ears(&self) -> Option<PathBuf> {
        self.world().ears.clone()
    }

    /// A Mac brings its ears and cannot speak yet.
    fn speaks(&self) -> bool {
        let world = self.world();
        world.ears.is_none() || world.mac_voice
    }

    fn knows_voices(&self) -> bool {
        let world = self.world();
        world.knows_voices && !world.mac_voice
    }

    fn voice_library(&self) -> &'static str {
        if self.world().mac_voice {
            crate::voice::MAC_LIBRARY
        } else {
            crate::voice::WINDOWS_LIBRARY
        }
    }

    fn big_folder(&self) -> Option<PathBuf> {
        let world = self.world();
        world.folder.clone().filter(|_| world.knows_voices)
    }

    fn local_engine(&self) -> Option<crate::system::LocalEngine> {
        self.world().local_engine
    }

    fn memory(&self) -> Option<u64> {
        self.world().memory
    }

    fn free_space(&self, _: &Path) -> Option<u64> {
        self.world().free_space
    }

    fn unpack(&self, archive: &Path, names: &[String], into: &Path) -> Result<(), String> {
        if self.world().real_unpack {
            return crate::system::current().unpack(archive, names, into);
        }
        for name in names {
            let file = into.join(name);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, "unpacked").unwrap();
        }
        Ok(())
    }

    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        Ok(plain.iter().map(|byte| byte ^ 0x5A).collect())
    }

    fn unseal(&self, sealed: &[u8]) -> Result<Vec<u8>, String> {
        self.seal(sealed)
    }

    fn secret(&self, name: &str) -> Option<String> {
        let world = self.world();
        let found = world.secrets.iter().find(|(key, _)| key == name);
        found.map(|(_, value)| value.clone())
    }

    fn keep_secret(&self, name: &str, value: Option<&str>) -> Result<(), String> {
        let mut world = self.world();
        world.secrets.retain(|(key, _)| key != name);
        if let Some(value) = value {
            world.secrets.push((name.into(), value.into()));
        }
        Ok(())
    }

    fn starts_with_system(&self) -> Option<bool> {
        Some(self.world().starts_with_system)
    }

    fn start_with_system(&self, on: bool) -> Result<(), String> {
        self.world().starts_with_system = on;
        Ok(())
    }

    fn input_allowed(&self) -> Option<bool> {
        self.world().input_allowed
    }

    fn microphone_allowed(&self) -> Option<bool> {
        self.world().microphone_allowed
    }

    fn checking_control(&self, on: bool) {
        self.world().checking = on;
    }

    fn open_microphone_settings(&self) -> Result<(), String> {
        self.world().opened_microphone_settings += 1;
        Ok(())
    }

    fn add_browser_helper(&self, name: &str, file: &Path) -> Result<(), String> {
        self.world().helpers.push((name.into(), file.into()));
        Ok(())
    }

    fn start_browser(&self) -> Result<(), String> {
        self.world().browsers_started += 1;
        Ok(())
    }

    fn data_folder(&self) -> Option<PathBuf> {
        self.world().folder.clone()
    }

    fn apps(&self) -> Vec<(String, Launch)> {
        self.world().apps.clone()
    }

    fn is_ours(&self, front: &Front) -> bool {
        self.world().ours.contains(&front.id)
    }

    fn files(&self) -> Option<&dyn Files> {
        Some(self.world().drawer?)
    }

    fn recent_files(&self) -> Vec<PathBuf> {
        self.world().recent.clone()
    }

    fn search_folders(&self) -> Vec<PathBuf> {
        self.world().search_folders.clone()
    }

    fn recycle_bin_here(&self, _file: &Path) -> bool {
        self.world().bin_here
    }

    fn local_time(&self) -> Option<u32> {
        Some(self.world().local_time)
    }

    fn calendar(&self) -> u64 {
        self.world().calendar
    }

    fn beep(&self) {
        self.world().beeps += 1;
    }
}

#[derive(Default)]
pub struct Screen {
    /// Sentences of a lesson.
    pub taught: Mutex<Vec<String>>,
    pub offered: Mutex<bool>,
    /// How many tags were shown each time.
    pub tagged: Mutex<Vec<usize>>,
    pub no_button: Mutex<bool>,
    pub cannot_show: Mutex<bool>,
    pub asked: Mutex<Vec<(u64, String)>>,
    /// Whether Tab would do for the last question.
    pub tab: Mutex<bool>,
    pub cleared: Mutex<u32>,
    pub problems: Mutex<Vec<String>>,
    pub said: Mutex<Vec<String>>,
    pub steps: Mutex<Vec<String>>,
    pub drawn: Mutex<Vec<Drawing>>,
    /// Every place Show only or Guide pointed at, and whether it was risky.
    pub pointed: Mutex<Vec<(Rect, bool)>>,
    pub sites: Mutex<Vec<String>>,
    /// Fun faces asked for.
    pub played: Mutex<Vec<crate::character::fun::Fun>>,
    /// Runs as soon as a question is shown.
    pub on_ask: Mutex<Option<Box<dyn FnOnce() + Send>>>,
    /// The agents that took over.
    pub agents: Mutex<Vec<String>>,
}

impl Display for Screen {
    fn can_ask(&self) -> bool {
        !*self.no_button.lock().unwrap()
    }

    fn ask(&self, number: u64, asked: &Asked) -> bool {
        let what = asked.what.to_string();
        self.asked.lock().unwrap().push((number, what));
        *self.tab.lock().unwrap() = asked.tab;
        if let Some(then) = self.on_ask.lock().unwrap().take() {
            then();
        }
        !*self.cannot_show.lock().unwrap()
    }

    fn clear(&self) {
        *self.cleared.lock().unwrap() += 1;
    }

    fn draw(&self, drawing: Option<Drawing>) -> bool {
        let mut drawn = self.drawn.lock().unwrap();
        match drawing {
            Some(drawing) => drawn.push(drawing),
            None => drawn.clear(),
        }
        true
    }

    fn problem(&self, what: &str) {
        self.problems.lock().unwrap().push(what.into());
    }

    fn say(&self, words: &str) {
        self.said.lock().unwrap().push(words.into());
    }

    fn step(&self, words: &str) {
        self.steps.lock().unwrap().push(words.into());
    }

    fn teach(&self, words: &str) {
        self.taught.lock().unwrap().push(words.into());
    }

    fn offer(&self, on: bool) {
        *self.offered.lock().unwrap() = on;
    }

    fn tags(&self, tags: &[crate::tags::Tag]) {
        self.tagged.lock().unwrap().push(tags.len());
    }

    fn site(&self, name: &str) {
        self.sites.lock().unwrap().push(name.into());
    }

    fn agent(&self, name: &str) {
        self.agents.lock().unwrap().push(name.into());
    }

    fn play(&self, fun: crate::character::fun::Fun) {
        self.played.lock().unwrap().push(fun);
    }

    fn point(&self, at: Option<(Rect, bool)>) {
        if let Some(at) = at {
            self.pointed.lock().unwrap().push(at);
        }
    }
}

/// A pretend computer with the watchers running.
pub fn rig() -> (Arc<Pretend>, Arc<Screen>, Arc<Guard>) {
    let desk = Arc::new(Pretend::new());
    let screen = Arc::new(Screen::default());
    let guard = Arc::new(Guard::new(desk.clone(), screen.clone()));
    guard.start_watching().unwrap();
    (desk, screen, guard)
}

/// The same, with a piece of work already running.
pub fn working() -> (Arc<Pretend>, Arc<Screen>, Arc<Guard>, Ticket) {
    let (desk, screen, guard) = rig();
    let ticket = guard.begin(Source::User).unwrap();
    (desk, screen, guard, ticket)
}

/// Files in a test's own temporary folder. The Recycle Bin is a folder in it.
pub struct Drawer {
    root: PathBuf,
    pub opened: Mutex<Vec<PathBuf>>,
    pub selected: Mutex<Result<Vec<PathBuf>, String>>,
}

impl Drawer {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            opened: Mutex::default(),
            selected: Mutex::new(Err("Select the files first.".into())),
        }
    }

    /// For a pretend desktop, which keeps it for the whole test.
    pub fn kept(root: &Path) -> &'static Self {
        Box::leak(Box::new(Self::new(root)))
    }

    fn bin(&self) -> PathBuf {
        self.root.join("$bin")
    }

    /// Where the bin keeps the `n`th thing of this path, as the real one
    /// keeps several of the same name.
    fn in_bin(&self, file: &Path, n: usize) -> Result<PathBuf, String> {
        let kept = self
            .bin()
            .join(file.strip_prefix(&self.root).map_err(|_| "outside")?);
        Ok(if n == 0 {
            kept
        } else {
            let mut name = kept.file_name().unwrap_or_default().to_os_string();
            name.push(format!("~{n}"));
            kept.with_file_name(name)
        })
    }
}

impl Files for Drawer {
    fn selected(&self, _: Option<&str>) -> Result<Vec<PathBuf>, String> {
        self.selected.lock().unwrap().clone()
    }

    fn place(&self, place: Place) -> Result<PathBuf, String> {
        let folder = self.root.join(format!("{place:?}"));
        fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
        Ok(folder)
    }

    fn move_one(&self, from: &Path, to: &Path) -> io::Result<()> {
        if fs::symlink_metadata(to).is_ok() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        fs::rename(from, to)
    }

    fn recycle(&self, files: &[PathBuf]) -> Result<(), String> {
        for file in files {
            let mut n = 0;
            while fs::symlink_metadata(self.in_bin(file, n)?).is_ok() {
                n += 1;
            }
            let kept = self.in_bin(file, n)?;
            fs::create_dir_all(kept.parent().unwrap()).map_err(|e| e.to_string())?;
            self.move_one(file, &kept).map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn restore(&self, file: &Path) -> Result<(), String> {
        // The last one of this path.
        let mut n = 0;
        while fs::symlink_metadata(self.in_bin(file, n + 1)?).is_ok() {
            n += 1;
        }
        let kept = self.in_bin(file, n)?;
        self.move_one(&kept, file).map_err(|e| e.to_string())
    }

    fn open(&self, file: &Path) -> Result<(), String> {
        self.opened.lock().unwrap().push(file.to_owned());
        Ok(())
    }

    fn show(&self, file: &Path) -> Result<(), String> {
        self.open(file)
    }

    /// Not a real zip: a list of the names.
    fn zip(&self, files: &[PathBuf], to: &Path, _: &dyn Fn() -> bool) -> Result<(), String> {
        let names: Vec<String> = files.iter().map(|f| f.display().to_string()).collect();
        fs::File::create_new(to)
            .and_then(|mut file| io::Write::write_all(&mut file, names.join("\n").as_bytes()))
            .map_err(|e| e.to_string())
    }

    fn unzip(&self, _: &Path, to: &Path, _: &dyn Fn() -> bool) -> Result<(), String> {
        fs::create_dir(to).map_err(|e| e.to_string())
    }
}
