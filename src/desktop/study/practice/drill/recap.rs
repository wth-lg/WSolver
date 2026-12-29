use super::*;
mod list;

#[derive(Default)]
pub(super) struct Browse {
    row: Option<usize>,
    share: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Pick {
    pub(super) node: usize,
    pub(super) hand: usize,
    pub(super) action: usize,
    pub(super) grade: Grade,
}

struct Cost {
    blinds: f64,
    share: f64,
}

impl Pick {
    fn cost(self, study: &Study) -> Option<Cost> {
        let blinds = f64::from(self.grade.loss()?);
        let pot = f64::from(study.decisions[self.node].pot);
        Some(Cost {
            blinds,
            share: 100. * blinds / pot,
        })
    }
}

fn percent(value: f64) -> String {
    if value > 0. && value < 0.01 {
        "<0.01%".into()
    } else {
        format!("{value:.2}%")
    }
}

impl Drill {
    pub(super) fn results(&self, ui: &Ui, r: Rect, study: &Study, browse: &mut Browse) -> bool {
        let at = |y| r.min + vec2(0., y);
        heading(ui, at(15.), "Drill complete", 25., TEXT);
        let losses = self.picks.iter().filter_map(|p| p.cost(study));
        let count = losses.clone().count();
        let status = format!("{} answered    ·    {count} graded", self.picks.len());
        right(
            ui,
            r.right_top() + vec2(0., 15.),
            &status,
            16.,
            if count == 0 { GOLD } else { MINT },
        );
        readout(ui, r.with_max_y(r.top() + 34.), "drill result", || {
            format!("Drill complete. {status}")
        });
        if count == 0 {
            heading(ui, at(80.), "Target missed", 21., GOLD);
            let message =
                "This solve missed its accuracy goal. Your answers have no grade or EV cost.";
            label(ui, at(115.), message, 15., TEXT);
            readout(
                ui,
                rect(r.left(), r.top() + 64., r.width(), 72.),
                "ungraded drill",
                || message.into(),
            );
        } else {
            let total: f64 = losses.clone().map(|l| l.blinds).sum();
            let sum: f64 = losses.clone().map(|l| l.share).sum();
            let misses = losses.filter(|l| l.blinds > f64::from(CLOSE)).count();
            let threshold = format!("Over {CLOSE} bb");
            let stats = [
                (
                    "Average EV loss",
                    format!("{} bb", bb(total / count as f64)),
                ),
                ("Average loss · % of pot", percent(sum / count as f64)),
                (threshold.as_str(), format!("{misses} of {count}")),
            ];
            for (i, (name, text)) in stats.iter().enumerate() {
                let slot = tile(
                    rect(r.left(), r.top() + 51., r.width(), 78.),
                    i,
                    stats.len(),
                );
                ui.painter().rect_filled(slot, 10, WELL);
                label(ui, slot.min + vec2(15., 21.), name, 14., MUTED);
                heading(ui, slot.min + vec2(15., 51.), text, 20., TEXT);
                readout(ui, slot, ("drill stat", i), || format!("{name}. {text}"));
            }
            let message = format!(
                "Total EV loss   {} bb.   Each percentage uses the pot before your move.",
                bb(total)
            );
            ui.painter().text(
                at(151.),
                Align2::LEFT_CENTER,
                &message,
                fit(ui, &message, 14., r.width()),
                MUTED,
            );
            readout(
                ui,
                rect(r.left(), r.top() + 134., r.width(), 32.),
                "drill cost",
                || message.clone(),
            );
            let area = rect(r.left(), r.top() + 171., r.width(), 282.);
            browse.show(ui, area, study, &self.picks);
        }
        let note = "Only first attempts count here. Session and History include retries.";
        label(ui, at(r.height() - 68.), note, 14., MUTED);
        readout(
            ui,
            rect(r.left(), r.bottom() - 83., r.width(), 30.),
            "first attempts",
            || note.into(),
        );
        button(
            ui,
            rect(r.right() - 150., r.bottom() - 38., 150., 38.),
            "Play again",
            Some(MINT),
        )
    }
}
