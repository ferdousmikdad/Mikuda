//! Several computers in the user's cloud (`safety.md` 12zi): one joins with a
//! code from another and a click there, each has a name, and a request can be
//! meant for one of them.

use std::{sync::Arc, time::Duration};

use serde_json::{Value, json};

use super::{Cloud, ON, SECRET, State, deploy, host, screen};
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
const NO_CODE: &str = "That is no code for a computer. It looks like name/abcd-efgh-jkmn.";

/// This computer asks to come in. The number is shown on both.
pub struct Joining {
    number: String,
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

/// The address and the code in what the user typed. Only a Mikuda cloud's
/// own address: a line from somebody else leads nowhere else.
fn read(text: &str) -> Option<(String, String)> {
    let text = text.trim().to_lowercase();
    let (name, code) = text.split_once('/')?;
    let fine = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
    let code: String = code.chars().filter(|c| !matches!(c, '-' | ' ')).collect();
    let good = (1..=63).contains(&name.len())
        && name.chars().all(fine)
        && code.len() == 12
        && code.chars().all(|c| c.is_ascii_alphanumeric());
    good.then(|| {
        let address = format!("https://{}.{name}.workers.dev", deploy::NAME);
        (address, code)
    })
}

/// The short form of both, for typing on the other computer.
fn written(address: &str, code: &str) -> Option<String> {
    let name = address
        .strip_prefix(&format!("https://{}.", deploy::NAME))
        .and_then(|rest| rest.strip_suffix(".workers.dev"))?;
    let fine = code.len() == 12 && code.chars().all(|c| c.is_ascii_alphanumeric());
    fine.then(|| format!("{name}/{}-{}-{}", &code[..4], &code[4..8], &code[8..]))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Computer {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub on: bool,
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

/// What the cloud says about its computers.
pub(super) fn computers(now: &Value) -> Vec<Computer> {
    let text = |one: &Value, name: &str| one[name].as_str().unwrap_or_default().to_owned();
    let all = now["computers"].as_array().into_iter().flatten();
    all.map(|one| Computer {
        id: text(one, "id"),
        name: text(one, "name"),
        kind: text(one, "kind"),
        on: one["on"] == true,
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
        let made = self.call("link/new", Some(json!({"for": "computer"})))?;
        let code = made["code"].as_str().unwrap_or_default();
        let line = written(&self.address().unwrap_or_default(), code).ok_or(OLD)?;
        Ok(json!({"line": line, "minutes": made["minutes"]}))
    }

    /// The user compared the numbers and clicked.
    pub fn let_in(&self, id: &str, yes: bool) -> Result<(), String> {
        self.call("link/in", Some(json!({"id": id, "yes": yes})))?;
        self.look();
        Ok(())
    }

    /// Ask to come into the bridge the code is from.
    pub fn join(self: &Arc<Self>, text: &str) -> Result<(), String> {
        let (address, code) = read(text).ok_or(NO_CODE)?;
        let (turn, key, id) = self.knock(&address, &code)?;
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
    pub(crate) fn knock(&self, address: &str, code: &str) -> Result<(u32, String, String), String> {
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
        state.joining = Some(Joining { number, turn });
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
        loop {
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
                    let gone = Ask::json(format!("{address}/devices/drop"), &json!({ "id": id }));
                    let _ = self.wire.send(&gone.signed(key));
                }
                return Ok(());
            }
            match said["state"].as_str() {
                Some("in") => break,
                Some("no") => return Err("The other computer did not let this one in.".into()),
                _ if system.now().saturating_sub(start) > WAITS => {
                    return Err("Nobody let this computer in. Make a new code.".into());
                }
                _ => system.sleep(BETWEEN),
            }
        }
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
        }
    }

    #[test]
    fn a_code_is_short_and_leads_only_to_a_cloud_of_mikuda() {
        let address = "https://mikuda-home.m12ab.workers.dev";
        let line = written(address, "abcdefgh2345").unwrap();
        assert_eq!(line, "m12ab/abcd-efgh-2345");
        let both = Some((address.to_owned(), "abcdefgh2345".to_owned()));
        assert_eq!(read(&line), both);
        assert_eq!(read(" M12AB/ABCD EFGH 2345 "), both);
        for bad in [
            "",
            "m12ab",
            "m12ab/abcd",
            "evil.example/abcd-efgh-2345",
            "a@b/abcd-efgh-2345",
            "https://evil.example/abcd-efgh-2345",
            "m12ab/abcd-efgh-234/",
        ] {
            assert_eq!(read(bad), None, "{bad}");
        }
        // An older cloud gives a long one.
        assert_eq!(written(address, &"a".repeat(32)), None);
        assert_eq!(written("https://other.example", "abcdefgh2345"), None);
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
}
