//! Recover a small two-column table from OCR. All boxes are normalized
//! to the upright image with the origin at the top left. Recognition order
//! and confidence never determine which amount belongs to a place.
use super::{Sheet, header, pair};

#[derive(Debug, Clone)]
pub struct Word {
    pub text: String,
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub confidence: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Band {
    pub top: f32,
    pub bottom: f32,
    /// Horizontal extent of the amount, or the whole line when the
    /// recognizer returned just one observation. Normalized like top.
    pub amount: [f32; 2],
    /// Lowest recognition confidence on this line, not a validity score.
    pub confidence: f32,
}

#[derive(Debug)]
pub struct Reading {
    pub sheet: Sheet,
    pub heading: Band,
    /// One source band per sheet row, before expanding ties.
    pub bands: Vec<Band>,
}

const LAYOUT: &str =
    "Use a clear crop with two columns. Leave space between rows and include both headings.";

impl Word {
    fn center(&self) -> f32 {
        self.top + 0.5 * self.height
    }
    fn valid(&self) -> bool {
        let unit = 0.0..=1.0;
        unit.contains(&self.confidence)
            && unit.contains(&self.left)
            && unit.contains(&self.top)
            && self.width > 0.
            && self.height > 0.
            && self.left + self.width > self.left
            && self.top + self.height > self.top
            && self.left + self.width <= 1.
            && self.top + self.height <= 1.
            && !self.text.trim().is_empty()
            && self.text.len() <= 96
            && !self.text.chars().any(char::is_control)
    }
}

struct Line {
    key: String,
    amount: String,
    band: Band,
}

fn read_line(words: &mut [&Word], divide: &mut (f32, f32)) -> Result<Line, &'static str> {
    words.sort_unstable_by(|a, b| a.left.total_cmp(&b.left));
    let mut band = Band {
        top: 1.,
        amount: [0., 1.],
        bottom: 0.,
        confidence: 1.,
    };
    for w in words.iter() {
        band.top = band.top.min(w.top);
        band.bottom = band.bottom.max(w.top + w.height);
        band.confidence = band.confidence.min(w.confidence);
    }
    let (key, amount) = if words.len() == 1 {
        band.amount = [words[0].left, words[0].left + words[0].width];
        let (a, b) = pair(words[0].text.trim()).ok_or(LAYOUT)?;
        (a.to_owned(), b.to_owned())
    } else {
        let mut gap = 0.;
        let mut cut = 0;
        for (i, two) in words.windows(2).enumerate() {
            let space = two[1].left - (two[0].left + two[0].width);
            if space < 0. {
                return Err(LAYOUT);
            }
            if space > gap {
                cut = i + 1;
                gap = space;
            }
        }
        if gap < 0.02 {
            return Err(LAYOUT);
        }
        let (a, b) = words.split_at(cut);
        let last = a.last().ok_or(LAYOUT)?;
        let end = b.last().ok_or(LAYOUT)?;
        band.amount = [b[0].left, end.left + end.width];
        divide.0 = divide.0.max(last.left + last.width);
        divide.1 = divide.1.min(b[0].left);
        if divide.1 - divide.0 < 0.01 {
            return Err(LAYOUT);
        }
        let join = |v: &[&Word]| {
            v.iter()
                .map(|w| w.text.trim())
                .collect::<Vec<_>>()
                .join(" ")
        };
        (join(a), join(b))
    };
    Ok(Line { key, amount, band })
}

/// Use all observations or reject the crop. Exact values become usable
/// only after [Sheet::check] on the reviewed rows.
pub fn read(words: &[Word]) -> Result<Reading, String> {
    if !(2..=48).contains(&words.len()) || !words.iter().all(Word::valid) {
        return Err(LAYOUT.into());
    }
    let mut sorted = words.iter().collect::<Vec<_>>();
    sorted.sort_unstable_by(|a, b| a.center().total_cmp(&b.center()));
    let mut lines: Vec<Line> = Vec::new();
    let mut divide = (0., 1.);
    let mut rest = &mut sorted[..];
    while !rest.is_empty() {
        let first = rest[0];
        let n = rest
            .iter()
            .take_while(|w| w.center() - first.center() <= 0.45 * first.height.min(w.height))
            .count();
        let (group, tail) = rest.split_at_mut(n);
        let line = read_line(group, &mut divide)?;
        if lines.len() >= 11
            || lines
                .last()
                .is_some_and(|prev| prev.band.bottom > line.band.top)
        {
            return Err(LAYOUT.into());
        }
        lines.push(line);
        rest = tail;
    }
    let (title, body) = lines.split_first().ok_or(LAYOUT)?;
    let kind = header(&title.key, &title.amount)
        .ok_or("Include headings such as Place and Payout or Seat and Chips.")?;
    Ok(Reading {
        sheet: Sheet::from_pairs(
            kind,
            body.iter()
                .map(|r| (r.key.as_str(), r.amount.as_str()))
                .collect(),
        )?,
        heading: title.band,
        bands: body.iter().map(|l| l.band).collect(),
    })
}
