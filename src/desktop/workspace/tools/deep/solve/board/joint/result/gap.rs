use super::*;

impl Answer {
    pub(in super::super) fn gap(&mut self, ui: &Ui, head: Rect, area: Rect) {
        if self.trace.open {
            self.trace.show(ui, head, area, self.tuning);
            return;
        }
        heading(
            ui,
            head.left_center(),
            "How accurate is this solve?",
            20.,
            TEXT,
        );
        if button(
            ui,
            head.with_min_x(head.right() - 171.),
            "Back to prices",
            None,
        ) || key(ui, Key::Escape)
        {
            self.explaining = false;
            ui.ctx().request_discard("Return to the same prices");
            return;
        }
        if self.trace.available()
            && (button(
                ui,
                rect(head.right() - 339., head.top(), 159., head.height()),
                "Gap by round",
                Some(MINT),
            ) || key(ui, Key::G))
        {
            self.trace.open = true;
            ui.ctx().request_discard("Review gap checks");
            return;
        }
        let ev = self.solution.evaluation();
        let blind = f64::from(self.info.chips.blind);
        let pot = f64::from(self.info.chips.pot) / blind;
        let value = ev.gap() / blind;
        let percent = 100. * value / pot;
        let top = area.with_max_y(area.top() + (area.height() * 0.24).clamp(110., 172.));
        ui.painter().rect_filled(top, 13, rgb(16, 51, 52));
        let at = top.left_center() + vec2(22., 0.);
        let label_pct = format!("{percent:.5}% of pot");
        let chips = format!("{value:.5} bb in a {pot:.2} bb pot");
        heading(ui, at - vec2(0., 16.), &label_pct, 25., MINT);
        label(ui, at + vec2(0., 21.), &chips, 15., TEXT);
        let explain = "For each player, hold the opponent’s strategy fixed and find the most that player could earn. The local gap is the average of the two gains.";
        paragraph(
            ui,
            top.shrink(20.)
                .with_min_x(at.x + 319.)
                .with_min_y(at.y - 31.),
            explain,
            TEXT,
        );
        readout(ui, top, "gap average", || {
            format!("{label_pct}. {chips}. {explain}")
        });
        let bottom = area.with_min_y(area.bottom() - (area.height() * 0.27).clamp(124., 183.));
        let row = area
            .with_min_y(top.bottom() + 13.)
            .with_max_y(bottom.top() - 13.);
        for (i, values) in ev.seats.iter().enumerate() {
            let half = if i == 0 {
                row.with_max_x(row.center().x - 7.)
            } else {
                row.with_min_x(row.center().x + 7.)
            };
            panel(ui, half);
            let b = half.shrink(23.);
            let who = self.info.seats[i];
            heading(ui, b.left_top() + vec2(0., 9.), who, 19., TEXT);
            let mut spoken = format!("{who}. Values at the start of this turn.");
            let gain = (values.best - values.played).max(0.);
            for (j, (name, v)) in [
                ("Current strategy", values.played),
                ("Best response", values.best),
                ("Possible gain", gain),
            ]
            .into_iter()
            .enumerate()
            {
                let y = b.top() + 47. + j as f32 * ((b.height() - 65.) * 0.5).min(54.);
                let text = format!("{:+.5} bb", v / blind);
                let color = if j == 2 { MINT } else { TEXT };
                label(ui, pos2(b.left(), y), name, 16., color);
                right(ui, pos2(b.right(), y), &text, 16., color);
                spoken += &format!(" {name} {text}.");
            }
            readout(ui, half, ("seat gain", i), || spoken.clone());
        }
        panel(ui, bottom);
        let b = bottom.shrink(20.);
        let note = "The values cover each player’s full range from the start of the turn. They assume fixed earlier moves, the chosen bet sizes and no rake. The gap does not tell you how far off a single hand’s price could be.";
        heading(
            ui,
            b.left_top() + vec2(0., 9.),
            "Can a frequent move have a lower price?",
            17.,
            TEXT,
        );
        let text = format!(
            "Yes. Frequencies average earlier rounds of learning. Small price differences can change as you solve longer. {note}"
        );
        paragraph(ui, b.with_min_y(b.top() + 30.), &text, MUTED);
        readout(ui, bottom, "gap limits", || text.clone());
    }
}
