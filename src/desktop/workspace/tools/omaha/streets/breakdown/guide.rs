use super::*;

fn visits(p: f64) -> String {
    let x = 1000. * p;
    if x == 0. {
        "0".into()
    } else if x < 0.05 {
        "<0.1".into()
    } else if x > 999.95 && x < 1000. {
        ">999.9".into()
    } else if x >= 1000. {
        "1,000".into()
    } else {
        format!("{x:.1}")
    }
}

impl Mix {
    pub(super) fn group_title(&self, title: &str) -> String {
        let kept = self.filters.description();
        if kept.is_empty() {
            title.to_string()
        } else if self.chosen.is_none() {
            kept
        } else {
            format!("{kept}  +  {title}")
        }
    }

    pub(super) fn read_mix(&self, ui: &Ui, left: Rect, right_panel: Rect, m: &Measurement) {
        let groups = self.groups();
        let (_, title, g) = groups
            .iter()
            .find(|row| row.0 == self.chosen)
            .unwrap_or(&groups[0]);
        let a = &self.moves[self.action];
        let freq = g.actions[self.action];
        let overall = self.book.group(|_| true).actions[self.action]
            .within
            .unwrap_or_default();
        let joint = g.share * freq.within.unwrap_or_default();
        let whole = visits(g.share);
        let together = visits(joint);
        let action = visits(overall);
        let group = self.group_title(title);
        let name = format!("{group}   ·   {}", a.name);
        let intro =
            "Imagine reaching this decision 1,000 times. Counts are averages, rounded here.";
        let width = ui
            .painter()
            .layout_no_wrap(name.clone(), bold(21.), TEXT)
            .size()
            .x;
        heading(
            ui,
            left.min + vec2(0., 16.),
            &name,
            21. * (left.width() / width).min(1.),
            TEXT,
        );
        label(ui, left.min + vec2(0., 51.), intro, 14., MUTED);
        readout(ui, left.with_max_y(left.top() + 62.), "guide intro", || {
            format!("{name}. {intro}")
        });
        let (moves, within) = if g.share < 0.001 {
            (format!("{} of 1,000",visits(freq.within.unwrap_or_default())),"This group is rare. Imagine 1,000 visits with these hands alone, and count how often you take this move.".to_string())
        } else {
            (
                format!("{together} of {whole}"),
                format!(
                    "Start with this group. Count the times you choose {}. One hand can use several moves.",
                    a.name
                ),
            )
        };
        let (comes, share) = match freq.contribution {
            None => (
                "Unused".to_string(),
                "The strategy never uses this move. There is no share to divide among the groups."
                    .to_string(),
            ),
            Some(p) if overall < 0.001 || g.share < 0.001 => (
                format!("{} of 1,000", visits(p)),
                format!(
                    "Count 1,000 uses of this move, however rare. The selected group accounts for {} of them.",
                    visits(p)
                ),
            ),
            Some(_) => (
                format!("{together} of {action}"),
                format!(
                    "Across all hands, you take the move {action} times. Of those, {together} come from this group."
                ),
            ),
        };
        let notes = [
            (
                "1   How often do you have this group?",
                pct(g.share),
                format!("{whole} of 1,000"),
                format!(
                    "{} of {} hands match. Some reach this decision more often, so each hand carries its own weight.",
                    g.members.len(),
                    self.book.rows().len()
                ),
                MINT,
            ),
            (
                "2   How often do you take this move with it?",
                rate(freq.within),
                moves,
                within,
                MINT,
            ),
            (
                "3   What share of this move comes from the group?",
                rate(freq.contribution),
                comes,
                share,
                BLUE,
            ),
        ];
        let step = (left.height() - 76.) / 3.;
        for (i, (question, value, count, text, ink)) in notes.into_iter().enumerate() {
            let box_ = rect(
                left.left(),
                left.top() + 75. + i as f32 * step,
                left.width(),
                step - 9.,
            );
            ui.painter().rect_filled(box_, 9, WELL);
            let inner = box_.shrink(14.);
            heading(ui, inner.min + vec2(0., 10.), question, 16., TEXT);
            let end = inner.right();
            right(ui, pos2(end, inner.top() + 11.), &value, 20., ink);
            right(ui, pos2(end, inner.top() + 48.), &count, 15., ink);
            paragraph(
                ui,
                inner.with_min_y(inner.top() + 33.).with_max_x(end - 133.),
                &text,
                MUTED,
            );
            readout(ui, box_, ("guide step", i), || {
                format!("{question} {value}. {count}. {text}")
            });
        }
        let side = right_panel;
        let status = if m.status.starts_with("Provisional") {
            "The solver stopped above its goal. These rates can still move. Try more rounds before relying on a close decision."
        } else {
            "The score above measures the entire game. Even a small gap can hide an error in a rare hand."
        };
        let selection = if self.board.len() == 5 {
            "Choose a made hand or blocker group. Pick exact cards to require all of them. Keep group lets you combine filters."
        } else {
            "Keep a group, then try Draw filters. One hand can match several draws. Exact cards must all be present."
        };
        let follow = if self.moves.len() > 1 {
            "Show hands reveals which two cards count. Practice group hides the answers and draws hands by their weight here."
        } else {
            "There’s only one legal move here. Return to the explorer and take that move to reach the next decision."
        };
        let step = (side.height() - 55.) / 3.;
        for (i, (title, text, color)) in [
            ("How precise is it?", status, m.color),
            ("Narrow the range", selection, BLUE),
            ("Try one hand", follow, MINT),
        ]
        .into_iter()
        .enumerate()
        {
            let box_ = rect(
                side.left(),
                side.top() + i as f32 * step,
                side.width(),
                step,
            );
            heading(ui, box_.min + vec2(0., 15.), title, 18., color);
            paragraph(ui, box_.with_min_y(box_.top() + 36.), text, MUTED);
            readout(ui, box_, ("guide note", i), || format!("{title} {text}"));
        }
    }
}
