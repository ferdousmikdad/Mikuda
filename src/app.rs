//! The running program: the character on screen, and work beside it.

use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{Sender, channel},
    },
    thread,
    time::Duration,
};

use crate::{
    brain::{Showing, Worker},
    door::{self, Service},
    guard::{Guard, State},
    history::History,
    instant::{
        Instant,
        timers::{Timers, as_call},
    },
    job::Jobs,
    life::{
        Life, daily,
        manner::quiet,
        talk::{HERE, Talk},
        when::Moment,
    },
    mcp,
    memory::Memory,
    routines::Routines,
    settings,
    skills::Skills,
    system::{self, Shell, Shown, System},
    tongue, trial,
    ui::{Panel, Ui, demo, draw::Writer, wording},
    web,
    window::{
        self, Parts,
        story::{Story, Who},
    },
};

#[derive(Clone, PartialEq, Eq)]
pub enum Mode {
    Start,
    /// Like `Start`, with the app window.
    App,
    /// Show every state, and act on nothing.
    Demo,
    /// One of the `try` tasks.
    Try(String),
    /// Like `Start`, but a brain may use the mouse and keyboard although that
    /// was not tested yet.
    TryBrain,
    /// The same, with the app window.
    TryApp,
    /// Hear, and say the same words again. No brain is asked.
    TryVoice,
    /// Only instant commands, and no brain. They may use the mouse and keyboard
    /// although that was not tested yet.
    TryInstant,
    /// One request from the terminal, then close.
    Do(String),
    /// Started by another assistant, with no other Mikuda open.
    Tools,
}

impl Mode {
    fn trial(&self) -> bool {
        matches!(
            self,
            Self::Try(_) | Self::TryBrain | Self::TryApp | Self::TryInstant
        )
    }

    fn voice(&self) -> bool {
        matches!(
            self,
            Self::Start
                | Self::App
                | Self::TryBrain
                | Self::TryApp
                | Self::TryVoice
                | Self::TryInstant
        )
    }

    /// Requests go to the instant commands and maybe a brain.
    fn works(&self) -> bool {
        matches!(
            self,
            Self::Start
                | Self::App
                | Self::TryBrain
                | Self::TryApp
                | Self::TryInstant
                | Self::Do(_)
                | Self::Tools
        )
    }

    fn window(&self) -> bool {
        matches!(self, Self::App | Self::TryApp)
    }
}

/// Timers ring only while nothing else is shown, one after the other.
fn ring(
    system: &Arc<dyn System>,
    guard: &Guard,
    panel: &Panel,
    life: &Life,
    jobs: &Jobs,
    ask: &Option<Sender<String>>,
    over: &AtomicBool,
) {
    let mut waiting = VecDeque::new();
    let mut looked = Duration::ZERO;
    // What the apps add to a talk comes from the internet, beside this.
    let (more, came) = channel();
    while !over.load(Ordering::Relaxed) {
        let free = matches!(guard.state(), State::Ready | State::Paused | State::Stopped);
        if free && !panel.ringing() {
            if waiting.is_empty() {
                waiting.extend(life.timers.due());
            }
            if let Some(message) = waiting.pop_front() {
                let message = as_call(&message, tongue::chosen(&**system));
                system.beep();
                panel.story().add(Who::Note, &message, None);
                panel.announce_if(&message, !quiet(&**system, guard));
            }
        }
        waiting.extend(came.try_iter());
        // The jobs that come back, some seconds apart.
        let tick = system.now();
        if tick.saturating_sub(looked) >= LOOKS
            && let Some(now) = Moment::now(&**system)
        {
            looked = tick;
            if free
                && !panel.ringing()
                && !quiet(&**system, guard)
                && let Some(talk) = life.talks.due(&**system, now, !guard.rested(HERE))
            {
                let said = life.talk(talk, &**system, now, Some(jobs));
                let bangla = tongue::chosen(&**system);
                if life.apps.any() {
                    let (apps, system, more) = (life.apps.clone(), system.clone(), more.clone());
                    thread::spawn(move || {
                        let morning = talk == Talk::Morning;
                        let all = format!("{said} {}", apps.brief(&*system, now, morning));
                        let _ = more.send(tongue::finish(all.trim(), bangla));
                    });
                } else {
                    waiting.push_back(tongue::finish(&said, bangla));
                }
            }
            waiting.extend(life.duties.look(now));
            let rests = free && guard.rested(daily::RESTED) && !guard.beside();
            for event in life.daily.look(now, tick, rests) {
                match event {
                    daily::Event::Say(message) => waiting.push_back(message),
                    daily::Event::Start(id) => {
                        if let Some(ask) = ask {
                            let _ = ask.send(format!("{}{id}", daily::DAILY_MARK));
                        }
                    }
                }
            }
        }
        system.sleep(Duration::from_millis(250));
    }
}

/// Between two looks at the jobs that come back.
const LOOKS: Duration = Duration::from_secs(5);

/// How often to look whether the voice files have come.
const VOICE_LOOKS: Duration = Duration::from_secs(2);

/// Set by the Restart button: once all is closed, Mikuda starts again.
pub static RESTART: AtomicBool = AtomicBool::new(false);

/// Started again by the Restart button: the old Mikuda may still be closing,
/// so wait for it, at most 15 s.
pub fn run_again() -> Result<(), String> {
    let system = system::shared();
    for _ in 0..60 {
        match system.only_one(false) {
            // Let go of it again: `run` takes it.
            Some(claimed) => {
                drop(claimed);
                return run(Mode::App, false);
            }
            None => system.sleep(Duration::from_millis(250)),
        }
    }
    Err("The old Mikuda did not close.".into())
}

pub fn run(mode: Mode, toggle: bool) -> Result<(), String> {
    let system = system::shared();
    // Two would fight over the mouse.
    let close_asked = if mode == Mode::Demo {
        Box::new(|| false)
    } else {
        match system.only_one(toggle) {
            Some(close_asked) => close_asked,
            None if toggle => return Ok(()),
            None if mode == Mode::App && system.show_running() => return Ok(()),
            None => return Err("Mikuda is running already.".into()),
        }
    };
    // Before anything of the user's is read.
    let back = crate::backup::put_in_place(&*system);
    if let Some(trouble) = settings::trouble(&*system) {
        eprintln!("{trouble}");
    }
    tongue::load(&*system);
    let panel = Panel::new(system.clone());
    let guard = Guard::new(system.clone(), Arc::new(panel.clone()));
    let guard = Arc::new(if mode.trial() {
        guard.for_trial()
    } else {
        guard
    });
    // The demo is for looking at, so it may be in screenshots.
    let stage = system.stage(mode != Mode::Demo)?;
    // The watchers also report the clicks on Mikuda.
    guard.start_watching()?;
    let writer = Writer::new(system.font());
    let mut ui = Ui::new(
        system.clone(),
        guard.clone(),
        panel.clone(),
        stage,
        Some(writer),
    );

    // Keeps stop and takeover working even if this window or the work hangs.
    let over = Arc::new(AtomicBool::new(false));
    let pump = {
        let (guard, panel, over) = (guard.clone(), panel.clone(), over.clone());
        thread::spawn(move || {
            while !over.load(Ordering::Relaxed) {
                if matches!(guard.state(), State::Running | State::Asking) && !panel.alive() {
                    guard.fail(wording::STUCK_WINDOW);
                }
                thread::sleep(Duration::from_millis(5));
            }
        })
    };

    // Requests go to the brain, and other assistants come in by the door.
    let (ask, requests) = channel();
    let mut ask = Some(ask);
    let mut requests = Some(requests);
    // Dropped before the rest, so the microphone closes first.
    let mut voice = None;
    // The voice's switches, also when its files come later.
    let controls = crate::voice::Late::default();
    let mut voice_tried = !mode.voice();
    let mut voice_looked = Duration::ZERO;
    if mode.voice()
        && let Some(sender) = &ask
    {
        match crate::voice::start(&system, &guard, &panel, sender.clone()) {
            Ok(running) => {
                controls.put(running.controls());
                voice = Some(running);
                voice_tried = true;
            }
            Err(why) => {
                // With the files here, trying again would help nothing.
                voice_tried |= crate::voice::cannot_hear(&*system).is_none();
                eprintln!("{why} Mikuda runs without it.");
            }
        }
    }
    let service = Service::new(guard.clone(), Arc::new(panel.clone()));
    let story: Arc<Story> = panel.story().clone();
    if let Some(count) = back {
        let word = format!(
            "Your backup is in place: {count} files. What was here before is in the folder \
             before-backup."
        );
        story.add(Who::Mikuda, &word, None);
    }
    let history = Arc::new(History::new(&*system));
    let trail = Arc::new(crate::trail::Trail::new(&*system));
    let finder = Arc::new(crate::finder::Finder::default());
    // The way of working chosen last time.
    let way = settings::get(&*system, "way");
    let answer_only = Arc::new(AtomicBool::new(false));
    let showing = Arc::new(Showing::default());
    showing.choose(&answer_only, way.as_deref().unwrap_or("do"));
    let routines = Arc::new(Routines::new(&*system));
    let skills = Arc::new(Skills::new(&*system));
    let memory = Arc::new(Memory::new(&*system));
    let timers = Arc::new(Timers::new(system.clone()));
    let life = Arc::new(Life::new(system.clone(), timers.clone()));
    // A job's end is told in the chat, and out loud when nothing else runs.
    let jobs = Arc::new(Jobs::new(system.clone(), guard.clone(), history.clone(), {
        let (panel, guard, system) = (panel.clone(), guard.clone(), system.clone());
        Arc::new(move |text: &str| {
            panel.story().add(Who::Mikuda, text, None);
            if matches!(guard.state(), State::Ready | State::Paused | State::Stopped) {
                panel.announce_if(text, !quiet(&*system, &guard));
            }
        })
    }));
    let mut brain = None;
    let mut _door = None;
    if mode.works() || mode == Mode::Try(trial::BACKGROUND.into()) {
        web::setup::refresh(&*system);
        if let Err(why) = service.figma().listen(&system) {
            eprintln!("{why}");
        }
        _door = Some(door::open(&service, system.data_folder())?);
    }
    let mut ringer = None;
    let small = Arc::new(crate::small::watch::Watch::default());
    if mode.works() {
        ui.answers = true;
        panel.timers_with(timers.clone());
        panel.side_with(life.clone());
        ui.controls = controls.clone();
        let instant = Arc::new(
            Instant::new(guard.clone(), system.clone(), timers.clone())
                .with_trail(trail.clone())
                .with_finder(finder.clone())
                .with_player(crate::brain::player(guard.clone(), service.clone())),
        );
        {
            // Watch mode: notes nothing until the user turns it on.
            let (system, trail, over) = (system.clone(), trail.clone(), over.clone());
            thread::spawn(move || crate::trail::follow(system, trail, over));
        }
        {
            // The list of file names, made beside and kept in memory only.
            let (system, finder, over) = (system.clone(), finder.clone(), over.clone());
            thread::spawn(move || crate::finder::keep_fresh(system, finder, over));
        }
        {
            let (system, guard, panel, over) =
                (system.clone(), guard.clone(), panel.clone(), over.clone());
            let (life, ask, jobs) = (life.clone(), ask.clone(), jobs.clone());
            ringer = Some(thread::spawn(move || {
                ring(&system, &guard, &panel, &life, &jobs, &ask, &over);
            }));
        }
        if let Some(ask) = &ask {
            // The user's own cloud and phone: nothing until it is set up.
            let (system, guard, story) = (system.clone(), guard.clone(), story.clone());
            let (life, ask, over) = (life.clone(), ask.clone(), over.clone());
            let (web, finder) = (service.web().clone(), finder.clone());
            thread::spawn(move || {
                let can = || crate::brain::cloud::can(&*system, &guard, web.ready());
                let send = |request| drop(ask.send(request));
                let cloud = &life.cloud;
                cloud.files.with_finder(finder);
                crate::cloud::host::follow(cloud, &life, &story, &guard, &can, &send, &over);
            });
        }
        let worker = Worker {
            guard: guard.clone(),
            service: service.clone(),
            system: system.clone(),
            instant: Some(instant),
            brains: mode != Mode::TryInstant,
            story: story.clone(),
            history: history.clone(),
            answer_only: answer_only.clone(),
            showing: showing.clone(),
            routines: routines.clone(),
            skills: skills.clone(),
            memory: memory.clone(),
            life: life.clone(),
            controls: controls.clone(),
            jobs: Some(jobs.clone()),
            watching: Default::default(),
            small: small.clone(),
        };
        let requests = requests.take();
        brain = Some(thread::spawn(move || {
            if let Some(requests) = requests {
                worker.run(&requests);
            }
        }));
    }
    match &mode {
        Mode::TryVoice => {
            ui.answers = true;
            let (guard, panel) = (guard.clone(), panel.clone());
            println!("I repeat what I hear. Nothing is sent anywhere.");
            let requests = requests.take();
            brain = Some(thread::spawn(move || {
                if let Some(requests) = requests {
                    trial::repeat(&guard, &panel, &requests);
                }
            }));
        }
        Mode::TryInstant => {
            println!("Only instant commands work. No brain is asked.");
        }
        _ => {}
    }
    let gone = Arc::new(AtomicBool::new(false));
    if mode == Mode::Tools {
        let (service, gone) = (service.clone(), gone.clone());
        thread::spawn(move || {
            let input = std::io::stdin().lock();
            mcp::serve(&service, input, std::io::stdout(), mcp::Visitor::Outside);
            gone.store(true, Ordering::Relaxed);
        });
    }
    let news = Arc::new(crate::news::News::default());
    if mode.window() {
        // A new version: asked for at most once a day, and never during work.
        let (system, guard, panel, news, over) = (
            system.clone(),
            guard.clone(),
            panel.clone(),
            news.clone(),
            over.clone(),
        );
        thread::spawn(move || {
            while !over.load(Ordering::Relaxed) {
                if guard.state() == State::Ready
                    && !guard.beside()
                    && let Some(now) = Moment::now(&*system)
                    && let Some(said) = news.look(&*system, now.day)
                {
                    panel.story().add(Who::Note, &said, None);
                    panel.announce_if(&said, false);
                }
                system.sleep(LOOKS);
            }
        });
    }
    let mut window = None;
    // Mikuda's own window, with the tray icon, stays until Mikuda closes.
    let mut native = false;
    let (shell_tx, shell) = channel();
    if mode.window()
        && let Some(sender) = &ask
    {
        let parts = Parts {
            system: system.clone(),
            guard: guard.clone(),
            panel: panel.clone(),
            ask: Mutex::new(Some(sender.clone())),
            controls: controls.clone(),
            brains: true,
            jobs: mode.works().then(|| jobs.clone()),
            web: service.web().clone(),
            photoshop: service.photoshop().clone(),
            figma: service.figma().clone(),
            history: history.clone(),
            trail: trail.clone(),
            routines: routines.clone(),
            skills: skills.clone(),
            memory: memory.clone(),
            life: life.clone(),
            answer_only: answer_only.clone(),
            showing: showing.clone(),
            quit: gone.clone(),
            news: news.clone(),
            small: small.clone(),
        };
        match window::Window::open(parts) {
            Ok((ours, first)) => {
                crate::voice::pack::go_on(&system);
                match system.app_window(&first, &ours.quick_address(), shell_tx.clone()) {
                    Ok(own) => native = own,
                    Err(why) => eprintln!("{why} Mikuda runs without its window."),
                }
                window = Some(ours);
            }
            Err(why) => eprintln!("{why} Mikuda runs without its window."),
        }
    }

    let start = system.now();
    let mut work = None;
    loop {
        let open = match mode {
            Mode::Demo => demo::frame(&mut ui, system.now().saturating_sub(start)),
            _ => ui.frame(),
        };
        if !open || gone.load(Ordering::Relaxed) || close_asked() {
            break;
        }
        if let Ok(asked) = shell.try_recv() {
            match asked {
                Shell::Stop => guard.stop(),
                Shell::Quit => break,
            }
        }
        // The voice files arrived: it starts now, with no restart.
        if !voice_tried
            && system.now().saturating_sub(voice_looked) >= VOICE_LOOKS
            && let Some(sender) = &ask
        {
            voice_looked = system.now();
            if crate::voice::missing(&*system).is_none() {
                voice_tried = true;
                match crate::voice::start(&system, &guard, &panel, sender.clone()) {
                    Ok(running) => {
                        controls.put(running.controls());
                        voice = Some(running);
                        panel.story().add(
                            Who::Note,
                            "I can hear you now. Tap the talk key and speak.",
                            None,
                        );
                    }
                    Err(why) => eprintln!("{why} Mikuda runs without it."),
                }
            }
        }
        if native && ui.take_quick() {
            system.show_window(Shown::Quick);
        }
        if !native && window.as_ref().is_some_and(|window| window.gone()) {
            println!("The app window was closed, so Mikuda closes too.");
            break;
        }
        if let Some(request) = ui.take_request()
            && let Some(sender) = &ask
        {
            if let Some(voice) = &voice {
                voice.warm();
            }
            let _ = sender.send(request);
        }
        let begun = system.now().saturating_sub(start) >= Duration::from_secs(1);
        // A moment for the character to appear first.
        if let Mode::Try(what) = &mode
            && work.is_none()
            && begun
        {
            let (guard, panel, what) = (guard.clone(), panel.clone(), what.clone());
            if what == trial::BACKGROUND {
                let service = service.clone();
                println!("Use your mouse and keyboard as you like. Esc twice stops.");
                work = Some(thread::spawn(move || trial::background(&service)));
            } else {
                println!("Hands off. Touch the mouse or keyboard to pause me. Esc twice stops.");
                work = Some(thread::spawn(move || trial::work(&guard, &panel, &what)));
            }
        }
        if let Mode::Do(text) = &mode {
            if begun && let Some(sender) = ask.take() {
                let _ = sender.send(text.clone());
                // With nothing else to ask, the worker ends after this one.
            }
            if brain.as_ref().is_some_and(|brain| brain.is_finished()) {
                // A moment for the answer to be seen.
                system.sleep(Duration::from_millis(1500));
                break;
            }
        }
        // Faster while our cursor moves.
        system.sleep(Duration::from_millis(if ui.busy { 8 } else { 16 }));
    }
    if let Some(window) = &window {
        window.close();
    }
    if native {
        system.show_window(Shown::Gone);
    }
    // Nothing may go on without the window, a job neither.
    guard.stop();
    jobs.close();
    // The cloud goes on at once. Closing does not wait for the internet.
    let (told, heard) = channel();
    {
        let life = life.clone();
        thread::spawn(move || {
            life.cloud.bye();
            let _ = told.send(());
        });
    }
    let _ = heard.recv_timeout(Duration::from_secs(3));
    drop(voice);
    drop(ask);
    drop(window);
    over.store(true, Ordering::Relaxed);
    let _ = pump.join();
    if let Some(brain) = brain {
        // This also ends the local model.
        let _ = brain.join();
    }
    if let Some(work) = work {
        let _ = work.join();
    }
    if let Some(ringer) = ringer {
        let _ = ringer.join();
    }
    if RESTART.load(Ordering::Relaxed) && !system.start_again() {
        eprintln!("I could not start again. Open Mikuda yourself.");
    }
    if matches!(mode, Mode::Do(_)) {
        for line in story.since(0) {
            match line.who {
                Who::You => println!("You: {}", line.text),
                Who::Mikuda => println!("Mikuda: {}", line.text),
                Who::Note | Who::Keep | Who::Shown | Who::Card => println!("({})", line.text),
            }
        }
    }
    Ok(())
}
