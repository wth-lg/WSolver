use super::*;
impl Score {
    pub(super) fn show(&self, ui: &mut Ui, r: Rect, node: &Decision, hand: &Hand, id: u64) {
        let difference = if self.points > 0. && self.points < 0.01 {
            "<0.01".to_owned()
        } else {
            format!("{:.2}", self.points)
        };
        let distance = format!("{} percentage points", difference);
        heading(ui, r.min + vec2(0., 13.), &distance, 21., MINT);
        let why = "The share to move between actions to match the measured mix.";
        label(ui, r.min + vec2(0., 41.), why, 14., MUTED);
        announce(
            ui,
            r.with_max_y(r.top() + 55.),
            ("mix difference", id),
            || format!("{distance}. {why}"),
        );
        let x = r.left();
        let w = r.width() - 16.;
        let header = r.top() + 79.;
        label(ui, pos2(x, header), "Action", 14., MUTED);
        for (i, name) in ["Yours", "Measured", "EV (bb)"].iter().enumerate() {
            right(
                ui,
                pos2(x + w * (0.52 + i as f32 * 0.24), header),
                name,
                14.,
                MUTED,
            );
        }
        let mut list = ui.new_child(
            UiBuilder::new().max_rect(r.with_min_y(header + 15.).with_max_y(r.bottom() - 210.)),
        );
        let peak = hand.frequency.iter().copied().fold(0., f32::max);
        let best = hand.best_ev();
        ScrollArea::vertical()
            .id_salt(("mix result", id))
            .show(&mut list, |ui| {
                for (i, action) in node.actions.iter().enumerate() {
                    let (_, row) =
                        ui.allocate_space(vec2(w, if node.actions.len() >= 6 { 26. } else { 32. }));
                    let y = row.center().y;
                    let name = move_label(action, i).0;
                    let yours = format!("{:.2}%", self.predicted[i] as f64 / 100.);
                    let measured = if self.measured[i] > 0. && self.measured[i] < 0.0001 {
                        "<0.01%".into()
                    } else if (0.9999..1.).contains(&self.measured[i]) {
                        ">99.99%".into()
                    } else {
                        format!("{:.2}%", self.measured[i] * 100.)
                    };
                    let ev = bb(hand.ev[i].into());
                    let most = hand.frequency[i] == peak;
                    let high = hand.ev[i] == best;
                    ui.painter().text(
                        row.left_center(),
                        Align2::LEFT_CENTER,
                        &name,
                        fit(ui, &name, 15., w * 0.31),
                        TEXT,
                    );
                    right(ui, pos2(x + w * 0.52, y), &yours, 15., TEXT);
                    right(
                        ui,
                        pos2(x + w * 0.76, y),
                        &measured,
                        15.,
                        if most { MINT } else { TEXT },
                    );
                    right(
                        ui,
                        row.right_center(),
                        &ev,
                        15.,
                        if high { MINT } else { TEXT },
                    );
                    readout(ui, row, ("forecast result", id, i), || {
                        format!(
                            "{name}. Yours {yours}. Measured {measured}{}. EV {ev} big blinds{}.",
                            if most { ", most frequent" } else { "" },
                            if high { ", highest value" } else { "" }
                        )
                    });
                }
            });
        let y = r.bottom() - 190.;
        let key = "Highlights mark the most frequent move and the highest EV.";
        label(ui, pos2(x, y), key, 14., MUTED);
        ui.painter()
            .hline(r.x_range(), y + 17., Stroke::new(1., LINE));
        let delta = self.forecast_ev - self.measured_ev;
        for (i, (name, value)) in [
            ("Your mix EV", self.forecast_ev),
            ("Measured mix EV", self.measured_ev),
            ("Your EV − measured EV", delta),
            ("Cost vs best single action", self.cost),
        ]
        .into_iter()
        .enumerate()
        {
            let y = y + 36. + i as f32 * 27.;
            let sign = if i == 2 && value > 0. { "+" } else { "" };
            let amount = format!("{sign}{}", bb(value));
            label(ui, pos2(x, y), name, 15., TEXT);
            right(
                ui,
                pos2(r.right() - 16., y),
                format!("{amount} bb"),
                15.,
                TEXT,
            );
            readout(ui, rect(x, y - 12., w, 24.), ("forecast EV", id, i), || {
                format!("{name} {amount} big blinds")
            });
        }
    }
}
