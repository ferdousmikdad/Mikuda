//! The sums of the model: twelve layers, in plain Rust with no library.
//! The big tables stay in 8 bits, as they are in the file.

use serde_json::Value;

const SIZE: usize = 384;
const WIDE: usize = 1536;
const HEADS: usize = 12;
const EACH: usize = SIZE / HEADS;
const LAYERS: usize = 12;

enum Numbers {
    /// Where they are in the file, and the size of each row.
    Eight(usize, Vec<f32>),
    Whole(Vec<f32>),
}

/// "Times the table, plus the line".
pub struct Table {
    numbers: Numbers,
    add: Vec<f32>,
    rows: usize,
    across: usize,
}

struct Even {
    times: Vec<f32>,
    add: Vec<f32>,
}

struct Layer {
    ask: Table,
    key: Table,
    value: Table,
    out: Table,
    even: Even,
    wide: Table,
    narrow: Table,
    even_after: Even,
}

pub struct Body {
    bytes: Vec<u8>,
    words: (usize, Vec<f32>),
    places: Vec<f32>,
    kind: Vec<f32>,
    even: Even,
    layers: Vec<Layer>,
    pub action: Small,
    pub many: Small,
    pub thing: Small,
    pub absent: Small,
    pub weights: [f32; 3],
}

/// A table that is kept whole, for the answers.
pub struct Small(Table);

impl Small {
    pub fn of(&self, line: &[f32]) -> Vec<f32> {
        let mut out = vec![0.0; self.0.rows];
        self.0.times(&[], line, &mut out);
        out
    }
}

fn row(line: &[f32], numbers: impl Iterator<Item = f32>) -> f32 {
    line.iter().zip(numbers).map(|(a, b)| a * b).sum()
}

/// Sixteen sums at a time: the compiler makes fast code of it on every chip.
fn row_of_eight(line: &[f32], row: &[u8]) -> f32 {
    let mut sums = [0.0_f32; 16];
    for (a, b) in line.as_chunks::<16>().0.iter().zip(row.as_chunks::<16>().0) {
        for i in 0..16 {
            sums[i] += a[i] * f32::from(b[i].cast_signed());
        }
    }
    sums.iter().sum()
}

pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    row(a, b.iter().copied())
}

pub fn unit(mut line: Vec<f32>) -> Vec<f32> {
    let long = dot(&line, &line).sqrt().max(1e-12);
    for one in &mut line {
        *one /= long;
    }
    line
}

/// The middle of all pieces.
pub fn middle(states: &[f32]) -> Vec<f32> {
    let mut out = vec![0.0; SIZE];
    let count = (states.len() / SIZE).max(1) as f32;
    for state in states.as_chunks::<SIZE>().0 {
        for (o, s) in out.iter_mut().zip(state) {
            *o += s / count;
        }
    }
    out
}

/// The curve between the two tables of a layer: x times the part of a bell
/// that lies below x.
fn curve(x: f32) -> f32 {
    let z = x * std::f32::consts::FRAC_1_SQRT_2;
    let a = z.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * a);
    let sum = t
        * (0.254_829_6
            + t * (-0.284_496_74 + t * (1.421_413_8 + t * (-1.453_152 + t * 1.061_405_4))));
    let erf = (1.0 - sum * (-a * a).exp()).copysign(z);
    0.5 * x * (1.0 + erf)
}

impl Table {
    fn times(&self, bytes: &[u8], lines: &[f32], out: &mut [f32]) {
        for (line, out) in lines
            .chunks_exact(self.across)
            .zip(out.chunks_exact_mut(self.rows))
        {
            for (i, o) in out.iter_mut().enumerate() {
                let sum = match &self.numbers {
                    Numbers::Eight(at, size) => {
                        let from = at + i * self.across;
                        size[i] * row_of_eight(line, &bytes[from..from + self.across])
                    }
                    Numbers::Whole(all) => dot(line, &all[i * self.across..(i + 1) * self.across]),
                };
                *o = sum + self.add[i];
            }
        }
    }

    fn all(&self, bytes: &[u8], lines: &[f32]) -> Vec<f32> {
        let mut out = vec![0.0; lines.len() / self.across * self.rows];
        self.times(bytes, lines, &mut out);
        out
    }
}

impl Even {
    fn on(&self, lines: &mut [f32]) {
        for line in lines.as_chunks_mut::<SIZE>().0 {
            let mean = line.iter().sum::<f32>() / SIZE as f32;
            let spread = line.iter().map(|x| (x - mean).powi(2)).sum::<f32>() / SIZE as f32;
            let by = 1.0 / (spread + 1e-12).sqrt();
            for ((x, t), a) in line.iter_mut().zip(&self.times).zip(&self.add) {
                *x = (*x - mean) * by * t + a;
            }
        }
    }
}

/// Reads tables out of the file, and checks each size.
struct Reader<'a> {
    tables: &'a Value,
    bytes: &'a [u8],
    start: usize,
}

impl Reader<'_> {
    fn place(&self, name: &str, shape: &[usize], eight: bool) -> Option<(usize, usize)> {
        let table = &self.tables[name];
        let same = table["shape"].as_array()?.len() == shape.len()
            && table["shape"]
                .as_array()?
                .iter()
                .zip(shape)
                .all(|(a, b)| a.as_u64() == u64::try_from(*b).ok());
        if !same || table["eight"].as_bool()? != eight {
            return None;
        }
        let at = self
            .start
            .checked_add(usize::try_from(table["at"].as_u64()?).ok()?)?;
        let count = shape.iter().product::<usize>() * if eight { 1 } else { 4 };
        (at.checked_add(count)? <= self.bytes.len()).then_some((at, count))
    }

    fn whole(&self, name: &str, shape: &[usize]) -> Option<Vec<f32>> {
        let (at, count) = self.place(name, shape, false)?;
        let all: Vec<f32> = self.bytes[at..at + count]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        all.iter().all(|n| n.is_finite()).then_some(all)
    }

    fn eight(&self, name: &str, rows: usize, across: usize) -> Option<(usize, Vec<f32>)> {
        let (at, _) = self.place(name, &[rows, across], true)?;
        Some((at, self.whole(&format!("{name}.size"), &[rows])?))
    }

    fn table(&self, name: &str, rows: usize, across: usize) -> Option<Table> {
        let (at, size) = self.eight(&format!("{name}.weight"), rows, across)?;
        Some(Table {
            numbers: Numbers::Eight(at, size),
            add: self.whole(&format!("{name}.bias"), &[rows])?,
            rows,
            across,
        })
    }

    fn small(&self, name: &str, rows: usize) -> Option<Small> {
        let weight = format!("{name}.weight");
        // The one for things is big enough to be in 8 bits.
        let numbers = match self.whole(&weight, &[rows, SIZE]) {
            Some(all) => all,
            None => {
                let (at, size) = self.eight(&weight, rows, SIZE)?;
                (0..rows * SIZE)
                    .map(|i| f32::from(self.bytes[at + i].cast_signed()) * size[i / SIZE])
                    .collect()
            }
        };
        Some(Small(Table {
            numbers: Numbers::Whole(numbers),
            add: self.whole(&format!("{name}.bias"), &[rows])?,
            rows,
            across: SIZE,
        }))
    }

    fn even(&self, name: &str) -> Option<Even> {
        Some(Even {
            times: self.whole(&format!("{name}.weight"), &[SIZE])?,
            add: self.whole(&format!("{name}.bias"), &[SIZE])?,
        })
    }
}

impl Body {
    pub fn read(
        tables: &Value,
        bytes: Vec<u8>,
        start: usize,
        actions: usize,
        longest: usize,
    ) -> Option<Self> {
        let from = Reader {
            tables,
            bytes: &bytes,
            start,
        };
        let word = "embeddings.word_embeddings.weight";
        let words = usize::try_from(tables[word]["shape"][0].as_u64()?).ok()?;
        let words = from.eight(word, words, SIZE)?;
        let layers = (0..LAYERS)
            .map(|i| {
                let name = |part: &str| format!("layer.{i}.{part}");
                Some(Layer {
                    ask: from.table(&name("attention.self.query"), SIZE, SIZE)?,
                    key: from.table(&name("attention.self.key"), SIZE, SIZE)?,
                    value: from.table(&name("attention.self.value"), SIZE, SIZE)?,
                    out: from.table(&name("attention.output.dense"), SIZE, SIZE)?,
                    even: from.even(&name("attention.output.LayerNorm"))?,
                    wide: from.table(&name("intermediate.dense"), WIDE, SIZE)?,
                    narrow: from.table(&name("output.dense"), SIZE, WIDE)?,
                    even_after: from.even(&name("output.LayerNorm"))?,
                })
            })
            .collect::<Option<_>>()?;
        Some(Self {
            words,
            places: from.whole("embeddings.position_embeddings.weight", &[longest, SIZE])?,
            kind: from.whole("embeddings.token_type_embeddings.weight", &[1, SIZE])?,
            even: from.even("embeddings.LayerNorm")?,
            layers,
            action: from.small("action", actions)?,
            many: from.small("many", 1)?,
            thing: from.small("thing", SIZE)?,
            absent: from.small("absent", 2)?,
            weights: from.whole("weights", &[3])?.try_into().ok()?,
            bytes,
        })
    }

    /// One line of numbers for each piece.
    pub fn states(&self, pieces: &[u32]) -> Vec<f32> {
        let count = pieces.len();
        let mut now = Vec::with_capacity(count * SIZE);
        for (place, piece) in pieces.iter().enumerate() {
            let (at, sizes) = &self.words;
            let id = (*piece as usize).min(sizes.len() - 1);
            let from = at + id * SIZE;
            for (i, number) in self.bytes[from..from + SIZE].iter().enumerate() {
                now.push(
                    f32::from(number.cast_signed()) * sizes[id]
                        + self.places[place * SIZE + i]
                        + self.kind[i],
                );
            }
        }
        self.even.on(&mut now);
        for layer in &self.layers {
            let bytes = &self.bytes;
            let (ask, key, value) = (
                layer.ask.all(bytes, &now),
                layer.key.all(bytes, &now),
                layer.value.all(bytes, &now),
            );
            let mut seen = vec![0.0; count * SIZE];
            for head in 0..HEADS {
                let part = |i: usize| i * SIZE + head * EACH..i * SIZE + (head + 1) * EACH;
                for i in 0..count {
                    let how: Vec<f32> = (0..count)
                        .map(|j| dot(&ask[part(i)], &key[part(j)]) / (EACH as f32).sqrt())
                        .collect();
                    for (j, much) in super::soft(&how).into_iter().enumerate() {
                        for (s, v) in seen[part(i)].iter_mut().zip(&value[part(j)]) {
                            *s += much * v;
                        }
                    }
                }
            }
            let mut out = layer.out.all(bytes, &seen);
            out.iter_mut().zip(&now).for_each(|(o, n)| *o += n);
            layer.even.on(&mut out);
            let mut wide = layer.wide.all(bytes, &out);
            wide.iter_mut().for_each(|x| *x = curve(*x));
            now = layer.narrow.all(bytes, &wide);
            now.iter_mut().zip(&out).for_each(|(n, o)| *n += o);
            layer.even_after.on(&mut now);
        }
        now
    }
}
