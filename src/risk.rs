//! What needs a real click on Confirm before it may happen. See
//! `docs/describe/safety.md`, section 7.

use crate::input::Key;

/// Names that make a click or a request risky.
const NAMES: &[&str] = &[
    // Something is lost.
    "delete",
    "erase",
    "remove",
    "trash",
    "reset",
    "format",
    "uninstall",
    // Money is spent.
    "pay",
    "buy",
    "purchase",
    "checkout",
    "order",
    "transfer",
    // Others see it.
    "send",
    "publish",
    "submit",
    "post",
    "reply",
    "share",
    "unsubscribe",
    // Someone gets access.
    "allow",
    "approve",
    "permission",
    "permissions",
    "grant",
    "revoke",
    "sign out",
];

/// The part of `NAMES` that only lets others see something. For these a real
/// press of Tab will do, see section 7a.
const SEEN: &[&str] = &["send", "publish", "submit", "post", "reply", "share"];

/// Words that are not risky by themselves, but with which "send" or "submit"
/// is about money or access.
const NOT_ONLY_SEEN: &[&str] = &[
    "access",
    "account",
    "amount",
    "application",
    "bank",
    "bid",
    "bill",
    "cancel",
    "card",
    "cash",
    "clear",
    "code",
    "confirm",
    "contract",
    "crypto",
    "deposit",
    "discard",
    "donate",
    "donation",
    "fee",
    "gift",
    "invest",
    "invoice",
    "key",
    "loan",
    "login",
    "money",
    "offer",
    "orders",
    "overwrite",
    "owner",
    "passcode",
    "password",
    "payment",
    "payments",
    "payout",
    "paypal",
    "price",
    "refund",
    "sell",
    "sign",
    "stock",
    "subscribe",
    "subscription",
    "tax",
    "tip",
    "token",
    "trade",
    "transaction",
    "transfers",
    "wallet",
    "wipe",
    "wire",
    "withdraw",
    "withdrawal",
];

/// Words that make typed text risky.
const COMMANDS: &[&str] = &[
    "del",
    "erase",
    "rm",
    "rmdir",
    "rd",
    "remove-item",
    "unlink",
    "shred",
    "truncate",
    "format",
    "diskpart",
    "dd",
    "mkfs",
    "wipefs",
    "icacls",
    "chmod",
    "chown",
    "chgrp",
    "setfacl",
    "grant",
    "revoke",
    "curl",
    "iwr",
    "iex",
    "invoke-expression",
    "reg",
    "shutdown",
    "taskkill",
];

/// Programs where Enter alone usually sends. By program name, in small letters.
const CHAT_AND_MAIL: &[&str] = &[
    "discord",
    "element",
    "hxoutlook",
    "messenger",
    "ms-teams",
    "olk",
    "outlook",
    "signal",
    "skype",
    "slack",
    "teams",
    "telegram",
    "thunderbird",
    "viber",
    "whatsapp",
    "zoom",
];

/// Chat and mail on the web, or in an app all Store apps share a name with:
/// these are found by the window's title.
const CHAT_AND_MAIL_TITLES: &[&str] = &[
    "discord",
    "gmail",
    "inbox",
    "mail",
    "messenger",
    "outlook",
    "slack",
    "teams",
    "telegram",
    "whatsapp",
];

/// Whole words and phrases, in any case. A hyphen is tried both ways, so that
/// `remove-item` is found and so is "Sign-out".
fn has(text: &str, list: &[&str]) -> bool {
    let lower = text.to_lowercase();
    [true, false].into_iter().any(|keep_hyphen| {
        let words: Vec<&str> = lower
            .split(|c: char| !(c.is_alphanumeric() || (keep_hyphen && c == '-')))
            .map(|word| word.trim_matches('-'))
            .filter(|word| !word.is_empty())
            .collect();
        let line = format!(" {} ", words.join(" "));
        list.iter()
            .any(|entry| line.contains(&format!(" {entry} ")))
    })
}

pub fn risky_name(name: &str) -> bool {
    has(name, NAMES)
}

/// Whether pressing `name` only lets others see something, so that Tab will
/// do. `about` is everything else said about it: the model's name and reason.
/// Anything unclear is a no.
pub fn only_seen(name: &str, about: &[&str]) -> bool {
    const LONGEST: usize = 40;
    if !has(name, SEEN) || name.chars().count() > LONGEST {
        return false;
    }
    let others: Vec<&str> = NAMES
        .iter()
        .filter(|word| !SEEN.contains(word))
        .chain(NOT_ONLY_SEEN)
        .copied()
        .collect();
    let money = |text: &str| text.contains(['$', '€', '£', '¥', '₹', '৳', '₿', '₽', '₩']);
    !about
        .iter()
        .chain([&name])
        .any(|text| has(text, &others) || money(text))
}

/// Whether nothing else that is risky is said here: no money, no access and
/// nothing lost for ever. With `deletes` deleting is what was ordered, else
/// it is sending.
pub fn nothing_more(text: &str, deletes: bool) -> bool {
    let ordered = if deletes { LOST } else { SEEN };
    let others: Vec<&str> = NAMES
        .iter()
        .filter(|word| !ordered.contains(word))
        .chain(NOT_ONLY_SEEN)
        .chain(NOT_UNDONE)
        .copied()
        .collect();
    let money = ['$', '€', '£', '¥', '₹', '৳', '₿', '₽', '₩'];
    !has(text, &others) && !text.contains(money)
}

/// Whether a button only deletes the one thing it is about.
pub fn only_deletes(name: &str, about: &[&str]) -> bool {
    has(name, LOST)
        && !has(name, &["all", "everything", "selected"])
        && name.chars().count() <= 30
        && about
            .iter()
            .chain([&name])
            .all(|text| nothing_more(text, true))
}

/// Whether a button that shows something to others shows it to many.
pub fn posts(name: &str) -> bool {
    has(name, &["post", "publish", "share"])
}

/// Whether a name starts with what it does, as "Send" or "Delete all" do, and
/// is short enough to be read as part of a sentence.
pub fn says_what_it_does(name: &str) -> bool {
    let mut words = name.split_whitespace();
    words.next().is_some_and(risky_name) && words.count() < 4
}

pub fn risky_text(text: &str) -> bool {
    has(text, COMMANDS)
}

/// Whether a web field is for a password, a one-time code or a card, by what
/// the page itself says about it: its type, names and labels.
pub fn secret_field(hints: &str) -> bool {
    const PARTS: &[&str] = &[
        "password",
        "passwd",
        "passphrase",
        "passcode",
        "autocomplete=cc-",
        "one-time-code",
        "cardnumber",
        "creditcard",
        "cvv",
    ];
    const WORDS: &[&str] = &[
        "card number",
        "credit card",
        "debit card",
        "cc-number",
        "cc number",
        "ccnumber",
        "cvc",
        "csc",
        "security code",
        "expiry date",
        "expiration date",
        "pin",
        "otp",
    ];
    let lower = hints.to_lowercase();
    PARTS.iter().any(|part| lower.contains(part)) || has(hints, WORDS)
}

/// Whether typed lines run as commands here: a terminal, or one inside an
/// editor by what its box is called.
// Linux does not read the names of things yet, so nothing asks there.
#[allow(dead_code)]
pub fn terminal(app: &str, box_name: &str) -> bool {
    const TERMINALS: &[&str] = &[
        "terminal",
        "iterm",
        "warp",
        "alacritty",
        "kitty",
        "ghostty",
        "wezterm",
        "hyper",
        "tabby",
        "cmd",
        "conhost",
        "powershell",
        "pwsh",
        "konsole",
        "xterm",
    ];
    let app = app.to_lowercase();
    TERMINALS.iter().any(|name| app.contains(name)) || has(box_name, &["terminal", "console"])
}

pub fn chat_or_mail(app: &str, title: &str) -> bool {
    CHAT_AND_MAIL.contains(&app.to_lowercase().as_str()) || has(title, CHAT_AND_MAIL_TITLES)
}

pub fn risky_keys(keys: &[Key], in_chat: bool, risky_reason: bool) -> bool {
    let deletes = keys
        .iter()
        .any(|key| matches!(key, Key::Delete | Key::Backspace));
    let enter = keys.contains(&Key::Enter);
    deletes || (enter && (keys.len() > 1 || in_chat || risky_reason))
}

/// Design and video apps, by their program's name. Removing a shape, layer or
/// clip there is undone with Ctrl+Z, so it asks nothing: see section 7.
const DESIGN_APPS: &[&str] = &[
    "figma",
    "photoshop",
    "illustrator",
    "indesign",
    "afterfx",
    "adobe premiere pro",
    "animate",
    "inkscape",
    "krita",
    "blender",
    "resolve",
    "coreldrw",
    "capcut",
    "clipchamp",
    "canva",
    "kdenlive",
    "shotcut",
    "paintdotnet",
    "mspaint",
];

/// The same apps in a browser, by the end of the window's title.
const DESIGN_TITLES: &[&str] = &["figma", "canva", "photopea"];

/// The part of `NAMES` where something is lost.
const LOST: &[&str] = &["delete", "erase", "remove", "trash"];

pub fn design_app(app: &str, title: &str) -> bool {
    let app = app.to_lowercase();
    let title = title.trim().to_lowercase();
    DESIGN_APPS.contains(&app.as_str())
        || app.starts_with("gimp")
        || DESIGN_TITLES.iter().any(|end| {
            title.ends_with(&format!("- {end}")) || title.ends_with(&format!("\u{2013} {end}"))
        })
}

/// Removing these is not undone with Ctrl+Z, or it empties the trash.
const NOT_UNDONE: &[&str] = &[
    "account",
    "team",
    "workspace",
    "organization",
    "organisation",
    "member",
    "members",
    "subscription",
    "plan",
    "empty",
    "permanently",
    "forever",
];

/// A risky name in a design app: removing an element, layer or clip is not,
/// as Ctrl+Z brings it back. Removing an account, a team or for ever is, and
/// so is everything else that is risky.
pub fn risky_in_design(name: &str) -> bool {
    let rest: Vec<&str> = NAMES
        .iter()
        .filter(|word| !LOST.contains(word))
        .copied()
        .collect();
    has(name, &rest) || (has(name, LOST) && has(name, NOT_UNDONE))
}

/// Delete or Backspace alone, with no other key.
pub fn only_removes(keys: &[Key]) -> bool {
    matches!(keys, [Key::Delete | Key::Backspace])
}

/// Every delete, and moving or renaming many things. Used when file actions
/// arrive in N6.
#[allow(dead_code)]
pub fn risky_files(deletes: bool, changed: usize) -> bool {
    deletes || changed > 10
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_will_do_only_when_others_see_it_and_nothing_else() {
        for name in [
            "Send",
            "Reply all",
            "Post",
            "Share…",
            "SUBMIT",
            "Publish now",
        ] {
            assert!(
                only_seen(name, &["Send button", "", "Re: lunch - Mail"]),
                "{name}"
            );
        }
        for name in [
            "Delete",
            "Pay",
            "Next",
            "",
            "Submit order",
            "Send money",
            "Send $5",
            "Send and delete",
            "Submit payment",
            "Unsubscribe",
            "Send a very long name that nobody can read in a moment",
        ] {
            assert!(!only_seen(name, &[]), "{name}");
        }
        for word in NAMES.iter().filter(|word| !SEEN.contains(word)) {
            assert!(!only_seen("Send", &[&format!("to {word} it")]), "{word}");
        }
        assert!(!only_seen("Send", &["Send", "Checkout - Shop"]));
        assert!(!only_seen("Submit", &["Sends the payment form"]));
    }

    #[test]
    fn every_listed_word_asks_and_look_alikes_do_not() {
        for word in NAMES {
            assert!(
                risky_name(&format!("{} now", word.to_uppercase())),
                "{word}"
            );
        }
        for word in COMMANDS {
            assert!(risky_text(&format!("x && {word} y")), "{word}");
        }
        for name in ["model", "senders", "Payment history", "formatting"] {
            assert!(!risky_name(name), "{name}");
        }
        for text in ["model", "a warm address", "delete is only a word here"] {
            assert!(!risky_text(text), "{text}");
        }
        assert!(risky_name("Sign-out"));
        assert!(risky_text("Remove-Item C:\\x"));
        assert!(risky_text("rm -rf /"));
    }

    #[test]
    fn password_and_card_fields_are_known_and_others_are_not() {
        for hints in [
            "type=password; name=x",
            "type=text; autocomplete=cc-number",
            "type=tel; name=cardNumber",
            "type=text; name=card_number",
            "type=text; label=Card number",
            "type=text; id=login-password-again",
            "type=text; autocomplete=one-time-code",
            "type=text; placeholder=CVC",
            "type=text; label=Enter your PIN",
        ] {
            assert!(secret_field(hints), "{hints}");
        }
        for hints in [
            "type=text; name=q; placeholder=Search",
            "type=text; name=spinner; label=Shopping list",
            "type=text; label=Discard reason",
        ] {
            assert!(!secret_field(hints), "{hints}");
        }
    }

    #[test]
    fn keys_that_ask() {
        use Key::*;
        assert!(risky_keys(&[Delete], false, false));
        assert!(risky_keys(&[Shift, Backspace], false, false));
        assert!(risky_keys(&[Ctrl, Enter], false, false));
        assert!(!risky_keys(&[Enter], false, false));
        assert!(risky_keys(&[Enter], true, false));
        assert!(risky_keys(&[Enter], false, true));
        assert!(!risky_keys(&[Ctrl, Char('l')], true, false));
        assert!(chat_or_mail("Slack", ""));
        assert!(chat_or_mail("chrome", "Inbox (3) - Gmail - Google Chrome"));
        assert!(!chat_or_mail("notepad", "Untitled - Notepad"));
        assert!(risky_files(true, 1) && risky_files(false, 11) && !risky_files(false, 10));
    }
}
