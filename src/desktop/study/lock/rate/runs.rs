//! Inspect two measurements without ranking two individual wall times.
use super::*;
use wsolver::{Stop, postflop::Progress};

pub(in crate::desktop::study::lock) const OPEN_RUNS: &str = "Compare runs";
pub(super) const BACK: &str = "Back to rate";

struct Report {
    name: &'static str,
    p: Progress,
    stop: Stop,
    rate: f64,
    low: f64,
    high: f64,
}

fn report(phase: &Phase) -> Option<Report> {
    let Phase::Ready(c) = phase else {
        return None;
    };
    let Method::Compact(info) = c.solved.method() else {
        return None;
    };
    let rule = c.solved.opening_rate()?;
    let name = if rule.update == Update::Regret {
        "Standard"
    } else {
        "Mirror"
    };
    let p = info.progress;
    // Against a fixed opener, IP can take at most its best-response EV.
    // Against fixed IP play, OOP can take at most its constrained BR.
    let pot = f64::from(c.solved.tree().spot().pot);
    Some(Report {
        name,
        p,
        stop: c.solved.solution().stopped,
        rate: 100. * rule.achieved,
        low: pot - p.best_response_ev[1],
        high: p.best_response_ev[0],
    })
}

fn text(ui: &Ui, at: Pos2, value: &str, size: f32, width: f32, color: Color32) {
    ui.painter().text(
        at,
        Align2::LEFT_CENTER,
        value,
        fit(ui, value, size, width),
        color,
    );
}

fn panel(ui: &Ui, r: Rect, row: &Report, s: f32) {
    let x = r.left() + 20.;
    let y = r.top();
    let w = r.width() - 40.;
    let (stop, accent) = match row.stop {
        Stop::Target => ("Target met", MINT),
        Stop::Deadline => ("Time limit", GOLD),
        Stop::Iterations => ("Round limit", GOLD),
    };
    ui.painter().rect_filled(r, 14, WELL);
    text(ui, pos2(x, y + 28.), row.name, 20. * s, w * 0.51, TEXT);
    right(ui, pos2(x + w, y + 28.), stop, 15. * s, accent);
    ui.painter()
        .hline(x..=x + w, y + 52., Stroke::new(1., LINE));
    let p = row.p;
    let ev = format!("{:.5} bb", p.ev[0]);
    let gap = if p.exploitability_pct != 0. && p.exploitability_pct < 0.00001 {
        format!("{:.2e}%", p.exploitability_pct)
    } else {
        format!("{:.5}%", p.exploitability_pct)
    };
    let elapsed = if p.seconds < 0.001 {
        format!("{:.0} µs", p.seconds * 1e6)
    } else if p.seconds < 1. {
        format!("{:.2} ms", p.seconds * 1e3)
    } else {
        format!("{:.3} s", p.seconds)
    };
    let cols = [
        ("Opening EV", ev.as_str(), 0., 0.55),
        ("Gap in pot %", gap.as_str(), 0.56, 0.44),
    ];
    for (key, value, start, width) in cols {
        text(
            ui,
            pos2(x + w * start, y + 74.),
            key,
            14. * s,
            w * width,
            MUTED,
        );
        text(
            ui,
            pos2(x + w * start, y + 104.),
            value,
            22. * s,
            w * width,
            TEXT,
        );
    }
    let rounds = p.iterations.to_string();
    let rate = format!("{:.2}%", row.rate);
    for (i, (key, value)) in [("Rate", &rate), ("Rounds", &rounds), ("Elapsed", &elapsed)]
        .into_iter()
        .enumerate()
    {
        let left = x + i as f32 * w / 3.;
        text(ui, pos2(left, y + 141.), key, 14. * s, w / 3. - 4., MUTED);
        text(ui, pos2(left, y + 166.), value, 16. * s, w / 3. - 4., TEXT);
    }
    readout(ui, r, ("run", row.name), || {
        format!(
            "{}. {stop}. Opening EV {ev}. Gap {gap} of pot. Rate {rate}. {rounds} rounds. Elapsed {elapsed}.",
            row.name
        )
    });
}

fn chart(ui: &Ui, box_area: Rect, rows: [&Report; 2], s: f32) {
    let x = box_area.left();
    let y = box_area.top();
    let w = box_area.width();
    let [a, b] = rows;
    let lower = a.low.min(b.low).min(a.p.ev[0]).min(b.p.ev[0]);
    let upper = a.high.max(b.high).max(a.p.ev[0]).max(b.p.ev[0]);
    let title = "Opening value from best replies";
    heading(ui, pos2(x, y + 16.), title, 18. * s, TEXT);
    let valid = rows.iter().all(|r| r.low <= r.high);
    let left = a.low.max(b.low);
    let right_end = a.high.min(b.high);
    let overlap = valid && left <= right_end;
    let (status, color) = if !overlap {
        ("Check precision".to_string(), GOLD)
    } else if rows.iter().any(|r| r.stop != Stop::Target) {
        ("Provisional".to_string(), GOLD)
    } else {
        (
            format!("Shared range   {left:.5} – {right_end:.5} bb"),
            MINT,
        )
    };
    ui.painter().text(
        pos2(x + w, y + 16.),
        Align2::RIGHT_CENTER,
        &status,
        fit(ui, &status, 15. * s, w * 0.51),
        color,
    );
    readout(ui, box_area.with_max_y(y + 30.), "reply ranges", || {
        format!("{title}. {status}.")
    });
    let width = (upper - lower).max(1e-7);
    let center = 0.5 * (lower + upper);
    let start = x + 128.;
    let end = x + w - 272.;
    let at = |v: f64| {
        start + (end - start) * (0.5 + 0.94 * ((v - center) / width).clamp(-0.5, 0.5)) as f32
    };
    if overlap {
        let a = at(left);
        let b = at(right_end);
        ui.painter().rect_filled(
            rect(a, y + 38., (b - a).max(1.), 79.),
            4,
            MINT.gamma_multiply(0.10),
        );
    }
    for (i, row) in rows.into_iter().enumerate() {
        let y = y + 56. + i as f32 * 42.;
        let c = if i == 0 { MINT } else { GOLD };
        text(ui, pos2(x, y), row.name, 16. * s, 119., TEXT);
        let range = if row.low <= row.high {
            let p = ui.painter();
            p.hline(start..=end, y, Stroke::new(2., LINE));
            p.hline(at(row.low)..=at(row.high), y, Stroke::new(6., c));
            for value in [row.low, row.high] {
                p.circle_filled(pos2(at(value), y), 3., c);
            }
            p.circle(pos2(at(row.p.ev[0]), y), 7., TEXT, Stroke::new(2., PANEL));
            format!("{:.5} – {:.5} bb", row.low, row.high)
        } else {
            "Below solver precision".to_string()
        };
        ui.painter().text(
            pos2(x + w, y),
            Align2::RIGHT_CENTER,
            &range,
            fit(ui, &range, 15. * s, 256.),
            TEXT,
        );
        readout(ui, rect(x, y - 18., w, 36.), ("reply ends", i), || {
            format!("{} estimated range. {range}", row.name)
        });
    }
    let help = if overlap {
        "The dot shows average EV. The left end lets the opponent play their best reply. The right end lets you play yours at this rate. Both ranges cover the shaded values."
    } else {
        "The two estimates disagree at solver precision. Treat the values as provisional. Try a tighter gap or more rounds."
    };
    note(
        ui,
        rect(x, y + 130., w, box_area.height() - 130.),
        help,
        15. * s,
        MUTED,
    );
}
impl Editor {
    pub(in crate::desktop::study::lock) fn runs(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        study: &Study,
    ) -> bool {
        let s = self.scale();
        let Some(other) = self.rate.other.as_mut() else {
            return true;
        };
        let (Some(current), Some(saved)) = (report(&self.phase), report(other)) else {
            return true;
        };
        let active = self.rate.update;
        if let (Phase::Ready(a), Phase::Ready(b)) = (&self.phase, &*other) {
            let key = |r: wsolver::navigation::OpeningRate| (r.column, r.target);
            if a.solved.opening_rate().map(key) != b.solved.opening_rate().map(key) {
                return true;
            }
        }
        let rows = if active == Update::Regret {
            [&current, &saved]
        } else {
            [&saved, &current]
        };
        if !ui.is_sizing_pass()
            && let Some(key) = self.initial_focus.take()
        {
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(key)));
        }
        let x = r.left();
        let y = r.top();
        let w = r.width();
        heading(ui, pos2(x, y + 21.), "Compare openings", 23. * s, TEXT);
        for (i, c) in study.board.iter().enumerate() {
            card(
                ui,
                rect(r.right() - 388. + i as f32 * 43., y + 3., 37., 52.),
                *c,
            );
        }
        if control(ui, rect(r.right() - 160., y + 7., 160., 42.), BACK, None, s) {
            return true;
        }
        let i = self.rate.column;
        let label = action(&study.decisions[0].actions[i], i).0;
        let title = format!(
            "{label} on {:.2}% of deals   ·   Target gap {}% of pot",
            current.rate,
            chips(study.solved.tree().spot().target_exploitability)
        );
        text(ui, pos2(x, y + 57.), &title, 16. * s, w - 400., MUTED);
        readout(ui, rect(x, y, w - 400., 72.), "compare openings", || {
            format!("Compare openings. {title}")
        });
        let width = (w - 18.) * 0.5;
        for (i, &row) in rows.iter().enumerate() {
            panel(
                ui,
                rect(x + i as f32 * (width + 18.), y + 84., width, 190.),
                row,
                s,
            );
        }
        let foot = r.bottom() - 54.;
        chart(
            ui,
            rect(x + 9., y + 295., w - 18., foot - y - 347.),
            rows,
            s,
        );
        let timing = "Time includes setup through the last measurement. Small differences can vary from run to run.";
        note(
            ui,
            rect(x + 9., foot - 42., w - 18., 38.),
            timing,
            14. * s,
            MUTED,
        );
        for (i, (label, method)) in [
            ("Inspect Standard", Update::Regret),
            ("Inspect Mirror", Update::Mirror),
        ]
        .into_iter()
        .enumerate()
        {
            let area = rect(x + i as f32 * (width + 18.), foot, width, 46.);
            if control(ui, area, label, (active == method).then_some(MINT), s) {
                if method != active {
                    if let Phase::Ready(c) = &mut self.phase {
                        c.replies = None;
                    }
                    std::mem::swap(&mut self.phase, other);
                    self.rate.update = method;
                    self.view.at_opening();
                }
                return true;
            }
        }
        false
    }
}
