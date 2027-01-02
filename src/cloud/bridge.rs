//! Several computers in the user's cloud (`safety.md` 12zi): one joins with a
//! code from another and a click there, each has a name, and a request can be
//! meant for one of them.

use std::{sync::Arc, time::Duration};

use serde_json::{Value, json};

use super::{Cloud, ON, SECRET, State, deploy, host, ring, screen};
use crate::{
    apps::wire::Ask,
    guard::Guard,
    settings,
    system::System,
    window::story::{Story, Who},
};

/// The name the cloud knows the computer under that set it up.
pub const FIRST: &str = "owner";
const WAITS: Duration = Duration::from_secs(600);
const BETWEEN: Duration = Duration::from_secs(3);
pub const REMOVED: &str = "This computer was removed from your bridge.";
const OLD: &str = "Your cloud has an older program. Press \"Update my cloud\" first.";
const NO_CODE: &str =
    "That is no code for a computer. It looks like name/abcd-efgh-jkmn-pqrs-tuvw-xyz2.";
const HALF: usize = 12;
/// None that look alike.
const LETTERS: &[u8] = b"23456789abcdefghjkmnpqrstuvwxyz";

/// This computer asks to come in. The number is shown on both.
pub struct Joining {
    number: String,
    secret: String,
    code: String,
    /// Which one: after a Cancel the one before must not end the next.
    turn: u32,
}

/// What kind of computer this is, for the sign beside its name.
pub fn kind(system: &dyn System) -> &'static str {
    let name = system.name();
    [("Mac", "mac"), ("Windows", "windows"), ("Linux", "linux")]
        .iter()
        .find(|(begins, _)| name.starts_with(begins))
        .map_or("computer", |(_, kind)| kind)
}

/// The half of the line that the cloud never sees.
fn half() -> Result<String, String> {
    let mut bytes = [0_u8; HALF];
    getrandom::fill(&mut bytes).map_err(|_| "This computer gave no random numbers.")?;
    let letters = bytes.iter();
    Ok(letters
        .map(|byte| char::from(LETTERS[usize::from(*byte) % LETTERS.len()]))
        .collect())
}

/// The address, the code and the secret half in what the user typed. Only a Mikuda cloud's
/// own address: a line from somebody else leads nowhere else.
fn read(text: &str) -> Option<(String, String, String)> {
    let text = text.trim().to_lowercase();
    let (name, code) = text.split_once('/')?;
    let fine = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    let code: String = code.chars().filter(|c| !matches!(c, '-' | ' ')).collect();
    let good = (1..=63).contains(&name.len())
        && name.chars().all(fine)
        && code.len() == 2 * HALF
        && code.chars().all(|c| c.is_ascii_alphanumeric());
    good.then(|| {
        let address = format!("https://{}.{name}.workers.dev", deploy::NAME);
        (address, code[..HALF].to_owned(), code[HALF..].to_owned())
    })
}

/// The short form of both, for typing on the other computer.
fn written(address: &str, code: &str, secret: &str) -> Option<String> {
    let name = address
        .strip_prefix(&format!("https://{}.", deploy::NAME))
        .and_then(|rest| rest.strip_suffix(".workers.dev"))?;
    let fine = code.len() == HALF && code.chars().all(|c| c.is_ascii_alphanumeric());
    let all: Vec<char> = format!("{code}{secret}").chars().collect();
    let parts: Vec<String> = all.chunks(4).map(|four| four.iter().collect()).collect();
    fine.then(|| format!("{name}/{}", parts.join("-")))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Computer {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub on: bool,
    /// It shares files.
    pub files: bool,
    /// It shows its screen to the user's other computers, and lets them steer.
    pub seen: bool,
    pub steered: bool,
}

/// A request for another computer of the user's.
#[derive(Debug, PartialEq)]
pub enum Elsewhere {
    To(Computer, String),
    /// Several fit.
    Which(Vec<String>),
}

/// What a request may begin with when the computer is named at its end. A
/// question, a task or a reminder about "my PC" stays here.
const DOES: [&str; 21] = [
    "open", "start", "play", "close", "make", "create", "design", "find", "search", "look",
    "download", "write", "check", "run", "show", "turn", "pause", "go", "type", "click", "edit",
];

/// The computers meant by a word such as "pc", none when it is no such word.
fn meant<'a>(word: &str, all: &'a [Computer], me: &str) -> Option<Vec<&'a Computer>> {
    let of = |kinds: &[&str]| -> Vec<&'a Computer> {
        all.iter()
            .filter(|one| kinds.contains(&one.kind.as_str()))
            .collect()
    };
    let named: Vec<&Computer> = all
        .iter()
        .filter(|one| one.name.to_lowercase() == word)
        .collect();
    Some(match word {
        "other computer" | "other pc" => all.iter().filter(|one| one.id != me).collect(),
        _ if !named.is_empty() => named,
        "pc" | "পিসিতে" => of(&["windows", "linux"]),
        "windows" | "windows pc" | "windows computer" | "উইন্ডোজে" => {
            of(&["windows"])
        }
        "mac" | "macbook" | "imac" | "ম্যাকে" | "ম্যাকবুকে" => {
            of(&["mac"])
        }
        "linux" | "linux pc" | "লিনাক্সে" => of(&["linux"]),
        _ => return None,
    })
}

/// "On my PC, open YouTube", "open YouTube on my PC", "পিসিতে ইউটিউব খোলো".
/// None when it is meant for this computer, or for none.
pub fn elsewhere(request: &str, all: &[Computer], me: &str) -> Option<Elsewhere> {
    if all.len() < 2 {
        return None;
    }
    let request = request.trim().trim_end_matches(['.', '!', '।']);
    // Small letters can have another length; then the places do not fit.
    let small = request.to_lowercase();
    if small.len() != request.len() {
        return None;
    }
    let words: Vec<String> = all
        .iter()
        .map(|one| one.name.to_lowercase())
        .chain(
            [
                "other computer",
                "other pc",
                "windows computer",
                "windows pc",
                "windows",
                "linux pc",
                "linux",
                "macbook",
                "imac",
                "mac",
                "pc",
            ]
            .map(str::to_owned),
        )
        .collect();
    let gap = |c: char| matches!(c, ' ' | ',' | ':');
    let mut found: Option<(Vec<&Computer>, &str)> = None;
    for word in &words {
        // A usual word needs "my" before it: "on Windows" is often no order.
        let own = meant(word, all, me).is_some_and(|fits| {
            fits.len() == 1
                && !["mac", "windows pc", "linux pc", "computer"].contains(&&**word)
                && fits[0].name.to_lowercase() == *word
        });
        for before in ["on my ", "on the ", "on "] {
            if before == "on " && !own {
                continue;
            }
            let place = format!("{before}{word}");
            let what = if let Some(rest) = small.strip_prefix(&place) {
                rest.starts_with(gap)
                    .then(|| request[place.len()..].trim_matches(gap))
            } else {
                small
                    .strip_suffix(&place)
                    .filter(|rest| rest.ends_with(gap))
                    .filter(|rest| {
                        let first = rest.split(gap).next().unwrap_or_default();
                        DOES.contains(&first)
                    })
                    .map(|rest| request[..rest.len()].trim_matches(gap))
            };
            if let Some(what) = what.filter(|what| !what.is_empty()) {
                found = found.or_else(|| Some((meant(word, all, me)?, what)));
            }
        }
    }
    if found.is_none() {
        let rest = request.strip_prefix("আমার ").unwrap_or(request);
        if let Some((word, what)) = rest.split_once(' ')
            && !word.is_ascii()
        {
            found = meant(word, all, me).map(|fits| (fits, what.trim_matches(gap)));
        }
    }
    let (fits, what) = found?;
    match fits[..] {
        // Said here about here.
        _ if fits.iter().any(|one| one.id == me) => None,
        [] => None,
        [one] => Some(Elsewhere::To(one.clone(), what.to_owned())),
        _ => Some(Elsewhere::Which(
            fits.iter().map(|one| one.name.clone()).collect(),
        )),
    }
}

/// What the user wants with a file of theirs: from another computer, or to it.
#[derive(Debug, PartialEq)]
pub struct Errand {
    pub comes: bool,
    pub what: String,
    /// The computers that fit: one, or the user is asked.
    pub with: Vec<Computer>,
}

/// "Bring the invoice PDF from my PC", "send budget.xlsx to my Mac",
/// "পিসি থেকে ইনভয়েস আনো". Only with "my" or a computer's own name.
pub fn errand(request: &str, all: &[Computer], me: &str) -> Option<Errand> {
    if all.len() < 2 {
        return None;
    }
    let small = request
        .trim()
        .trim_end_matches(['.', '!', '।', '?'])
        .to_lowercase();
    let small = small.strip_prefix("please ").unwrap_or(&small);
    let small = small.strip_suffix(" please").unwrap_or(small);
    let (comes, what, place, mine) = said(small)?;
    let place = place.trim();
    let fits = ["", "তে", "ে"]
        .iter()
        .find_map(|end| meant(&format!("{place}{end}"), all, me))?;
    let named = fits.iter().any(|one| one.name.to_lowercase() == place);
    let usual = ["mac", "windows", "linux"].contains(&place);
    let with: Vec<Computer> = fits
        .into_iter()
        .filter(|one| one.id != me)
        .cloned()
        .collect();
    let what = what.trim().to_owned();
    let fine = (mine || (named && !usual)) && !what.is_empty() && !with.is_empty();
    fine.then_some(Errand { comes, what, with })
}

/// Whether it comes, what, which computer, and whether "my" was said.
fn said(small: &str) -> Option<(bool, &str, &str, bool)> {
    const BRINGS: [&str; 7] = [
        "bring ",
        "get ",
        "fetch ",
        "copy ",
        "grab ",
        "take ",
        "download ",
    ];
    const SENDS: [&str; 4] = ["send ", "copy ", "put ", "give "];
    let after = |verbs: &[&str]| {
        let rest = verbs.iter().find_map(|verb| small.strip_prefix(verb))?;
        Some(rest.strip_prefix("me ").unwrap_or(rest))
    };
    let place = |place| -> (&str, bool) {
        let my = str::strip_prefix(place, "my ").or_else(|| str::strip_prefix(place, "the other "));
        match my {
            Some(_) if place.starts_with("the ") => (&place[4..], true),
            Some(rest) => (rest, true),
            None => (place.strip_prefix("the ").unwrap_or(place), false),
        }
    };
    if let Some((what, from)) = after(&BRINGS).and_then(|rest| rest.rsplit_once(" from ")) {
        let (place, mine) = place(from);
        return Some((true, what, place, mine));
    }
    if let Some((what, to)) = after(&SENDS).and_then(|rest| rest.rsplit_once(" to ")) {
        let (place, mine) = place(to);
        return Some((false, what, place, mine));
    }
    let rest = small.strip_prefix("আমার ").unwrap_or(small);
    if let Some((place, what)) = rest.split_once(" থেকে ") {
        let ends = [
            "নিয়ে আসো",
            "নিয়ে এসো",
            "নিয়ে আসুন",
            "আনো",
            "আনুন",
            "এনে দাও",
            "দাও",
            "দিন",
        ];
        let what = ends.iter().find_map(|end| what.strip_suffix(end))?;
        return Some((true, what, place, true));
    }
    let ends = [" পাঠিয়ে দাও", " পাঠাও", " পাঠান", " রাখো"];
    let rest = ends.iter().find_map(|end| small.strip_suffix(end))?;
    let (what, place) = rest.rsplit_once(' ')?;
    let what = what.strip_suffix("আমার").unwrap_or(what);
    Some((false, what, place, true))
}

/// What the cloud says about its computers.
pub(super) fn computers(now: &Value) -> Vec<Computer> {
    let text = |one: &Value, name: &str| one[name].as_str().unwrap_or_default().to_owned();
    let all = now["computers"].as_array().into_iter().flatten();
    all.map(|one| Computer {
        id: text(one, "id"),
        name: text(one, "name"),
        kind: text(one, "kind"),
        on: one["on"] == true,
        files: one["files"] == true,
        seen: one["seen"] == true,
        steered: one["steered"] == true,
    })
    .collect()
}

impl State {
    /// What the cloud said of itself and its computers.
    pub(super) fn hears(&mut self, now: &Value) {
        if let Some(me) = now["me"].as_str() {
            self.me = me.into();
            self.computers = computers(now);
        }
    }
}

impl Cloud {
    /// This computer's name in the cloud.
    pub(super) fn me(&self) -> String {
        match &self.lock().me {
            me if me.is_empty() => FIRST.into(),
            me => me.clone(),
        }
    }

    // ---- Coming in ----

    /// A code for another computer. What it gives is typed there.
    pub fn add_computer(&self) -> Result<Value, String> {
        let (code, secret, minutes) = self.offer()?;
        let line = written(&self.address().unwrap_or_default(), &code, &secret).ok_or(OLD)?;
        Ok(json!({"line": line, "minutes": minutes}))
    }

    /// The code, the half the cloud does not see, and how long they last.
    pub(crate) fn offer(&self) -> Result<(String, String, Value), String> {
        self.ring()?;
        let made = self.call("link/new", Some(json!({"for": "computer"})))?;
        let code = made["code"].as_str().unwrap_or_default().to_owned();
        let secret = half()?;
        self.lock().offered = Some((secret.clone(), code.clone()));
        Ok((code, secret, made["minutes"].clone()))
    }

    /// The user compared the numbers and clicked.
    pub fn let_in(&self, id: &str, yes: bool) -> Result<(), String> {
        let mut said = json!({"id": id, "yes": yes});
        if yes {
            let offered = self.lock().offered.clone();
            let (secret, code) = offered.ok_or("That code is over. Make a new one.")?;
            said["sealed"] = ring::for_typed(&self.ring()?, &secret, &code)?.into();
        }
        self.call("link/in", Some(said))?;
        self.lock().offered = None;
        self.look();
        Ok(())
    }

    /// Ask to come into the bridge the code is from.
    pub fn join(self: &Arc<Self>, text: &str) -> Result<(), String> {
        let (address, code, secret) = read(text).ok_or(NO_CODE)?;
        let (turn, key, id) = self.knock(&address, &code, &secret)?;
        let cloud = self.clone();
        std::thread::spawn(move || {
            let done = cloud.wait_in(&address, &key, &id, turn);
            let mut state = cloud.lock();
            if state.joining.as_ref().is_some_and(|one| one.turn == turn) {
                state.joining = None;
                state.problem = done.err().unwrap_or_default();
            }
        });
        Ok(())
    }

    /// The code is used. Gives this turn, and the key and the name of this
    /// computer there.
    pub(crate) fn knock(
        &self,
        address: &str,
        code: &str,
        secret: &str,
    ) -> Result<(u32, String, String), String> {
        let system = &*self.system;
        if settings::private(system) {
            return Err(settings::PRIVATE.into());
        }
        if self.is_on() || self.lock().doing {
            return Err("This computer has a cloud already.".into());
        }
        let body = json!({"code": code, "kind": kind(system)});
        let reply = self
            .wire
            .send(&Ask::json(format!("{address}/link/use"), &body))
            .map_err(|_| "Your cloud did not answer. Is the internet on, and the code right?")?;
        let said = reply.json().unwrap_or_default();
        let text = |name: &str| said[name].as_str().unwrap_or_default().to_owned();
        let (id, key, number) = (text("id"), text("key"), text("number"));
        if !reply.ok() {
            let why = Some(text("why")).filter(|why| !why.is_empty());
            return Err(why.unwrap_or_else(|| "No cloud of Mikuda is there.".into()));
        }
        if id.is_empty() || key.len() < 32 || number.len() != 6 {
            return Err("That was a code for a phone. Press \"Add a computer\" there.".into());
        }
        let mut state = self.lock();
        state.turns += 1;
        let turn = state.turns;
        state.joining = Some(Joining {
            number,
            secret: secret.into(),
            code: code.into(),
            turn,
        });
        state.problem.clear();
        Ok((turn, key, id))
    }

    /// Until the user let it in there, said no, or ten minutes went by.
    pub(crate) fn wait_in(
        &self,
        address: &str,
        key: &str,
        id: &str,
        turn: u32,
    ) -> Result<(), String> {
        let system = &*self.system;
        let start = system.now();
        let drop_out = || {
            let gone = Ask::json(format!("{address}/devices/drop"), &json!({ "id": id }));
            let _ = self.wire.send(&gone.signed(key));
        };
        let sealed = loop {
            let ask = Ask::get(format!("{address}/link/wait")).signed(key);
            let said = self.wire.send(&ask).ok().filter(|reply| reply.ok());
            let said = said.and_then(|reply| reply.json()).unwrap_or_default();
            if self
                .lock()
                .joining
                .as_ref()
                .is_none_or(|one| one.turn != turn)
            {
                // Cancelled here: it does not stay in the list there.
                if said["state"] == "in" {
                    drop_out();
                }
                return Ok(());
            }
            match said["state"].as_str() {
                Some("in") => break said["sealed"].as_str().unwrap_or_default().to_owned(),
                Some("no") => return Err("The other computer did not let this one in.".into()),
                _ if system.now().saturating_sub(start) > WAITS => {
                    return Err("Nobody let this computer in. Make a new code.".into());
                }
                _ => system.sleep(BETWEEN),
            }
        };
        // Only the computer the line was typed from can lock these. So this is
        // its bridge, and nobody else's.
        let typed = self.lock();
        let (secret, code) = typed
            .joining
            .as_ref()
            .map(|one| (one.secret.clone(), one.code.clone()))
            .unwrap_or_default();
        drop(typed);
        let Some(keys) = ring::from_typed(&sealed, &secret, &code) else {
            drop_out();
            return Err(
                "The line was not typed right, or it is not your bridge. Make a new \
                        code."
                    .into(),
            );
        };
        ring::keep(system, Some(&keys))?;
        let kept = json!({"owner": key, "token": "", "id": id});
        system.keep_secret(SECRET, Some(&kept.to_string()))?;
        host::Host::forget(system);
        let mut state = self.lock();
        state.host = host::Host::default();
        state.me = id.into();
        drop(state);
        settings::set(system, &[(ON, Some(address.into()))])
    }

    pub fn join_cancel(&self) {
        self.lock().joining = None;
    }

    pub(super) fn joining_number(state: &State) -> Option<&str> {
        state.joining.as_ref().map(|one| one.number.as_str())
    }

    // ---- In it ----

    /// A file the user wants from another computer, or there.
    pub fn file_errand(&self, request: &str) -> Option<Errand> {
        let me = self.me();
        let all = self.is_on().then(|| self.lock().computers.clone())?;
        errand(request, &all, &me)
    }

    pub fn rename(&self, id: &str, name: &str) -> Result<(), String> {
        self.call("devices/rename", Some(json!({"id": id, "name": name})))?;
        self.look();
        Ok(())
    }

    /// Jobs for any computer go to this one first.
    pub fn first(&self, id: &str) -> Result<(), String> {
        self.call("devices/first", Some(json!({ "id": id })))?;
        self.look();
        Ok(())
    }

    /// Whether this computer holds the Cloudflare key.
    pub(super) fn sets_up(&self) -> bool {
        self.keys().is_some_and(|(_, token)| !token.is_empty())
    }

    /// Only this computer goes; the cloud and the others stay.
    pub fn leave(&self) -> Result<(), String> {
        let gone = self.call("devices/drop", Some(json!({"id": self.me()})));
        self.forget_all()?;
        self.lock().left = None;
        gone.map(drop).map_err(|_| {
            "This computer left. Your cloud did not hear it: remove it from the list on another \
             computer too."
                .into()
        })
    }

    /// It was removed from another computer: nothing of the bridge works
    /// here any more.
    pub(super) fn was_removed(&self) {
        let begun = self.lock().host.works();
        let _ = self.forget_all();
        let mut state = self.lock();
        state.left = Some(begun);
        state.problem = REMOVED.into();
    }

    /// Said once, and work for the bridge ends.
    pub(super) fn say_removed(&self, story: &Story, guard: &Guard) {
        let left = self.lock().left.take();
        if let Some(begun) = left {
            if begun {
                guard.stop();
            }
            story.add(Who::Note, REMOVED, None);
        }
    }

    // ---- "On my PC" ----

    pub fn elsewhere(&self, request: &str) -> Option<Elsewhere> {
        if !self.is_on() {
            return None;
        }
        let me = self.me();
        elsewhere(request, &self.lock().computers, &me)
    }

    /// Give it to that computer. It waits there for a click, or for what the
    /// user allowed there.
    pub fn send_to(&self, to: &Computer, what: &str) -> Result<(), String> {
        if settings::private(&*self.system) {
            return Err(settings::PRIVATE.into());
        }
        let job = json!({"kind": "pc", "what": what, "for": to.id, "id": super::random(8)});
        self.call("jobs", Some(job)).map(drop)
    }

    /// Keys of phones that are no longer linked go here too, also when
    /// another computer unlinked them.
    pub(super) fn tidy_keys(&self, devices: &Value) {
        let Some(all) = devices.as_array().filter(|all| !all.is_empty()) else {
            return;
        };
        let ids: Vec<&str> = all.iter().filter_map(|one| one["id"].as_str()).collect();
        screen::keep_only(&*self.system, &ids);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(id: &str, name: &str, kind: &str) -> Computer {
        let text = str::to_owned;
        let (id, name, kind) = (text(id), text(name), text(kind));
        Computer {
            id,
            name,
            kind,
            on: true,
            files: true,
            seen: true,
            steered: true,
        }
    }

    #[test]
    fn a_code_is_short_and_leads_only_to_a_cloud_of_mikuda() {
        let address = "https://mikuda-home.m12ab.workers.dev";
        let line = written(address, "abcdefgh2345", "jkmnpqrs6789").unwrap();
        assert_eq!(line, "m12ab/abcd-efgh-2345-jkmn-pqrs-6789");
        let own = str::to_owned;
        let both = Some((own(address), own("abcdefgh2345"), own("jkmnpqrs6789")));
        let fresh = half().unwrap();
        assert!(fresh.len() == 12 && fresh != half().unwrap());
        assert_eq!(read(&line), both);
        assert_eq!(read(" M12AB/ABCD EFGH 2345 JKMN PQRS 6789 "), both);
        for bad in [
            "",
            "m12ab",
            "m12ab/abcd-efgh-2345",
            "evil.example/abcd-efgh-2345-jkmn-pqrs-6789",
            "a@b/abcd-efgh-2345-jkmn-pqrs-6789",
            "https://evil.example/abcd-efgh-2345-jkmn-pqrs-6789",
            "m12ab/abcd-efgh-2345-jkmn-pqrs-678/",
        ] {
            assert_eq!(read(bad), None, "{bad}");
        }
        // An older cloud gives a long one.
        assert_eq!(written(address, &"a".repeat(32), "x"), None);
        assert_eq!(written("https://other.example", "abcdefgh2345", "x"), None);
    }

    #[test]
    fn a_request_goes_to_the_computer_that_is_named() {
        let all = [one("a", "Mac", "mac"), one("b", "Windows PC", "windows")];
        let to = |said: &str, me: &str| match elsewhere(said, &all, me) {
            Some(Elsewhere::To(to, what)) => format!("{}: {what}", to.id),
            Some(Elsewhere::Which(_)) => "which".into(),
            None => String::new(),
        };
        for said in [
            "On my PC, open YouTube",
            "open YouTube on my pc.",
            "on my windows pc open YouTube",
            "on the other computer: open YouTube",
        ] {
            assert_eq!(to(said, "a"), "b: open YouTube", "{said}");
        }
        assert_eq!(to("পিসিতে ইউটিউব খোলো", "a"), "b: ইউটিউব খোলো");
        assert_eq!(to("আমার ম্যাকে ইউটিউব খোলো", "b"), "a: ইউটিউব খোলো");
        assert_eq!(to("open mail on my mac", "b"), "a: open mail");
        // Said here about here, and what is no order for another computer.
        for said in [
            "on my mac, open mail",
            "how do i take a screenshot on my pc",
            "remind me to clean up on my pc",
            "open chrome",
            "play music on windows",
            "on my pc",
            "open the article on my pcs",
            "what is on my mac",
        ] {
            assert_eq!(to(said, "a"), "", "{said}");
        }
        assert_eq!(elsewhere("on my pc, open x", &all[..1], "a"), None);
    }

    #[test]
    fn with_two_that_fit_it_asks_and_a_name_decides() {
        let all = [
            one("a", "Mac", "mac"),
            one("b", "Shop", "windows"),
            one("c", "Home box", "linux"),
        ];
        let names = vec!["Shop".to_owned(), "Home box".to_owned()];
        assert_eq!(
            elsewhere("open mail on my pc", &all, "a"),
            Some(Elsewhere::Which(names))
        );
        let shop = Some(Elsewhere::To(all[1].clone(), "open mail".into()));
        assert_eq!(elsewhere("open mail on shop", &all, "a"), shop);
        assert_eq!(elsewhere("On my shop, open mail", &all, "a"), shop);
        // At the shop, "my PC" is this one.
        assert_eq!(elsewhere("open mail on my pc", &all, "b"), None);
    }

    #[test]
    fn a_file_is_wanted_from_another_computer_or_there() {
        let all = [
            one("a", "Mac", "mac"),
            one("b", "Windows PC", "windows"),
            one("c", "Shop", "linux"),
        ];
        let to = |said: &str, me: &str| {
            errand(said, &all, me).map(|one| {
                let with: Vec<&str> = one.with.iter().map(|one| one.id.as_str()).collect();
                let way = if one.comes { "from" } else { "to" };
                format!("{} {way} {}", one.what, with.join(""))
            })
        };
        for (said, me, done) in [
            (
                "Bring the invoice PDF from my Windows PC",
                "a",
                "the invoice pdf from b",
            ),
            (
                "please get me budget.xlsx from my mac.",
                "b",
                "budget.xlsx from a",
            ),
            ("bring the invoice from my pc", "a", "the invoice from bc"),
            ("fetch plan.txt from shop", "a", "plan.txt from c"),
            ("send photo.jpg to my mac", "b", "photo.jpg to a"),
            ("copy my cv from the other computer", "b", "my cv from ac"),
            ("আমার পিসি থেকে ইনভয়েস আনো", "c", "ইনভয়েস from b"),
            ("ম্যাক থেকে ইনভয়েস নিয়ে আসো", "b", "ইনভয়েস from a"),
            ("ইনভয়েস ম্যাকে পাঠাও", "b", "ইনভয়েস to a"),
        ] {
            assert_eq!(to(said, me).as_deref(), Some(done), "{said}");
        }
        for said in [
            "send the report to Rafi",
            "get news from windows",
            "copy the text from the page",
            "bring from my mac",
            "send hello to my brother",
            "ডিম থেকে বাচ্চা আনো",
            "রাফিকে মেইল পাঠাও",
        ] {
            assert_eq!(to(said, "b"), None, "{said}");
        }
        assert_eq!(to("bring a.txt from my mac", "a"), None, "it is here");
        assert_eq!(errand("bring a from my pc", &all[..1], "a"), None);
    }
}
