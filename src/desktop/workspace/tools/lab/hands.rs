//! Compare only the two openings selected from the same completed job.
use super::{
    solve::{Opening, Run},
    *,
};
use wsolver::Stop;

mod inspect;
pub(super) use inspect::Inspector;

struct Change {
    row: usize,
    column: usize,
    points: f64,
}

pub(super) struct Pair {
    openings: [Opening; 2],
    changes: Vec<Change>,
}

impl Pair {
    pub(super) fn new(runs: &[Run; 2]) -> Option<Self> {
        let [a, b] = runs
            .each_ref()
            .map(|r| r.finished.as_ref()?.1.as_ref().ok());
        let (a, b) = (a?, b?);
        if a.rows.live.is_empty()
            || a.rows.live != b.rows.live
            || !a
                .mix
                .iter()
                .map(|entry| entry.0)
                .eq(b.mix.iter().map(|entry| entry.0))
        {
            return None;
        }
        let mut changes = Vec::with_capacity(a.rows.live.len());
        for (row, &(index, _)) in a.rows.live.iter().enumerate() {
            let mut largest = Change {
                row,
                column: 0,
                points: 0.,
            };
            for column in 0..a.mix.len() {
                let points =
                    100. * (b.rows.frequency(index, column) - a.rows.frequency(index, column));
                if points.abs() > largest.points.abs() {
                    largest.column = column;
                    largest.points = points;
                }
            }
            changes.push(largest);
        }
        changes.sort_by(|a, b| b.points.abs().total_cmp(&a.points.abs()));
        Some(Self {
            openings: [a.clone(), b.clone()],
            changes,
        })
    }

    fn provisional(&self) -> bool {
        self.openings.iter().any(|o| o.stop != Stop::Target)
    }

    pub(super) fn summary(&self, ui: &Ui, r: Rect, names: [&str; 2]) {
        let Some(first) = self.changes.first() else {
            return;
        };
        let p = r.left_center();
        let provisional = self.provisional();
        let start = if provisional {
            "Provisional"
        } else {
            "Largest change"
        };
        let tone = if provisional { GOLD } else { MUTED };
        heading(ui, p, start, 14., tone);
        if first.points == 0. {
            label(
                ui,
                p + vec2(124., 0.),
                "Identical openings on all playable hands",
                15.,
                TEXT,
            );
            readout(ui, r, "matching openings", || {
                format!("{start}. Identical openings on all playable hands.")
            });
            return;
        }
        let (index, cards) = self.openings[0].rows.live[first.row];
        let col = first.column;
        let a = &self.openings[0].mix[col].0;
        let (name, color) = study_action(a, col);
        combo(
            ui,
            Rect::from_center_size(p + vec2(148., 0.), vec2(58., 30.)),
            cards,
        );
        heading(ui, p + vec2(188., 0.), name, 15., color);
        let [left, right_freq] = self
            .openings
            .each_ref()
            .map(|o| results::percent(o.rows.frequency(index, col)));
        let x = r.right() - 211.;
        right(ui, pos2(x - 16., p.y), left.as_str(), 14., MINT);
        ui.painter()
            .arrow(pos2(x - 9., p.y), vec2(16., 0.), Stroke::new(1.5, MUTED));
        label(ui, pos2(x + 13., p.y), right_freq.as_str(), 14., BLUE);
        right(
            ui,
            pos2(r.right() - 4., p.y),
            format!("{} points", difference(first.points)),
            15.,
            TEXT,
        );
        readout(ui, r, "largest opening change", || {
            format!(
                "{}Largest opening change. {}. {}. {} {left} to {} {right_freq}. {} percentage points.",
                if provisional { "Provisional. " } else { "" },
                card_names(&cards),
                action(a, col).0,
                names[0],
                names[1],
                difference(first.points)
            )
        });
    }
}

fn difference(points: f64) -> String {
    if points == 0. {
        "0.00".into()
    } else if points.abs() < 0.005 {
        if points > 0. {
            "Up <0.01".into()
        } else {
            "Down <0.01".into()
        }
    } else {
        format!("{points:+.2}")
    }
}
