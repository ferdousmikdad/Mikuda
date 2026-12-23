//! The small brain: a small model on this computer that picks an action and a
//! name from the screen. For now it only watches (`safety.md` 12v): it gets
//! words and names and gives back an answer that is written down, never done.

pub mod careful;
pub mod letters;
mod pieces;
mod sums;
pub mod watch;

use serde_json::Value;

use pieces::Pieces;
use sums::Body;

/// What it would do.
#[derive(Clone, Debug, PartialEq)]
pub struct Would {
    /// "main_brain" when it is not for the small brain.
    pub action: String,
    /// The place of the name it means.
    pub name: Option<usize>,
    /// 0 to 1.
    pub sure: f32,
}

/// One name on the screen, with its place in meaning.
#[derive(Clone, Debug)]
pub struct Named {
    pub name: String,
    meaning: Vec<f32>,
}

pub struct SmallBrain {
    pieces: Pieces,
    body: Body,
    actions: Vec<String>,
    /// How sure it must be to do something alone.
    pub limit: f32,
    /// Which training it comes from.
    pub round: u64,
}

const MAGIC: &[u8] = b"MSB1";
/// Useless without a name.
const NEEDS: [&str; 2] = ["open", "press"];

fn soft(numbers: &[f32]) -> Vec<f32> {
    let most = numbers.iter().copied().fold(f32::MIN, f32::max);
    let all: Vec<f32> = numbers.iter().map(|n| (n - most).exp()).collect();
    let sum: f32 = all.iter().sum();
    all.iter().map(|n| n / sum).collect()
}

fn best(numbers: &[f32]) -> (usize, f32) {
    numbers
        .iter()
        .copied()
        .enumerate()
        .fold((0, f32::MIN), |a, b| if b.1 > a.1 { b } else { a })
}

impl SmallBrain {
    /// From the bytes of `small-brain.bin`. A broken file is refused.
    pub fn read(bytes: Vec<u8>) -> Option<Self> {
        if bytes.get(..4)? != MAGIC {
            return None;
        }
        let long = u32::from_le_bytes(bytes.get(4..8)?.try_into().ok()?) as usize;
        let head: Value = serde_json::from_slice(bytes.get(8..8 + long)?).ok()?;
        let actions: Vec<String> = head["actions"]
            .as_array()?
            .iter()
            .map(|a| a.as_str().map(str::to_owned))
            .collect::<Option<_>>()?;
        let longest = usize::try_from(head["longest"].as_u64()?).ok()?;
        Some(Self {
            pieces: Pieces::read(&head, longest)?,
            limit: head["limit"].as_f64()? as f32,
            round: head["round"].as_u64()?,
            body: Body::read(&head["tables"], bytes, 8 + long, actions.len(), longest)?,
            actions,
        })
    }

    /// `kind` is "app", "button" or "file".
    pub fn name(&self, kind: &str, name: &str) -> Named {
        let states = self
            .body
            .states(&self.pieces.cut(&format!("{kind}: {name}")));
        Named {
            name: name.to_owned(),
            meaning: sums::unit(sums::middle(&states)),
        }
    }

    pub fn look(&self, request: &str, names: &[&Named]) -> Would {
        let said = request.trim_end_matches([' ', '.', ',', '!', '?', '।']);
        let states = self
            .body
            .states(&self.pieces.cut(&format!("query: {said}")));
        let middle = sums::middle(&states);
        let (action, how) = best(&soft(&self.body.action.of(&middle)));
        let several = 1.0 / (1.0 + (-self.body.many.of(&middle)[0]).exp());
        let thing = sums::unit(self.body.thing.of(&middle));
        let absent = self.body.absent.of(&middle);
        let [meaning, near, exact] = self.body.weights;
        let windows = letters::windows(request);
        let scores: Vec<f32> = names
            .iter()
            .map(|n| letters::score(&windows, &n.name))
            .collect();
        let mut places: Vec<f32> = names
            .iter()
            .zip(&scores)
            .map(|(n, s)| meaning * sums::dot(&n.meaning, &thing) + near * s + exact * s.powi(4))
            .collect();
        let most = scores.iter().copied().fold(0.0, f32::max);
        // Two more places: it is said but not there, and no name was said.
        places.push(absent[0] + meaning * 0.5 - near * most);
        places.push(absent[1]);
        let (place, fits) = best(&soft(&places));
        let action = self.actions[action].as_str();
        let missing = place == names.len();
        let name = (place < names.len()).then_some(place);
        let mine = action != "main_brain"
            && several <= 0.5
            && !missing
            && (name.is_some() || !NEEDS.contains(&action))
            && !careful::held_back(request, action);
        Would {
            action: if mine { action } else { "main_brain" }.to_owned(),
            name: name.filter(|_| mine),
            sure: how * fits * (1.0 - several),
        }
    }
}

#[cfg(test)]
mod tests;
