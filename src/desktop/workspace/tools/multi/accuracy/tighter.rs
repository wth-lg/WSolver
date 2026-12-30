//! Compare a fresh pair of solves with the prediction round.
use super::*;

const GOALS: [f64; 3] = [0.25, 0.1, 0.05];

#[derive(Default)]
pub(super) struct Page {
    pub(super) active: Option<usize>,
    pub(super) saved: [Option<Answer>; 3],
}

impl Answer {
    fn numbers(&self) -> [String; 5] {
        let [a, b] = self.runs.each_ref().map(|r| r.bet);
        [
            format!("{a:.3}%"),
            format!("{b:.3}%"),
            format!("{:.2}", (a - b).abs()),
            format!("{:.3}%", self.overall),
            format!("{:.3}%", self.per_hand),
        ]
    }
}

impl Page {
    pub(super) fn goal(&self) -> f64 {
        self.active.map_or(GOAL, |i| GOALS[i])
    }
    pub(super) fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        original: &Answer,
        error: &mut Option<String>,
    ) -> bool {
        let (x, y, w) = (r.left(), r.top(), r.width());
        let title = "Tighten the goal";
        heading(ui, pos2(x, y + 17.), title, 24., TEXT);
        let step = (w + 10.) / 3.;
        for (i, p) in GOALS.iter().enumerate() {
            let b = rect(x + i as f32 * step, y + 51., step - 10., 39.);
            let pick = hit(ui, b, ("queens target", i));
            let name = format!("{p}% of pot");
            let color = nav_tab(ui, &pick, &name, self.active == Some(i));
            ui.painter()
                .text(b.center(), Align2::CENTER_CENTER, &name, bold(15.), color);
            if pick.clicked() && self.active != Some(i) {
                *error = None;
                self.active = Some(i);
                ui.ctx().request_discard("Show the selected accuracy goal");
                return false;
            }
        }
        let new = self.saved[self.active.unwrap()].as_ref();
        let base = original.numbers();
        let values = new.map(Answer::numbers);
        let left = x + w * 0.694;
        let end = r.right() - 13.;
        let p = self.goal();
        let bet = "3 bb bet with queens";
        heading(ui, pos2(x + 10., y + 119.), bet, 15., TEXT);
        right(ui, pos2(left, y + 119.), "0.5% goal", 15., MUTED);
        right(ui, pos2(end, y + 119.), format!("{p}% goal"), 15., MINT);
        readout(
            ui,
            r.with_max_x(r.right() - 151.).with_max_y(y + 38.),
            "tighter goal",
            || format!("{title}. {bet}. First goal {GOAL}%. Selected goal {p}%."),
        );
        let h = ((r.height() - 319.) / 5.).min(65.);
        for (i, name) in [
            original.runs[0].name,
            original.runs[1].name,
            "Gap in points",
            "Overall shift",
            "Mean shift per hand",
        ]
        .into_iter()
        .enumerate()
        {
            let band = rect(x, y + 139. + i as f32 * h, w, h - 4.);
            ui.painter()
                .rect_filled(band, 7, if i == 2 { rgb(19, 63, 61) } else { WELL });
            let v = values.as_ref().map_or("—", |v| v[i].as_str());
            label(ui, band.left_center() + vec2(11., 0.), name, 15., TEXT);
            right(ui, pos2(left, band.center().y), &base[i], 15., MUTED);
            right(ui, pos2(end, band.center().y), v, 16., MINT);
            readout(ui, band, ("tighter result", i), || {
                format!("{name}. At {GOAL}% goal {}. At {p}% goal {v}.", base[i])
            });
        }
        let y = y + 146. + h * 5.;
        if let Some(answer) = new {
            let pass = original.runs.iter().chain(&answer.runs).all(|r| r.pass);
            let title = if pass {
                "Both methods met both goals"
            } else {
                "A goal was missed. Use caution."
            };
            let color = if pass { MINT } else { GOLD };
            heading(ui, pos2(x, y + 14.), title, 17., color);
            let details = answer.runs.each_ref().map(|v| {
                format!(
                    "{}   ·   Round {}   ·   Gain {:.3}%",
                    v.name, v.round, v.gain
                )
            });
            let info = details.join("\n");
            paragraph(ui, rect(x, y + 36., w, 45.), &info, TEXT);
            let note = "Overall compares the two action mixes. The mean compares each hand first, so opposite shifts can’t cancel out. A tighter goal may still leave some hands further apart.";
            paragraph(ui, rect(x, y + 90., w, 80.), note, MUTED);
            readout(ui, rect(x, y, w, 170.), "tighter measurements", || {
                format!("{title}. {info}. {note}")
            });
            return false;
        }
        let hint=error.as_deref().unwrap_or("Solve the same river twice at this goal. Only the target changes. Each method gets up to 5,000 rounds, checked every 25. Try another goal to see how the gap changes.");
        let info = rect(x, y + 16., w, 82.);
        paragraph(ui, info, hint, if error.is_some() { GOLD } else { MUTED });
        readout(ui, info, "solve tighter", || hint.into());
        button(
            ui,
            r.with_min_y(r.bottom() - 43.),
            "Solve this goal",
            Some(MINT),
        )
    }
}
