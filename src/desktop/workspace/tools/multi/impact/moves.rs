use super::*;
use chop_solver::{cards::Card, equity::combo_index};
use std::sync::atomic::AtomicBool;
use wsolver::three::physical::{Decision, lock::Rule, range};

/// Select by physical card IDs on the same board and public decision.
#[derive(Clone)]
pub(in super::super) struct Query {
    node: usize,
    board: Vec<Card>,
    select: [u64; 21],
}

pub(in super::super) struct Point {
    line: Option<f64>,
    share: f64,
    rates: Option<Vec<f64>>,
}

pub(super) struct Moves {
    pub(super) query: Query,
    names: Vec<String>,
    before: Point,
}

impl Query {
    fn measure(&self, d: &Decision) -> Point {
        let mut weights = vec![0.; d.hands.first().map_or(0, |h| h.policy.len())];
        let mut share = 0.;
        let mut full = true;
        for h in &d.hands {
            let i = combo_index(h.cards[0], h.cards[1]);
            if self.select[i / 64] & (1 << (i % 64)) == 0 {
                full = false;
            } else if let Some(w) = h.share {
                share += w;
                for (p, &freq) in weights.iter_mut().zip(&h.policy) {
                    *p += w * freq;
                }
            }
        }
        let rates = (share > 0.).then(|| {
            for p in &mut weights {
                *p = (*p / share).min(1.);
            }
            weights
        });
        Point {
            line: d.reach,
            share: if full && share > 0. { 1. } else { share },
            rates,
        }
    }

    pub(in super::super) fn after(
        &self,
        s: &Solution,
        cancel: &AtomicBool,
    ) -> Result<Point, String> {
        let d = s.profile.inspect(self.node, &self.board, cancel)?;
        Ok(self.measure(&d))
    }
}

impl Moves {
    pub(super) fn capture(rule: &Rule, walk: &walk::Walk) -> Option<Self> {
        let walk::Selected {
            node,
            board,
            analysis,
            names,
        } = walk.selected()?;
        let selected = range::read(&rule.hands).ok()?;
        let mut select = [0; 21];
        for (i, &w) in selected.iter().enumerate() {
            if w > 0. {
                select[i / 64] |= 1 << (i % 64);
            }
        }
        let query = Query {
            node,
            board: board.to_vec(),
            select,
        };
        let before = query.measure(&analysis.decision);
        Some(Self {
            names,
            query,
            before,
        })
    }

    pub fn show(&self, ui: &Ui, r: Rect, after: &Point) {
        let before = &self.before;
        let at = |f: f32, dy: f32| pos2(r.left() + f * r.width(), r.top() + dy);
        let display = |p: Option<f64>| p.map_or_else(|| "—".to_string(), walk::frequency);
        let pct = |p: &Point| p.line.filter(|&v| v > 0.).map(|_| p.share);
        for (i, (what, a, b)) in [
            ("Line on this board", before.line, after.line),
            ("Selected share of this range", pct(before), pct(after)),
        ]
        .into_iter()
        .enumerate()
        {
            let s = format!("{} → {}", display(a), display(b));
            let h = i as f32 * 26.;
            label(ui, at(0., h + 12.), what, 15., MUTED);
            right(ui, at(1., h + 12.), &s, 15., TEXT);
            readout(
                ui,
                rect(r.left(), r.top() + h, r.width(), 25.),
                ("chance", i),
                || format!("{what}. {s}"),
            );
        }
        label(ui, at(0.018, 80.), "Action", 14., MUTED);
        for (f, t) in [(0.5, "Before"), (0.74, "After"), (0.98, "Change (pp)")] {
            right(ui, at(f, 80.), t, 14., MUTED);
        }
        let step = ((r.height() - 175.) / self.names.len() as f32).min(67.);
        for (i, name) in self.names.iter().enumerate() {
            let row = rect(
                r.left(),
                r.top() + 98. + i as f32 * step,
                r.width(),
                step - 5.,
            );
            ui.painter().rect_filled(row, 8, WELL);
            let v = |p: &Point| p.rates.as_ref().map(|q| q[i]);
            let (a, b) = (v(before), v(after));
            let (delta, color) = match a.zip(b).map(|(x, y)| 100. * (y - x)) {
                Some(d) if d.abs() < 0.0005 => ("0.000".into(), MUTED),
                Some(d) => (format!("{d:+.3}"), if d > 0. { MINT } else { CORAL }),
                None => ("—".into(), MUTED),
            };
            let mid = row.center().y - r.top();
            heading(ui, at(0.018, mid), name, 15., TEXT);
            right(ui, at(0.5, mid), display(a), 15., TEXT);
            right(ui, at(0.74, mid), display(b), 15., TEXT);
            right(ui, at(0.98, mid), &delta, 15., color);
            readout(ui, row, ("move change", i), || {
                format!(
                    "{name}. Before {}. After {}. Change {delta} percentage points.",
                    display(a),
                    display(b)
                )
            });
        }
        let note = if before.rates.is_none() || after.rates.is_none() {
            "A dash means these hands have no weight at this decision. No move frequency is available. A 0% line is never played. A missing line has no compatible deals."
        } else {
            "The first row shows how often play reaches this decision. Action rates weight the selected hands by how often they arrive. Changes are in percentage points (pp)."
        };
        let info = r.with_min_y(r.bottom() - 66.);
        paragraph(ui, info, note, MUTED);
        readout(ui, info, "moves help", || note.to_owned());
    }
}
