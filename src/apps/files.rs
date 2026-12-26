//! Ways to send that need no server: WhatsApp's own link that opens a chat
//! with the words in it.

use super::wire::query;

/// The number as WhatsApp's link wants it: only digits, with the country.
pub fn digits(phone: &str) -> Option<String> {
    let phone = phone.trim();
    if !phone
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '+' | ' ' | '-' | '(' | ')'))
    {
        return None;
    }
    let digits: String = phone.chars().filter(char::is_ascii_digit).collect();
    let far = phone.starts_with('+') || digits.starts_with("00");
    let digits = digits.strip_prefix("00").unwrap_or(&digits);
    // Without the country it could be another person's number elsewhere.
    (far && (8..=15).contains(&digits.len())).then(|| digits.to_owned())
}

/// The page that opens the chat with these words. The user presses Send there.
pub fn whatsapp(phone: &str, body: &str) -> Result<String, String> {
    let digits = digits(phone).ok_or("That number needs its country, like +880.")?;
    if body.trim().is_empty() || body.len() > 4000 {
        return Err("Those words do not fit in one message.".into());
    }
    Ok(format!(
        "https://wa.me/{digits}?{}",
        query(&[("text", body)])
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_whole_number_opens_a_chat() {
        assert_eq!(
            whatsapp("+880 1711-000000", "Hi & bye").unwrap(),
            format!(
                "https://wa.me/8801711000000?{}",
                query(&[("text", "Hi & bye")])
            )
        );
        assert!(!whatsapp("+8801711000000", "a&b#c").unwrap().contains("a&b"));
        for bad in ["01711000000", "+88", "+8801711000000?x=1", "rafi", ""] {
            assert!(whatsapp(bad, "Hi").is_err(), "{bad}");
        }
        assert!(whatsapp("+8801711000000", " ").is_err());
    }
}
