use super::*;

impl Snapshot {
    pub(super) fn comparison(&self, grade: Grade) -> String {
        if grade == Grade::Missed {
            return "The solve stopped short of its target. These values can change, so this answer has no score.".into();
        }
        let chosen = &self.choices[self.chosen];
        let mut others = self
            .choices
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != self.chosen);
        let Some((i, other)) = others.clone().max_by(|a, b| a.1.ev.total_cmp(&b.1.ev)) else {
            return "This was the only available move. There’s no alternative to compare.".into();
        };
        let alternative = move_label(&other.action, i).0;
        if chosen.loss == 0. && other.loss == 0. {
            return format!(
                "Your choice and {alternative} tie for best EV. Both have zero estimated loss, even if the mix differs."
            );
        }
        if matches!(grade, Grade::Close(_)) {
            let (leader, gap) = if chosen.loss == 0. {
                (move_label(&chosen.action, self.chosen).0, other.loss)
            } else {
                (alternative, chosen.loss)
            };
            let amount = if gap < 0.001 {
                "less than 0.001".to_owned()
            } else {
                bb(gap.into())
            };
            return format!(
                "{leader} is ahead by {amount} bb. A gap this small can change as the solve improves."
            );
        }
        if chosen.loss == 0. {
            return format!(
                "Your choice has the highest measured EV. It leads {alternative} by {} bb.",
                bb(other.loss.into())
            );
        }
        if others.all(|(_, c)| c.frequency < chosen.frequency)
            && let Some(note) = mix_note(self.choices.iter().map(|c| (c.action, c.frequency, c.ev)))
        {
            return note;
        }
        format!(
            "{alternative} has {} bb more net EV than your choice against this strategy.",
            bb(chosen.loss.into())
        )
    }

    pub(super) fn notes(&self, ui: &Ui, p: Pos2, right: f32, wide: bool, grade: Grade) -> f32 {
        let width = if wide {
            right - p.x
        } else {
            (right - p.x - 28.) / 2.
        };
        let text = |at: Pos2, key: &str, s: String, color| {
            let galley = ui
                .painter()
                .layout(s.clone(), FontId::proportional(15.), color, width);
            let area = Rect::from_min_size(at, galley.size());
            ui.painter().galley(at, galley, color);
            readout(ui, area, key, || s.clone());
            area.bottom()
        };
        let bottom = text(p, "comparison", self.comparison(grade), TEXT);
        let mix = "Hand mix shows how often the solver plays each move with these cards. A frequent move can earn less.";
        let mix = text(pos2(p.x, bottom + 8.), "mix", mix.into(), MUTED);
        let next = if wide {
            pos2(p.x, mix + 12.)
        } else {
            p + vec2(width + 28., 0.)
        };
        let ev = "Net EV is the average return after bets paid this street. Loss is the gap to the highest EV before rounding.";
        let ev = text(next, "net", ev.into(), MUTED);
        let reach = text(
            pos2(next.x, ev + 8.),
            "reach",
            "Line reach measures how often this path occurs across all hands.".into(),
            MUTED,
        );
        reach.max(mix)
    }
}
