//! One temporary change to the acting hand. Dropping a trial cancels its worker.
use super::*;
use wsolver::navigation::response::{Change, Replacement};

#[derive(Default)]
pub(super) struct View {
    selected: Option<usize>,
    halfway: bool,
    job: Option<Job<Impact>>,
}

struct Impact {
    here: Change,
    per_deal: f64,
    opponent: Change,
    largest: Option<([Card; 2], f64, bool)>,
}

impl View {
    fn frequency(&self, i: usize, current: f32) -> f32 {
        let Some(selected) = self.selected else {
            return current;
        };
        let always = f32::from(i == selected);
        if self.halfway {
            (current + always) * 0.5
        } else {
            always
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, p: Pos2, study: &Study, index: usize, hand: &Hand) {
        let previous = (self.selected, self.halfway);
        if check::control(ui, rect(p.x + 626., p.y, 104., 36.), "Reset", None) {
            *self = Self::default();
        }
        let left = p + vec2(0., 168.);
        let right_panel = left + vec2(354., 0.);
        for (corner, width) in [(left, 342.), (right_panel, 492.)] {
            ui.painter()
                .rect_filled(rect(corner.x, corner.y, width, 294.), 12, WELL);
        }
        self.controls(ui, left, &study.decisions[index], hand);
        if previous != (self.selected, self.halfway) {
            // A different receiver per selection prevents late answers from replacing the new one.
            self.job = None;
            let strategy: Vec<_> = hand
                .frequency
                .iter()
                .enumerate()
                .map(|(i, &f)| self.frequency(i, f))
                .collect();
            if strategy != hand.frequency {
                let solved = study.solved.clone();
                let cards = hand.cards;
                self.job = Some(Job::launch(ui.ctx(), move |stop| {
                    let decision = &solved.tree().decisions()[index];
                    let edit = Replacement {
                        cards,
                        strategy: &strategy,
                    };
                    let result = solved.preview_river(decision, &[edit], stop)?;
                    let line = result
                        .line
                        .ok_or("No compatible deals reach this decision.")?;
                    Ok(Impact {
                        here: line[result.player],
                        per_deal: result.root[result.player].profile_delta(),
                        opponent: result.root[1 - result.player],
                        largest: result
                            .largest_increase()
                            .map(|h| (h.cards, h.delta(), h.reach == 0.)),
                    })
                }));
            }
            ui.ctx().request_discard("Changed river preview");
        }
        if let Some(job) = &mut self.job {
            job.poll(ui.ctx());
            match &job.answer {
                Some(Ok(result)) => result.show(ui, right_panel, p + vec2(0., 474.)),
                Some(Err(error)) => paragraph(
                    ui,
                    rect(right_panel.x + 18., right_panel.y + 20., 450., 150.),
                    error,
                    GOLD,
                ),
                None => label(
                    ui,
                    right_panel + vec2(18., 28.),
                    "Comparing both strategies…  Reset to cancel.",
                    16.,
                    MUTED,
                ),
            }
        } else {
            let prompt = if self.selected.is_some() {
                "This is already how you play this hand."
            } else {
                "Choose a move to preview its effect."
            };
            heading(ui, right_panel + vec2(18., 28.), prompt, 18., TEXT);
            label(
                ui,
                right_panel + vec2(18., 69.),
                "Your range includes all your hands at this decision.",
                15.,
                MUTED,
            );
            label(
                ui,
                right_panel + vec2(18., 95.),
                "Only the cards shown above get a different mix.",
                15.,
                MUTED,
            );
            heading(
                ui,
                right_panel + vec2(18., 157.),
                "Could they gain by adjusting?",
                18.,
                TEXT,
            );
            label(
                ui,
                right_panel + vec2(18., 198.),
                "A move can earn more against their current play and",
                15.,
                MUTED,
            );
            label(
                ui,
                right_panel + vec2(18., 224.),
                "still give them a better reply from the river start.",
                15.,
                MUTED,
            );
        }
        label(
            ui,
            p + vec2(0., 559.),
            "Estimates in net bb since the river start. Neither player sees the other’s cards. Small changes can reflect rounding.",
            14.,
            MUTED,
        );
    }

    fn controls(&mut self, ui: &Ui, p: Pos2, node: &Decision, hand: &Hand) {
        heading(
            ui,
            p + vec2(16., 22.),
            format!("Your hand   ·   {}", node.position),
            17.,
            TEXT,
        );
        for (half, name, x) in [(false, "Always", 16.), (true, "Halfway", 175.)] {
            if check::control(
                ui,
                rect(p.x + x, p.y + 40., 151., 30.),
                name,
                (self.halfway == half).then_some(MINT),
            ) {
                self.halfway = half;
            }
        }
        let tip = if self.halfway {
            "Halve every other move’s frequency."
        } else {
            "Use the chosen move every time."
        };
        label(ui, p + vec2(16., 88.), tip, 14., MUTED);
        label(ui, p + vec2(16., 116.), "Move (bb)", 14., MUTED);
        right(ui, p + vec2(234., 116.), "Current", 14., MUTED);
        right(ui, p + vec2(326., 116.), "Preview", 14., MUTED);
        for (i, &f) in hand.frequency.iter().enumerate() {
            let y = 144. + 32. * i as f32;
            let (name, _) = choice(node, i);
            let chosen = self.selected == Some(i);
            if check::control(
                ui,
                rect(p.x + 16., p.y + y - 13., 136., 26.),
                &name,
                chosen.then_some(MINT),
            ) {
                self.selected = Some(i);
            }
            right(ui, p + vec2(234., y), percent(f.into()), 14., MUTED);
            right(
                ui,
                p + vec2(326., y),
                percent(self.frequency(i, f).into()),
                15.,
                if chosen { MINT } else { TEXT },
            );
        }
    }
}

fn change(x: f64) -> String {
    if x == 0. {
        "0".into()
    } else if x.abs() < 0.00001 || x.abs() >= 1e5 {
        delta(x)
    } else {
        format!("{x:+.6}")
    }
}

impl Impact {
    fn show(&self, ui: &Ui, p: Pos2, lower: Pos2) {
        let row = |y, name: &str, x: f64| {
            label(ui, p + vec2(18., y), name, 16., TEXT);
            let s = format!("{} bb", change(x));
            ui.painter().text(
                p + vec2(474., y),
                Align2::RIGHT_CENTER,
                &s,
                fit(ui, &s, 18., 180.),
                TEXT,
            );
        };
        heading(
            ui,
            p + vec2(18., 24.),
            "Your range if they keep playing as before",
            17.,
            MINT,
        );
        row(56., "Change here", self.here.profile_delta());
        label(
            ui,
            p + vec2(18., 81.),
            format!(
                "Range EV here   {}  to  {} bb",
                delta(self.here.original.profile),
                delta(self.here.candidate.profile)
            ),
            15.,
            MUTED,
        );
        row(111., "Change per starting deal", self.per_deal);
        label(
            ui,
            p + vec2(18., 135.),
            "Weighted by how often this line occurs.",
            15.,
            MUTED,
        );
        ui.painter()
            .hline(p.x + 18. ..=p.x + 474., p.y + 159., Stroke::new(1., LINE));
        heading(
            ui,
            p + vec2(18., 184.),
            "If they adjust from the river start",
            17.,
            GOLD,
        );
        row(
            215.,
            "Change in their best EV per deal",
            self.opponent.best_response_delta(),
        );
        label(
            ui,
            p + vec2(18., 240.),
            format!(
                "Their best EV   {}  to  {} bb",
                delta(self.opponent.original.best_response),
                delta(self.opponent.candidate.best_response)
            ),
            15.,
            MUTED,
        );
        label(
            ui,
            p + vec2(18., 268.),
            "They can also change their earlier moves.",
            15.,
            MUTED,
        );
        let Some((cards, amount, unplayed)) = self.largest else {
            return;
        };
        ui.painter()
            .rect_filled(rect(lower.x, lower.y, 846., 62.), 12, WELL);
        for (i, c) in cards.into_iter().enumerate() {
            card(
                ui,
                rect(lower.x + 14. + 35. * i as f32, lower.y + 9., 30., 43.),
                c,
            );
        }
        let title = if amount < 0. {
            "All opposing hands lose EV here. Smallest loss"
        } else {
            "Largest gain for one opposing hand here"
        };
        heading(ui, lower + vec2(94., 19.), title, 16., TEXT);
        let detail = if unplayed {
            "This hand skips this line in the solve, but could reach it by changing earlier play."
        } else {
            "We compare all possible opposing hands here, even those that usually skip this line."
        };
        label(ui, lower + vec2(94., 43.), detail, 14., MUTED);
        right(
            ui,
            lower + vec2(828., 21.),
            format!("{} bb", change(amount)),
            17.,
            TEXT,
        );
    }
}
