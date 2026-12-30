//! What the AIs say about how much is left: the limits of a plan, as Claude
//! Code and Codex report them by themselves, and the credit at a service with
//! a key, which is asked only on a click. And a guess of what tokens cost.

use std::sync::{Mutex, OnceLock};

use serde_json::{Value, json};

use crate::{life::Store, system::System};

const FILE: &str = "ai-left.json";
const PRICES: &str = include_str!("prices.tsv");
/// When the list of prices was read.
pub const PRICES_OF: &str = "2026-12-30";

/// How much of one limit is used.
#[derive(Clone, Debug, PartialEq)]
pub struct Limit {
    /// How long its window is, in minutes, when that is known.
    pub minutes: Option<i64>,
    /// 0 to 100, when the AI said it.
    pub used: Option<f64>,
    /// Seconds since 1970.
    pub resets: Option<i64>,
}

/// Seconds, also from what was given in thousandths.
fn seconds(value: &Value) -> Option<i64> {
    let at = value
        .as_i64()
        .or_else(|| value.as_f64().map(|at| at as i64))?;
    Some(if at > 100_000_000_000 { at / 1000 } else { at })
}

/// From a "rate_limit_event" of Claude Code. How much is used is a part of 1.
pub fn of_claude(info: &Value) -> Option<Limit> {
    let kind = info["rateLimitType"].as_str().unwrap_or_default();
    let limit = Limit {
        minutes: match kind {
            "five_hour" => Some(300),
            kind if kind.starts_with("seven_day") => Some(7 * 1440),
            _ => None,
        },
        used: info["utilization"].as_f64().map(|part| part * 100.0),
        resets: seconds(&info["resetsAt"]),
    };
    (limit.used.is_some() || limit.resets.is_some()).then_some(limit)
}

/// From "account/rateLimits/updated" of Codex.
pub fn of_codex(limits: &Value) -> Vec<Limit> {
    ["primary", "secondary"]
        .iter()
        .filter_map(|name| {
            let one = &limits[*name];
            Some(Limit {
                minutes: one["windowDurationMins"].as_i64(),
                used: Some(one["usedPercent"].as_f64()?),
                resets: seconds(&one["resetsAt"]),
            })
        })
        .collect()
}

/// The last thing each AI said, kept over a restart.
pub struct Left {
    store: Store,
    all: Mutex<Vec<Value>>,
}

impl Left {
    pub fn new(system: &dyn System) -> Self {
        let store = Store::new(system, FILE);
        Self {
            all: Mutex::new(store.read()),
            store,
        }
    }

    pub fn all(&self) -> Vec<Value> {
        self.all.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn put(&self, who: &str, kind: Value, new: Value) {
        let mut all = self.all.lock().unwrap_or_else(|e| e.into_inner());
        all.retain(|one| !(one["who"] == who && one["minutes"] == kind));
        all.push(new);
        let _ = self.store.write(all.clone());
    }

    pub fn heard(&self, who: &str, limits: &[Limit], now: u64) {
        for one in limits {
            let new = json!({"who": who, "minutes": one.minutes, "used": one.used,
                             "resets": one.resets, "seen": now});
            self.put(who, json!(one.minutes), new);
        }
    }

    /// Credit in money.
    pub fn credit(&self, who: &str, credit: &Credit, now: u64) {
        let new = json!({"who": who, "minutes": null, "money": credit.left,
                         "spent": credit.month, "unit": credit.unit, "seen": now});
        self.put(who, Value::Null, new);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Credit {
    pub left: Option<f64>,
    /// Spent this month, when the service says it.
    pub month: Option<f64>,
    pub unit: String,
}

/// The answer of openrouter.ai/api/v1/key.
pub fn of_openrouter(answer: &Value) -> Option<Credit> {
    let data = &answer["data"];
    let credit = Credit {
        left: data["limit_remaining"].as_f64(),
        month: data["usage_monthly"].as_f64(),
        unit: "USD".into(),
    };
    (credit.left.is_some() || credit.month.is_some()).then_some(credit)
}

/// The answer of api.deepseek.com/user/balance.
pub fn of_deepseek(answer: &Value) -> Option<Credit> {
    let all = answer["balance_infos"].as_array()?;
    let one = all.iter().find(|one| one["currency"] == "USD");
    let one = one.or_else(|| all.first())?;
    Some(Credit {
        left: Some(one["total_balance"].as_str()?.parse().ok()?),
        month: None,
        unit: one["currency"].as_str()?.into(),
    })
}

type Price = (&'static str, [f64; 3]);

fn prices() -> &'static [Price] {
    static ALL: OnceLock<Vec<Price>> = OnceLock::new();
    ALL.get_or_init(|| {
        PRICES
            .lines()
            .filter(|line| !line.starts_with('#'))
            .filter_map(|line| {
                let mut parts = line.split('\t');
                let name = parts.next()?;
                let mut next = || parts.next()?.parse::<f64>().ok();
                Some((name, [next()?, next()?, next()?]))
            })
            .collect()
    })
}

/// The price of a model by its name: the same name, or the same with a date
/// at its end. `None` when it is not on the list: nothing is guessed then.
fn price(model: &str) -> Option<[f64; 3]> {
    if model.starts_with("free ") {
        return Some([0.0; 3]);
    }
    let name = model.trim().trim_start_matches("models/").to_lowercase();
    let name = name.replace('.', "-");
    let name = match name.as_str() {
        // What Mikuda calls the two models of Claude Code.
        "haiku" => "claude-haiku-5-5",
        "sonnet" => "claude-sonnet-5-5",
        name => name,
    };
    let fits = |listed: &str| {
        let listed = if name.contains('/') {
            listed
        } else {
            listed.split_once('/').map_or(listed, |one| one.1)
        };
        let Some(rest) = name.strip_prefix(listed) else {
            return false;
        };
        let rest = rest.strip_prefix('-').unwrap_or(rest);
        rest.is_empty() || rest.len() >= 4 && rest.chars().all(|c| c.is_ascii_digit() || c == '-')
    };
    let found = prices().iter().filter(|one| fits(one.0));
    found.max_by_key(|one| one.0.len()).map(|one| one.1)
}

/// About how many dollars these tokens cost at the maker's own prices.
pub fn cost(model: &str, read: u64, written: u64, kept: u64) -> Option<f64> {
    let [for_read, for_written, for_kept] = price(model)?;
    let kept = kept.min(read);
    let all =
        (read - kept) as f64 * for_read + written as f64 * for_written + kept as f64 * for_kept;
    Some(all / 1e6)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_price_is_known_or_nothing_is_said() {
        assert!(prices().len() > 300);
        let haiku = price("claude-haiku-5-5").unwrap();
        assert_eq!(price("haiku"), Some(haiku));
        assert_eq!(price("anthropic/claude-haiku-5.5"), Some(haiku));
        assert_eq!(price("claude-haiku-5-5-20260901"), Some(haiku));
        assert_eq!(price("claude-haiku-5-5-turbo"), None);
        assert_eq!(price("my-own-model"), None);
        assert_eq!(price(""), None);
        // A model at home costs nothing, also with a known name.
        assert_eq!(cost("free gpt-oss-20b", 900, 10, 0), Some(0.0));
        // The bigger number is not taken for a date of the smaller one.
        assert_ne!(price("claude-opus-5-5"), price("claude-opus-5"));
        // Read again costs less.
        let full = cost("haiku", 1_000_000, 0, 0).unwrap();
        let kept = cost("haiku", 1_000_000, 0, 1_000_000).unwrap();
        assert!(kept < full && full == haiku[0]);
    }

    #[test]
    fn what_is_left_is_read_as_each_ai_says_it() {
        let info = json!({"status": "allowed", "resetsAt": 1_790_000_000, "utilization": 0.42,
                          "rateLimitType": "five_hour"});
        let limit = of_claude(&info).unwrap();
        assert_eq!(
            (limit.minutes, limit.resets),
            (Some(300), Some(1_790_000_000))
        );
        assert!((limit.used.unwrap() - 42.0).abs() < 0.001);
        assert_eq!(of_claude(&json!({"status": "allowed"})), None);
        let codex = json!({"primary": {"usedPercent": 25, "windowDurationMins": 300,
                                       "resetsAt": 1_790_000_000}, "secondary": null});
        assert_eq!(of_codex(&codex).len(), 1);
        assert_eq!(of_codex(&codex)[0].used, Some(25.0));
        let router = json!({"data": {"limit_remaining": 4.5, "usage_monthly": 1.25}});
        assert_eq!(of_openrouter(&router).unwrap().left, Some(4.5));
        let deep = json!({"balance_infos": [
            {"currency": "CNY", "total_balance": "110.00"},
            {"currency": "USD", "total_balance": "7.20"}]});
        let deep = of_deepseek(&deep).unwrap();
        assert_eq!((deep.left, deep.unit.as_str()), (Some(7.2), "USD"));
    }
}
