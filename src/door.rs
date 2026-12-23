//! The way from `mikuda mcp` to the Mikuda that is already open. Only one of
//! them decides what is safe, so every assistant goes through the same guard.
//!
//! It is a connection that never leaves this PC, and the first line must be a
//! secret that only this user's programs can read.

use std::{
    fs,
    io::{self, BufReader, Read, Write},
    net::{Ipv4Addr, Shutdown, TcpListener, TcpStream},
    path::PathBuf,
    sync::{
        Arc, Mutex, MutexGuard, Weak,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
    time::Duration,
};

use crate::{
    guard::{Display, Guard, Ticket},
    hands::Hands,
    job::{self, Job},
    mcp::{self, Visitor},
    photoshop::Photoshop,
    system::System,
    web::{self, Web},
};

/// Where `mikuda mcp` finds the address, when Mikuda itself started it.
pub const ADDRESS: &str = "MIKUDA_DOOR";
const FILE: &str = "door.txt";
/// The same for the Chrome add-on's helper, with a secret of its own.
const ADD_ON_FILE: &str = "add-on-door.txt";
/// How long either side waits for the first line.
const HELLO: Duration = Duration::from_secs(2);
const WELCOME: &[u8] = b"ok\n";

/// The brain the user chose. It may act only while one of the user's own
/// requests runs, with that request's hands.
struct Inside {
    secret: String,
    now: Option<(Ticket, Arc<Hands>)>,
}

/// What every visitor shares.
pub struct Service {
    guard: Arc<Guard>,
    display: Arc<dyn Display>,
    inside: Mutex<Option<Inside>>,
    /// The job that runs now, with its own secret. It gets only its file
    /// tools.
    job: Mutex<Option<(String, Arc<Job>)>>,
    /// How many actions run now.
    busy: AtomicUsize,
    port: Arc<Mutex<u16>>,
    /// Helpers that work side by side, each with a way in of its own.
    parts: Mutex<Vec<Weak<Service>>>,
    /// The Chrome add-on, for Background.
    web: Arc<Web>,
    photoshop: Arc<Photoshop>,
    /// Mikuda's plugin in Figma.
    figma: Arc<crate::figma::Figma>,
}

/// The chosen brain may come in while this lives.
pub struct Visit {
    pub address: String,
    service: Arc<Service>,
}

impl Drop for Visit {
    fn drop(&mut self) {
        *self.service.inside() = None;
    }
}

/// A job may come in while this lives.
pub struct JobSeat {
    pub address: String,
    service: Arc<Service>,
}

impl Drop for JobSeat {
    fn drop(&mut self) {
        *self.service.job.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

/// Who came in.
enum Guest {
    Tools(Visitor),
    Job(Arc<Job>),
    AddOn,
}

fn secret() -> Result<String, String> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(|_| "The system gave me no random numbers.")?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

impl Service {
    pub fn new(guard: Arc<Guard>, display: Arc<dyn Display>) -> Arc<Self> {
        Arc::new(Self {
            figma: Arc::default(),
            web: Web::new(guard.clone()),
            photoshop: Photoshop::new(guard.clone()),
            guard,
            display,
            inside: Mutex::new(None),
            job: Mutex::new(None),
            busy: AtomicUsize::new(0),
            port: Arc::default(),
            parts: Mutex::default(),
        })
    }

    /// The same for one of several helpers that work side by side: its brain
    /// comes in by the same door, and gets only its own hands.
    pub fn beside(&self, guard: Arc<Guard>, display: Arc<dyn Display>, lane: u8) -> Arc<Self> {
        let part = Arc::new(Self {
            figma: Arc::default(),
            web: self.web.beside(guard.clone(), lane),
            photoshop: Photoshop::new(guard.clone()),
            guard,
            display,
            inside: Mutex::new(None),
            job: Mutex::new(None),
            busy: AtomicUsize::new(0),
            port: self.port.clone(),
            parts: Mutex::default(),
        });
        let mut parts = self.parts.lock().unwrap_or_else(|e| e.into_inner());
        parts.retain(|part| part.strong_count() > 0);
        parts.push(Arc::downgrade(&part));
        part
    }

    /// The part whose brain came in with this secret.
    fn part(&self, said: &str) -> Option<Arc<Self>> {
        let parts = self.parts.lock().unwrap_or_else(|e| e.into_inner());
        parts.iter().filter_map(Weak::upgrade).find(|part| {
            let inside = part.inside();
            inside.as_ref().is_some_and(|inside| inside.secret == said)
        })
    }

    fn inside(&self) -> MutexGuard<'_, Option<Inside>> {
        self.inside.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn figma(&self) -> &Arc<crate::figma::Figma> {
        &self.figma
    }

    pub fn guard(&self) -> &Arc<Guard> {
        &self.guard
    }

    /// The line to the Chrome add-on.
    pub fn web(&self) -> &Arc<Web> {
        &self.web
    }

    /// Work in Photoshop, through Mikuda's script.
    pub fn photoshop(&self) -> &Arc<Photoshop> {
        &self.photoshop
    }

    pub fn display(&self) -> &Arc<dyn Display> {
        &self.display
    }

    /// Whether an action runs now.
    pub fn busy(&self) -> bool {
        self.busy.load(Ordering::Relaxed) > 0
    }

    /// Count as busy while `work` runs.
    pub fn while_busy<T>(&self, work: impl FnOnce() -> T) -> T {
        self.busy.fetch_add(1, Ordering::Relaxed);
        let result = work();
        self.busy.fetch_sub(1, Ordering::Relaxed);
        result
    }

    /// Let the chosen brain use these hands for this piece of work only.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn let_in(self: &Arc<Self>, ticket: Ticket, hands: Arc<Hands>) -> Result<Visit, String> {
        let visit = self.seat()?;
        self.sit(ticket, hands);
        Ok(visit)
    }

    /// A way in for the chosen brain while the Visit lives, such as a Claude
    /// Code that stays open. It can do nothing until a request sits down.
    pub fn seat(self: &Arc<Self>) -> Result<Visit, String> {
        let secret = secret()?;
        let port = *self.port.lock().unwrap_or_else(|e| e.into_inner());
        if port == 0 {
            return Err("My tool server is not running.".into());
        }
        let address = format!("{port} {secret}");
        *self.inside() = Some(Inside { secret, now: None });
        Ok(Visit {
            address,
            service: self.clone(),
        })
    }

    /// The chosen brain may use these hands for this request.
    pub fn sit(&self, ticket: Ticket, hands: Arc<Hands>) {
        if let Some(inside) = self.inside().as_mut() {
            inside.now = Some((ticket, hands));
        }
    }

    /// The request is over: the chosen brain can do nothing until the next.
    pub fn stand(&self) {
        if let Some(inside) = self.inside().as_mut() {
            inside.now = None;
        }
    }

    /// The request the chosen brain works for now, if any.
    pub fn now(&self) -> Option<(Ticket, Arc<Hands>)> {
        self.inside().as_ref()?.now.clone()
    }

    /// A way in for a job's assistant while the seat lives. It can use only
    /// the job's file tools, in the job's folder.
    pub fn job_seat(self: &Arc<Self>, job: Arc<Job>) -> Result<JobSeat, String> {
        let secret = secret()?;
        let port = *self.port.lock().unwrap_or_else(|e| e.into_inner());
        if port == 0 {
            return Err("My tool server is not running.".into());
        }
        let address = format!("{port} {secret}");
        *self.job.lock().unwrap_or_else(|e| e.into_inner()) = Some((secret, job));
        Ok(JobSeat {
            address,
            service: self.clone(),
        })
    }

    fn welcome(self: &Arc<Self>, said: &str, outside: &str, add_on: &str) -> Option<Guest> {
        if said == add_on {
            return Some(Guest::AddOn);
        }
        if let Some((secret, job)) = &*self.job.lock().unwrap_or_else(|e| e.into_inner())
            && secret == said
        {
            return Some(Guest::Job(job.clone()));
        }
        if self
            .inside()
            .as_ref()
            .is_some_and(|inside| inside.secret == said)
        {
            return Some(Guest::Tools(Visitor::Inside));
        }
        (said == outside).then_some(Guest::Tools(Visitor::Outside))
    }
}

/// Open while this lives. Other assistants find it through a file only this
/// user can read.
pub struct Door {
    files: Vec<(PathBuf, String)>,
    /// The ways in: for other assistants, and for the add-on.
    #[cfg(test)]
    said: [String; 2],
}

impl Drop for Door {
    fn drop(&mut self) {
        // Another Mikuda may have written its own in the meantime.
        for (file, said) in &self.files {
            if fs::read_to_string(file).is_ok_and(|text| text == *said) {
                let _ = fs::remove_file(file);
            }
        }
    }
}

pub fn open(service: &Arc<Service>, folder: Option<PathBuf>) -> Result<Door, String> {
    const WHY: &str = "My tool server could not start.";
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|_| WHY)?;
    let port = listener.local_addr().map_err(|_| WHY)?.port();
    let (outside, add_on) = (secret()?, secret()?);
    *service.port.lock().unwrap_or_else(|e| e.into_inner()) = port;
    let said = [format!("{port} {outside}"), format!("{port} {add_on}")];
    let door = Door {
        files: folder.map_or_else(Vec::new, |folder| {
            let _ = fs::create_dir_all(&folder);
            let files = [FILE, ADD_ON_FILE].map(|name| folder.join(name));
            files.into_iter().zip(said.clone()).collect()
        }),
        #[cfg(test)]
        said,
    };
    for (file, said) in &door.files {
        fs::write(file, said).map_err(|_| WHY)?;
    }
    let service = service.clone();
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (service, outside, add_on) = (service.clone(), outside.clone(), add_on.clone());
            thread::spawn(move || {
                let _ = visit(&service, stream, &outside, &add_on);
            });
        }
    });
    Ok(door)
}

/// One short line, read byte by byte so nothing after it is lost.
fn first_line(stream: &mut TcpStream) -> io::Result<String> {
    stream.set_read_timeout(Some(HELLO))?;
    let mut line = Vec::new();
    let mut byte = [0];
    while line.len() < 100 {
        stream.read_exact(&mut byte)?;
        if byte[0] == b'\n' {
            break;
        }
        line.push(byte[0]);
    }
    stream.set_read_timeout(None)?;
    Ok(String::from_utf8_lossy(&line).into_owned())
}

fn visit(
    service: &Arc<Service>,
    mut stream: TcpStream,
    outside: &str,
    add_on: &str,
) -> io::Result<()> {
    let said = first_line(&mut stream)?;
    let part = service.part(&said);
    let service = part.as_ref().unwrap_or(service);
    // Anything else, such as a web page trying its luck, is simply dropped.
    let Some(visitor) = service.welcome(&said, outside, add_on) else {
        return Ok(());
    };
    stream.write_all(WELCOME)?;
    let output = stream.try_clone()?;
    match visitor {
        Guest::AddOn => web::line::serve(&service.web, BufReader::new(&stream), output),
        Guest::Tools(visitor) => mcp::serve(service, BufReader::new(&stream), output, visitor),
        Guest::Job(job) => {
            job::tools::serve(
                &job,
                service.guard().system(),
                BufReader::new(&stream),
                output,
            );
        }
    }
    stream.shutdown(Shutdown::Both)
}

fn knock(address: &str) -> Option<TcpStream> {
    let (port, secret) = address.trim().split_once(' ')?;
    let port: u16 = port.parse().ok()?;
    let mut stream = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), HELLO).ok()?;
    stream.write_all(format!("{secret}\n").as_bytes()).ok()?;
    (first_line(&mut stream).ok()? == "ok").then_some(stream)
}

/// The way to the Mikuda that is open, for the Chrome add-on's helper.
pub fn add_on_line(system: &dyn System) -> Option<TcpStream> {
    let file = system.data_folder()?.join(ADD_ON_FILE);
    knock(&fs::read_to_string(file).ok()?)
}

/// Join this program's input and output to the Mikuda that is open. False if
/// none is. Nothing is changed or added on the way.
pub fn pass_through(system: &dyn System) -> Result<bool, String> {
    let given = std::env::var(ADDRESS).ok();
    let found = given.clone().or_else(|| {
        let file = system.data_folder()?.join(FILE);
        fs::read_to_string(file).ok()
    });
    let Some(mut stream) = found.as_deref().and_then(knock) else {
        return if given.is_some() {
            Err("The Mikuda that started this is gone.".into())
        } else {
            Ok(false)
        };
    };
    let mut to = stream.try_clone().map_err(|e| e.kind().to_string())?;
    thread::spawn(move || {
        let _ = copy(&mut io::stdin().lock(), &mut to);
        // The other side is done: Mikuda must stop and let go.
        let _ = to.shutdown(Shutdown::Write);
    });
    let _ = copy(&mut stream, &mut io::stdout().lock());
    Ok(true)
}

/// Each piece goes on at once.
fn copy(from: &mut impl Read, to: &mut impl Write) -> io::Result<()> {
    let mut piece = vec![0; 64 * 1024];
    loop {
        let count = match from.read(&mut piece) {
            Ok(0) => return Ok(()),
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        to.write_all(&piece[..count])?;
        to.flush()?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pretend;

    #[test]
    fn only_the_right_secret_opens_the_door() {
        let (_, screen, guard) = pretend::rig();
        let service = Service::new(guard.clone(), screen.clone());
        let door = open(&service, None).unwrap();
        let [said, add_on] = &door.said;
        assert!(knock(said).is_some());
        let port = said.split(' ').next().unwrap();
        assert!(knock(&format!("{port} 00000000000000000000000000000000")).is_none());
        assert!(knock(&format!("{port} GET / HTTP/1.1")).is_none());

        assert_ne!(said, add_on, "the add-on has a secret of its own");
        assert!(!service.web().ready());
        let line = knock(add_on).unwrap();
        while !service.web().ready() {
            thread::yield_now();
        }
        // A second one, such as from another Chrome profile, is sent away.
        let mut second = knock(add_on).unwrap();
        assert_eq!(second.read(&mut [0]).unwrap(), 0);
        assert!(service.web().ready());
        drop((line, second));
        while service.web().ready() {
            thread::yield_now();
        }

        let ticket = guard.begin_talking().unwrap();
        let hands = Arc::new(Hands::new(guard, screen, None));
        let visit = service.let_in(ticket, hands).unwrap();
        let address = visit.address.clone();
        assert!(knock(&address).is_some());
        drop(visit);
        assert!(knock(&address).is_none(), "only during its own work");
    }

    #[test]
    fn a_seat_stays_open_between_requests_until_it_is_dropped() {
        let (_, screen, guard) = pretend::rig();
        let service = Service::new(guard.clone(), screen.clone());
        let _door = open(&service, None).unwrap();
        let seat = service.seat().unwrap();
        let address = seat.address.clone();
        assert!(knock(&address).is_some() && service.now().is_none());
        let ticket = guard.begin_talking().unwrap();
        service.sit(ticket, Arc::new(Hands::new(guard, screen, None)));
        assert!(service.now().is_some());
        service.stand();
        assert!(service.now().is_none());
        assert!(knock(&address).is_some());
        drop(seat);
        assert!(knock(&address).is_none());
    }
}
