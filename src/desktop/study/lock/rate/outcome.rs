//! One aggregate for the opening player. It stays fixed while comparing
//! individual actions, inspecting other hands or moving down the tree.
use super::*;
use crate::desktop::study::breakdown::mix_ev;
use wsolver::Stop;

pub(super) fn original(study: &Study) -> Option<f64> {
    match study.solved.method() {
        Method::Compact(info) => Some(info.progress.ev[0]),
        Method::Native => {
            let d = &study.decisions[0];
            if d.missing_ev > 0. || d.hands.is_empty() {
                return None;
            }
            Some(d.hands.iter().map(|h| h.deal_share * mix_ev(h)).sum())
        }
    }
}

fn price(ev: Option<f64>, sign: bool) -> String {
    match ev {
        None => "—".into(),
        Some(p) if p != 0. && p.abs() < 0.0005 => "≈ 0".into(),
        Some(p) if sign => format!("{p:+.3}"),
        Some(p) => format!("{p:.3}"),
    }
}

impl Input {
    pub(super) fn outcome(
        &self,
        ui: &Ui,
        r: Rect,
        study: &Study,
        game: &Solved,
        action: &str,
        s: f32,
    ) {
        let (Method::Compact(info), Some(rule)) = (game.method(), game.opening_rate()) else {
            return;
        };
        let pct = format!("{:.2}%", 100. * rule.achieved);
        let name = format!("{action} overall");
        let brief = r.height() < 144.;
        let x = r.left();
        let y = r.top();
        let row = |at: f32| rect(x, y + at, r.width(), 23.);
        let p = info.progress;
        let value = p.ev[0];
        let diff = self.original.map(|a| value - a);
        // Each gap is half the sum of the two best-response gains in % pot.
        // Use the combined gains as a scale warning, not an error certificate.
        let gains =
            2. * f64::from(study.decisions[0].pot) * (p.exploitability_pct + study.gap) / 100.;
        let (flag, help) = if self.original.is_none() {
            (
                "Incomplete",
                "Some hands have no action value. The original average is unavailable.",
            )
        } else if study.stopped != Stop::Target || game.solution().stopped != Stop::Target {
            (
                "Provisional",
                "A solve stopped early. The values can shift with more training.",
            )
        } else if diff.is_some_and(|x| x.abs() <= gains) {
            (
                "Close",
                "The change is within the combined best-response gains of both solves.",
            )
        } else {
            (
                "",
                "These averages include every legal deal, even when you select a different hand.",
            )
        };

        ui.painter().text(
            row(0.).left_center(),
            Align2::LEFT_CENTER,
            &name,
            fit(ui, &name, 16. * s, r.width() - 106.),
            TEXT,
        );
        right(ui, row(0.).right_center(), &pct, 16. * s, MINT);
        readout(ui, row(0.), "overall achieved", || {
            format!("{name}   ·   {pct}")
        });

        let at = if brief { 24. } else { 36. };
        let label = "Opening EV (bb)";
        ui.painter().text(
            row(at).left_center(),
            Align2::LEFT_CENTER,
            label,
            fit(ui, label, 15. * s, r.width() - 112.),
            TEXT,
        );
        right(ui, row(at).right_center(), flag, 14. * s, GOLD);
        let values = [
            price(self.original, false),
            price(Some(value), false),
            price(diff, true),
        ];
        let edge = if brief { at + 22. } else { at + 26. };
        let cell = (r.width() + 6.) / 3.;
        for (i, title) in ["Original", "With rate", "Change"].iter().enumerate() {
            let left = x + i as f32 * cell;
            let width = cell - 8.;
            let draw = |y: f32, text: &str, size: f32, col| {
                ui.painter().text(
                    pos2(left, y),
                    Align2::LEFT_CENTER,
                    text,
                    fit(ui, text, size * s, width),
                    col,
                )
            };
            draw(y + edge + 11., title, 14., MUTED);
            draw(
                y + edge + 33.,
                &values[i],
                17.,
                if i == 1 { MINT } else { TEXT },
            );
        }
        readout(
            ui,
            rect(x, y + at, r.width(), edge + 46. - at),
            "opening EV",
            || {
                let [a, b, d] = &values;
                format!(
                    "Opening player, all deals. Original {a} bb. With rate {b} bb. Change {d} bb. {flag}"
                )
            },
        );
        if !brief {
            let top = y + edge + 54.;
            note(
                ui,
                rect(x, top, r.width(), r.bottom() - top),
                help,
                14. * s,
                MUTED,
            );
        }
    }
}
