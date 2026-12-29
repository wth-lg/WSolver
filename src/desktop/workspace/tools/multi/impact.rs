use super::*;

/// One comparison survives returning to setup or stopping a solve. Keep
/// only the old measurement so the two strategy tables never coexist.
pub(super) struct Before {
    kept: Measurement,
    rows: usize,
}

impl Before {
    pub fn capture(old: &Study, new: &Study, solution: &Solution) -> Option<Self> {
        if new.locks.len() != old.locks.len() + 1 {
            return None;
        }
        let mut base = new.clone();
        base.locks.pop();
        (&base == old).then(|| Self {
            kept: solution.kept,
            rows: solution.profile.game().locks().len(),
        })
    }

    pub fn show(&self, ui: &Ui, r: Rect, solution: &Solution, study: &Study) {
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
        right(ui, pos2(r.right(), y + 16.), &target, 15., GOLD);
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
        readout(ui, r.with_max_y(y + 75.), "before and after", || {
            format!("{title}. {target}. {path}.")
        });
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
