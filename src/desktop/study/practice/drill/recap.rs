use super::*;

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
    pub(super) fn results(&self, ui: &Ui, r: Rect, study: &Study) -> bool {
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
            let body = rect(r.left(), r.top() + 178., r.width(), 92.);
            if let Some((index, pick, cost)) = self
                .picks
                .iter()
                .enumerate()
                .filter_map(|(i, p)| Some((i, p, p.cost(study)?)))
                .filter(|(_, _, cost)| cost.blinds > 0.)
                .min_by(|a, b| b.2.blinds.total_cmp(&a.2.blinds))
            {
                let node = &study.decisions[pick.node];
                let cards = node.hands[pick.hand].cards;
                for (i, c) in cards.into_iter().enumerate() {
                    card(
                        ui,
                        rect(body.left() + i as f32 * 53., body.top() + 13., 47., 64.),
                        c,
                    );
                }
                let x = body.left() + 122.;
                let action = move_label(&node.actions[pick.action], pick.action).0;
                let title = format!(
                    "{}    ·    Question {}    ·    {action}",
                    if misses > 0 {
                        "Largest loss in bb"
                    } else {
                        "Close to best EV"
                    },
                    index + 1
                );
                let detail = format!(
                    "{} bb    ·    {} of the {} bb pot",
                    bb(cost.blinds),
                    percent(cost.share),
                    display_chips(node.pot)
                );
                ui.painter().text(
                    pos2(x, body.top() + 30.),
                    Align2::LEFT_CENTER,
                    &title,
                    fit(ui, &title, 17., body.right() - x),
                    if misses > 0 { GOLD } else { TEXT },
                );
                label(ui, pos2(x, body.top() + 60.), &detail, 16., TEXT);
                readout(ui, body, "largest drill loss", || {
                    format!("{title}. {}. {detail}", card_names(&cards))
                });
            } else {
                let s = "Every answer matched the highest EV in this solve.";
                heading(ui, body.left_center(), s, 17., MINT);
                readout(ui, body, "all correct", || s.into());
            }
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
