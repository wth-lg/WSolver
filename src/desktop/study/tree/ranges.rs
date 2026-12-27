//! Only the button for a single seat puts its validated text on the clipboard.
use super::*;
use chop_solver::{
    cards::card_name,
    range::{Combo, parse_range},
};
use wsolver::navigation::distribution::Hand;

struct Range {
    text: String,
    hands: Vec<Combo>,
    blocked: usize,
}

fn encode(rows: &[Hand], board: &[Card]) -> Result<Range, &'static str> {
    let mut hands = Vec::new();
    let mut blocked = 0;
    for row in rows {
        if row.reach == 0. {
            continue;
        }
        let weight = row.reach as f32;
        if !(0.0..=1.0).contains(&row.reach) || weight == 0. {
            return Err("A weight is outside Study’s precision. Choose an earlier decision.");
        }
        hands.push(Combo {
            cards: row.combo.cards,
            weight,
        });
        blocked += usize::from(row.probability == 0.);
    }
    let text = hands
        .iter()
        .map(|h| {
            let [a, b] = h.cards.map(card_name);
            format!("{a}{b}:{}", chips(h.weight))
        })
        .collect::<Vec<_>>()
        .join(",");
    if text.len() > crate::desktop::fields::INLINE_BYTES {
        return Err("This range is too long for inline editing. Try a narrower starting range.");
    }
    // The report and parser both use native card order. Verify every positive
    // hand survives the board filter and the one conversion to Study precision.
    if parse_range(&text, board).as_ref() != Ok(&hands) {
        return Err("Study can’t read these weights exactly. Try an earlier decision.");
    }
    Ok(Range {
        text,
        hands,
        blocked,
    })
}

fn pair(study: &Study, index: usize) -> Result<[Range; 2], &'static str> {
    let dist = study
        .solved
        .distribution(index)
        .map_err(|_| "Couldn’t measure this line. Choose an earlier decision.")?
        .ok_or("No legal deals reach this decision. Choose a branch with positive reach.")?;
    let oop = encode(&dist.hands[0], &study.board)?;
    let ip = encode(&dist.hands[1], &study.board)?;
    // Study tests joint deal weights in f32. Refuse even a partial loss.
    let mut live = false;
    for a in &oop.hands {
        for b in &ip.hands {
            if !a.overlaps(b) {
                if a.weight * b.weight == 0. {
                    return Err(
                        "A legal deal would round to zero in Study. Choose an earlier decision.",
                    );
                }
                live = true;
            }
        }
    }
    if !live {
        return Err("No compatible pair remains. Choose a branch with positive reach.");
    }
    Ok([oop, ip])
}

pub(super) struct Preview {
    ranges: Result<[Range; 2], &'static str>,
    copied: Option<&'static str>,
}

impl Preview {
    pub(super) fn new(study: &Study, index: usize, met: bool) -> Self {
        let ranges = if met {
            pair(study, index)
        } else {
            Err("This solve missed its target. Allow more time or iterations, then solve again.")
        };
        Self {
            ranges,
            copied: None,
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, r: Rect, node: &Decision, street: &str) {
        let p = r.min + vec2(0., (r.height() - 604.) * 0.5);
        line_label(ui, p + vec2(0., 88.), r.width(), node, street);
        let ranges = match &self.ranges {
            Ok(ranges) => ranges,
            Err(reason) => {
                heading(ui, p + vec2(0., 154.), "Copy unavailable", 20., GOLD);
                label(ui, p + vec2(0., 190.), reason, 16., TEXT);
                return;
            }
        };
        label(
            ui,
            p + vec2(0., 126.),
            "Weight = starting weight × how often this player took each earlier action on this line.",
            16.,
            TEXT,
        );
        label(
            ui,
            p + vec2(0., 152.),
            "Deal share also depends on the opponent. We keep hands even when every opposing combo blocks them.",
            15.,
            MUTED,
        );
        let width = (r.width() - 20.) / 2.;
        let y = p.y + 183.;
        for (i, (role, name, copy)) in [
            ("OOP", "Out of position", "Copy OOP"),
            ("IP", "In position", "Copy IP"),
        ]
        .into_iter()
        .enumerate()
        {
            let area = rect(p.x + i as f32 * (width + 20.), y, width, 267.);
            let range = &ranges[i];
            ui.painter().rect_filled(area, 12, WELL);
            let at = area.min + vec2(18., 26.);
            heading(ui, at, format!("{role}   ·   {name}"), 19., TEXT);
            label(
                ui,
                at + vec2(0., 31.),
                format!(
                    "Positive combos  {}   ·   Blocked  {}",
                    range.hands.len(),
                    range.blocked
                ),
                15.,
                MUTED,
            );
            if button(
                ui,
                rect(area.right() - 132., y + 20., 114., 38.),
                copy,
                Some(MINT),
            ) {
                ui.ctx().copy_text(range.text.clone());
                self.copied = Some(role);
            }
            let edge = area.right() - 18.;
            label(ui, at + vec2(0., 66.), "Sample hands", 14., MUTED);
            right(ui, pos2(edge, y + 92.), "Weight", 14., MUTED);
            for (j, h) in range.hands.iter().take(3).enumerate() {
                let top = y + 109. + j as f32 * 51.;
                for (k, &c) in h.cards.iter().enumerate() {
                    card(ui, rect(at.x + 33. * k as f32, top, 28., 40.), c);
                }
                right(ui, pos2(edge, top + 20.), chips(h.weight), 17., TEXT);
            }
        }
        label(
            ui,
            p + vec2(0., 480.),
            "Copy puts one seat’s full range on the system clipboard as text. Weights round to Study’s range precision.",
            15.,
            TEXT,
        );
        label(
            ui,
            p + vec2(0., 505.),
            "Paste into the matching field on this board. Compact may reject very uneven weights.",
            15.,
            MUTED,
        );
        label(
            ui,
            p + vec2(0., 530.),
            "This starts a new game. Earlier actions, pot and locks stay here. There’s no equilibrium guarantee.",
            15.,
            MUTED,
        );
        if let Some(role) = self.copied {
            heading(
                ui,
                p + vec2(0., 566.),
                format!("Copied {role} range"),
                16.,
                MINT,
            );
        }
        right(
            ui,
            pos2(r.right(), p.y + 566.),
            "Esc returns to this branch",
            14.,
            MUTED,
        );
    }
}
