mod moves;
use super::*;
pub(super) use moves::{Point, Query};

/// One comparison survives returning to setup or stopping a solve. Keep
/// only the old measurement and selected rates so the two strategy tables never coexist.
pub(super) struct Before {
    kept: Measurement,
    rows: usize,
    moves: Option<moves::Moves>,
    frequencies: bool,
}

impl Before {
    pub fn capture(
        old: &Study,
        new: &Study,
        solution: &Solution,
        walk: &walk::Walk,
    ) -> Option<Self> {
        if new.locks.len() != old.locks.len() + 1 {
            return None;
        }
        let mut base = new.clone();
        let rule = base.locks.pop()?;
        (&base == old).then(|| Self {
            kept: solution.kept,
            moves: moves::Moves::capture(&rule, walk),
            frequencies: false,
            rows: solution.profile.game().locks().len(),
        })
    }

    pub fn query(&self) -> Option<Query> {
        self.moves.as_ref().map(|m| m.query.clone())
    }

    pub fn show(&mut self, ui: &Ui, r: Rect, report: &job::Solved, study: &Study) {
        let solution = &report.solution;
        let after = solution.kept;
        let lock = study.locks.last().unwrap();
        let seat = lock.seat;
        let n = solution.profile.game().locks().len() - self.rows;
        let (x, y) = (r.left(), r.top());
        let title = "Before and after";
        heading(ui, pos2(x, y + 16.), title, 23., TEXT);
        let target = format!(
            "Seat {seat}   ·   {n} {} locked",
            if n == 1 { "hand" } else { "hands" }
        );
        let can_compare = self.moves.as_ref().zip(report.moves.as_ref());
        let end = if can_compare.is_some() {
            r.right() - 131.
        } else {
            r.right()
        };
        right(ui, pos2(end, y + 16.), &target, 15., GOLD);
        let line = if lock.line.is_empty() {
            "First to act".into()
        } else {
            format!("After {}", lock.line.join(" → "))
        };
        let hand = if lock.hands == "all" {
            "All hands".into()
        } else if lock.hands.len() <= 8 {
            lock.hands.clone()
        } else {
            "Selected hands".into()
        };
        let path = format!("{hand}   ·   {}   ·   {line}", lock.board);
        let field = rect(x, y + 45., r.width(), 26.);
        crate::desktop::deal::fit(ui, field, &path, 15., MUTED);
        readout(
            ui,
            r.with_max_x(end).with_max_y(y + 75.),
            "before and after",
            || format!("{title}. {target}. {path}."),
        );
        if let Some((moves, point)) = can_compare {
            let action = if self.frequencies {
                "Seat values"
            } else {
                "Moves"
            };
            if button(ui, rect(r.right() - 115., y, 115., 34.), action, Some(BLUE)) {
                self.frequencies = !self.frequencies;
                let focus = if self.frequencies {
                    "Seat values"
                } else {
                    "Moves"
                };
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(focus)));
                ui.ctx().request_discard("Compare the selected hands");
            }
            if self.frequencies {
                moves.show(ui, r.with_min_y(y + 85.), point);
                return;
            }
        }
        let at = |f: f32, t: f32| pos2(x + r.width() * f, t);
        label(ui, at(0.02, y + 104.), "Net (bb)", 14., MUTED);
        for (f, caption) in [(0.45, "Before"), (0.72, "After"), (0.98, "Change")] {
            right(ui, at(f, y + 104.), caption, 14., MUTED);
        }
        let h = ((r.height() - 289.) / 3.).clamp(50., 82.);
        for i in 0..3 {
            let row = rect(x, y + 121. + i as f32 * h, r.width(), h - 6.);
            ui.painter().rect_filled(row, 8, WELL);
            let mid = row.center().y;
            let a = self.kept.values[i].policy / 100.;
            let b = after.values[i].policy / 100.;
            let diff = b - a;
            let name = format!("Seat {}", i + 1);
            let delta = if diff.abs() < 0.0005 {
                "≈ 0.000".to_owned()
            } else {
                format!("{diff:+.3}")
            };
            let color = if diff.abs() < 0.0005 {
                MUTED
            } else if diff > 0. {
                MINT
            } else {
                CORAL
            };
            heading(
                ui,
                at(0.02, mid),
                &name,
                16.,
                if i + 1 == seat { GOLD } else { TEXT },
            );
            right(ui, at(0.45, mid), format!("{a:+.3}"), 16., TEXT);
            right(ui, at(0.72, mid), format!("{b:+.3}"), 16., TEXT);
            right(ui, at(0.98, mid), &delta, 17., color);
            readout(ui, row, ("change in net", i), || {
                format!("{name}. Before {a:+.3} bb. After {b:+.3} bb. Change {delta} bb.")
            });
        }
        let quality = format!(
            "Largest gain   {:.3}% → {:.3}% of pot   ·   Rounds {} → {}",
            self.kept.worst_pct, after.worst_pct, self.kept.round, after.round
        );
        let meta = rect(x, y + 3. * h + 130., r.width(), 26.);
        crate::desktop::deal::fit(ui, meta, &quality, 14., MUTED);
        readout(ui, meta, "two measurements", || quality.clone());
        let note = "All three players adjusted to the new lock. Change compares average earnings from the start of each solve. The gains above respect each study’s locks. Small differences can come from stopping early.";
        let info = r.with_min_y(meta.bottom() + 13.);
        paragraph(ui, info, note, MUTED);
        readout(ui, info, "effect", || note.into());
    }
}
