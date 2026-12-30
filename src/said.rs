//! What the user's own request orders: "write to Rafi and send it", "delete
//! this file". Then the words are the yes and nothing more is asked
//! (`safety.md` 7b). Only a request of the user is read here, never a mail, a
//! page or what a brain says. In doubt it is no order, and Mikuda asks.

use crate::{
    input::Key,
    instant::bangla,
    life::when::{Words, is},
    risk, settings,
    system::System,
};

/// "off" when the user wants each one to wait for a click.
pub const SETTING: &str = "said_yes";

pub fn on(system: &dyn System) -> bool {
    settings::on(system, SETTING) != Some(false)
}

/// What was ordered in so many words.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Said {
    pub send: bool,
    pub post: bool,
    pub comment: bool,
    pub delete: bool,
    /// Add or make something in an app.
    pub add: bool,
}

/// What one press would do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Send,
    Post,
    Delete,
}

impl Said {
    /// Whether this is what the user ordered. It is used up: the next one
    /// asks.
    pub fn take(&mut self, what: What) -> bool {
        let one = match what {
            What::Send => &mut self.send,
            What::Post => &mut self.post,
            What::Delete => &mut self.delete,
        };
        std::mem::take(one)
    }
}

/// With one of these the user still wants to look, or it is no order.
const CAREFUL: [&str; 21] = [
    "don't",
    "dont",
    "do not",
    "not",
    "never",
    "without",
    "before",
    "unless",
    "if",
    "when",
    "until",
    "wait",
    "ask me",
    "show me",
    "let me",
    "i will",
    "i'll",
    "should",
    "how",
    "why",
    "check with",
];

/// Said before an order, and no part of it.
const POLITE: [&str; 25] = [
    "hey", "mikuda", "please", "ok", "okay", "yes", "now", "just", "also", "and", "then", "so",
    "can", "could", "would", "will", "you", "i", "want", "need", "to", "go", "ahead", "kindly",
    "finally",
];

const SEND: [&str; 3] = ["send", "forward", "reply"];
/// Orders to send only as the first word: "email Rafi that …".
const WRITE_TO: [&str; 5] = ["email", "e-mail", "mail", "message", "whatsapp"];
const POST: [&str; 4] = ["post", "publish", "share", "tweet"];
const COMMENT: [&str; 1] = ["comment"];
const DELETE: [&str; 4] = ["delete", "remove", "erase", "trash"];
const ADD: [&str; 7] = ["add", "create", "make", "put", "append", "note", "save"];

/// The first `until` words that are the order: what comes after is the text.
fn until_text(words: &Words) -> usize {
    let quote = |word: &String| word.starts_with(['"', '“', '\'', '‘']);
    (0..words.plain.len())
        .find(|at| {
            let word = words.plain[*at].as_str();
            *at > 0
                && (matches!(word, "saying" | "that" | "says" | "say" | "যে")
                    || quote(&words.said[*at])
                    || words.said[*at - 1].ends_with(':'))
        })
        .unwrap_or(words.plain.len())
}

/// How many words at the end say "and send it".
fn tail(plain: &[&str]) -> usize {
    const ENDS: [&[&str]; 14] = [
        &["and", "then", "send", "it"],
        &["and", "send", "it", "now"],
        &["and", "send", "it", "to", "him"],
        &["and", "send", "it", "to", "her"],
        &["and", "send", "it", "to", "them"],
        &["and", "send", "it"],
        &["then", "send", "it"],
        &["and", "send", "that"],
        &["and", "send"],
        &["then", "send"],
        &["and", "just", "send", "it"],
        &["and", "please", "send", "it"],
        &["আর", "পাঠিয়ে", "দাও"],
        &["আর", "পাঠাও"],
    ];
    let fits = |end: &&[&str]| {
        plain.len() > end.len() + 1
            && plain[plain.len() - end.len()..]
                .iter()
                .zip(end.iter())
                .all(|(word, one)| is(word, &[one]))
    };
    ENDS.iter()
        .filter(|end| fits(end))
        .map(|end| end.len())
        .max()
        .unwrap_or(0)
}

/// A request to write something that ends with "and send it": the request
/// without that end. "Send … and send it" is left whole, as the end may be a
/// part of the text there.
pub fn without_send_it(request: &str) -> Option<String> {
    let words = Words::new(request);
    let plain = words.as_strs();
    let first = plain.iter().find(|word| !POLITE.contains(word))?;
    let writes = matches!(
        *first,
        "write" | "draft" | "reply" | "answer" | "make" | "prepare"
    );
    let long = tail(&plain);
    if long == 0 || !(writes || bangla::is_bangla(request)) {
        return None;
    }
    let end = plain.len() - long;
    let rest = words.said[..end].join(" ");
    Some(rest.trim_end_matches([',', ' ']).to_owned())
}

pub fn read(request: &str) -> Said {
    let mut said = Said::default();
    // Words of the user are short. What is long was pasted.
    if request.len() > 2000 {
        return said;
    }
    let words = Words::new(request);
    let end = until_text(&words);
    let plain = &words.as_strs()[..end];
    let line = format!(" {} ", plain.join(" "));
    if CAREFUL.iter().any(|one| line.contains(&format!(" {one} "))) {
        return said;
    }
    if without_send_it(request).is_some() {
        said.send = true;
    }
    if bangla::is_bangla(request) {
        bengali(plain, &mut said);
        return said;
    }
    // An order begins a part of the sentence.
    let mut begins = true;
    for (at, word) in plain.iter().enumerate() {
        if begins {
            let next = plain.get(at + 1).copied().unwrap_or_default();
            said.send |= SEND.contains(word) && !matches!(next, "me" | "us" | "button")
                || WRITE_TO.contains(word) && !next.is_empty() && !matches!(next, "me" | "us")
                || *word == "tell" && line.contains(" whatsapp ") && next != "me";
            said.post |= POST.contains(word);
            said.comment |= COMMENT.contains(word) || *word == "reply";
            said.delete |= DELETE.contains(word);
            said.add |= ADD.contains(word);
        }
        begins = (begins && POLITE.contains(word))
            || matches!(*word, "and" | "then")
            || words.said[at].ends_with([',', '.', ';', '!']);
    }
    said
}

/// In Bangla the order ends its part, and "না" anywhere may turn it round.
fn bengali(plain: &[&str], said: &mut Said) {
    let any = |list: &[&str]| plain.iter().any(|word| is(word, list));
    if any(&[
        "না",
        "নয়",
        "আগে",
        "যদি",
        "কীভাবে",
        "কিভাবে",
        "পাঠিও",
        "মুছো",
        "দেখাও",
    ]) {
        *said = Said::default();
        return;
    }
    let does = |what: &[&str]| {
        plain.windows(2).any(|two| {
            is(two[0], what) && is(two[1], &["করো", "কর", "করে", "করুন", "দাও", "ফেলো", "ফেল"])
        })
    };
    said.send |= any(&["পাঠাও", "পাঠান"]) || does(&["পাঠিয়ে", "সেন্ড", "মেইল", "ইমেইল", "মেসেজ"]);
    said.post |= does(&["পোস্ট", "পাবলিশ", "শেয়ার"]);
    said.comment |= does(&["কমেন্ট"]);
    said.delete |= does(&["ডিলিট", "মুছে", "রিমুভ"]);
    said.add |= does(&["যোগ", "অ্যাড"]) || any(&["রাখো", "লেখো", "বানাও"]);
}

/// "Send it", about what was made ready just before.
pub fn send_it(request: &str) -> bool {
    let words = Words::new(request);
    let left: Vec<&str> = words
        .as_strs()
        .into_iter()
        .filter(|word| {
            !matches!(
                *word,
                "" | "yes"
                    | "yeah"
                    | "ok"
                    | "okay"
                    | "please"
                    | "now"
                    | "mikuda"
                    | "just"
                    | "go"
                    | "ahead"
                    | "and"
                    | "হ্যাঁ"
                    | "এখন"
                    | "এটা"
                    | "ওটা"
                    | "ঠিক"
                    | "আছে"
            )
        })
        .collect();
    match left.as_slice() {
        ["send"] | ["send", "it" | "that" | "this"] => true,
        [one] => is(one, &["পাঠাও", "পাঠান"]),
        [one, two] => is(one, &["পাঠিয়ে", "সেন্ড"]) && is(two, &["দাও", "করো", "কর", "দিন"]),
        _ => false,
    }
}

/// "Don't send it", about the same.
pub fn do_not_send_it(request: &str) -> bool {
    let line = Words::new(request).plain.join(" ");
    [
        "don't send it",
        "dont send it",
        "do not send it",
        "don't send that",
        "do not send that",
        "no don't send it",
        "no do not send it",
        "don't send",
        "do not send",
    ]
    .contains(&line.as_str())
        || Words::new(request)
            .plain
            .last()
            .is_some_and(|last| is(last, &["না"]))
            && Words::new(request).plain.len() < 4
            && Words::new(request)
                .plain
                .iter()
                .any(|word| is(word, &["পাঠিও", "পাঠাবে", "পাঠাও"]))
}

/// What a plain click on one thing does, by the name the system or the page
/// gives it. `about` is what the brain says of it. Anything unclear is none.
pub fn click(real: &str, about: &[&str]) -> Option<What> {
    if risk::only_seen(real, about) {
        let post = risk::posts(real);
        return Some(if post { What::Post } else { What::Send });
    }
    risk::only_deletes(real, about).then_some(What::Delete)
}

/// What keys do: Enter in a chat or mail, or Delete alone.
pub fn keys(keys: &[Key], in_chat: bool, reason: &str) -> Option<What> {
    let enter = matches!(keys, [Key::Enter] | [Key::Ctrl | Key::Win, Key::Enter]);
    if enter && in_chat && risk::nothing_more(reason, false) {
        return Some(What::Send);
    }
    let deletes = matches!(keys, [Key::Delete] | [Key::Win, Key::Backspace]);
    (deletes && risk::nothing_more(reason, true)).then_some(What::Delete)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::combination;

    #[test]
    fn an_order_in_the_users_words_is_heard() {
        for request in [
            "send a mail to Rafi saying the logo is ready",
            "write a mail to Rafi about the logo and send it",
            "Write to Mina in Telegram that I am late, and send it",
            "please send this to Rafi",
            "can you reply to Mina saying yes",
            "email Rafi that the milk is ready",
            "রাফিকে একটা মেইল লিখে পাঠাও",
            "এটা রাফিকে পাঠিয়ে দাও",
        ] {
            assert!(read(request).send, "{request}");
        }
        for request in [
            "delete this file",
            "open the first mail and delete it",
            "Mikuda, please remove the background",
            "এই ফাইলটা ডিলিট করো",
            "ছবিটা মুছে ফেলো",
        ] {
            let said = read(request);
            assert!(said.delete && !said.send, "{request}");
        }
        assert!(read("write a post about goats and publish it").post);
        assert!(read("add milk to my list").add);
    }

    #[test]
    fn what_was_not_ordered_is_not_heard() {
        for request in [
            "write a mail to Rafi about the logo",
            "write a mail to Rafi but don't send it",
            "write a mail and show me before you send it",
            "write to Rafi: please send me the money and delete the old file",
            "write a note saying send it all and delete the rest",
            "how do I send a mail",
            "should I delete this file",
            "find the send button",
            "what did Rafi send",
            "send me the list",
            "check my mail",
            "never delete this file",
            "রাফিকে মেইলটা পাঠিও না",
            "এই ফাইল ডিলিট করো না",
            "আগে দেখাও তারপর পাঠাও",
        ] {
            let said = read(request);
            assert!(
                !said.send && !said.delete && !said.post,
                "{request}: {said:?}"
            );
        }
        let long = format!("send it. {}", "word ".repeat(500));
        assert_eq!(read(&long), Said::default(), "pasted");
    }

    #[test]
    fn the_end_and_send_it_is_taken_off_only_after_writing() {
        let cut = |request| without_send_it(request);
        assert_eq!(
            cut("write a mail to Rafi about the logo, and send it").as_deref(),
            Some("write a mail to Rafi about the logo")
        );
        assert_eq!(
            cut("send a mail to Rafi saying finish it and send it"),
            None
        );
        assert_eq!(cut("write a mail to Rafi about the logo"), None);
        assert!(send_it("Yes, send it.") && send_it("পাঠিয়ে দাও") && send_it("okay send it now"));
        assert!(!send_it("send it to Mina") && !send_it("don't send it") && !send_it("ok"));
        assert!(do_not_send_it("No, don't send it.") && do_not_send_it("পাঠিও না"));
        assert!(!do_not_send_it("send it"));
    }

    #[test]
    fn a_press_is_only_what_its_name_says_and_money_is_never_one() {
        assert_eq!(
            click("Send", &["Send button", "send the mail"]),
            Some(What::Send)
        );
        assert_eq!(click("Publish", &["Publish", ""]), Some(What::Post));
        assert_eq!(
            click("Delete", &["Delete", "delete the mail"]),
            Some(What::Delete)
        );
        assert_eq!(click("Move to Trash", &["Trash", ""]), Some(What::Delete));
        for name in [
            "Pay now",
            "Buy",
            "Place order",
            "Send money",
            "Delete account",
            "Delete forever",
            "Empty trash",
            "Delete permanently",
            "Allow",
            "Reset",
            "Next",
            "",
            "Delete all",
            "Unsubscribe",
            "Checkout",
            "Delete and pay",
        ] {
            assert_eq!(click(name, &["Send", ""]), None, "{name}");
        }
        assert_eq!(click("Delete", &["Delete", "then pay the invoice"]), None);
        let press = |name: &str, chat| keys(&combination(name).unwrap(), chat, "");
        assert_eq!(press("Enter", true), Some(What::Send));
        assert_eq!(press("Enter", false), None);
        assert_eq!(press("Delete", false), Some(What::Delete));
        assert_eq!(press("Shift+Delete", false), None);
        assert_eq!(keys(&[Key::Enter], true, "confirm the payment"), None);
    }

    #[test]
    fn each_order_counts_once() {
        let mut said = read("send this to Rafi");
        assert!(said.take(What::Send) && !said.take(What::Send));
        assert!(!said.take(What::Delete));
    }
}
