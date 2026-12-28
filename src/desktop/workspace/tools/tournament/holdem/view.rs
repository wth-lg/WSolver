use super::*;

pub(super) fn frequency(mix: &[f32], i: usize) -> String {
    let p = mix[i];
    if p > 0. && p < 0.0001 {
        "<0.01%".into()
    } else if p > 0.9999 && mix.iter().enumerate().any(|(j, &q)| j != i && q > 0.) {
        ">99.99%".into()
    } else {
        format!("{:.2}%", 100. * p)
    }
}

pub(super) fn mix_bar(ui: &Ui, end: Pos2, p: f32, color: Color32) {
    let bar = rect(end.x - 74., end.y, 74., 3.);
    ui.painter().rect_filled(bar, 2, LINE);
    ui.painter()
        .rect_filled(bar.with_max_x(bar.left() + p * bar.width()), 2, color);
}

fn value(v: Option<f64>) -> String {
    match v {
        None => "—".into(),
        Some(0.) => "0.0000".into(),
        Some(x) if x.abs() < 0.00005 => "≈0".into(),
        Some(x) => format!("{x:+.4}"),
    }
}

impl Comparison {
    pub(super) fn show(
        &self,
        ui: &Ui,
        area: Rect,
        gap: f32,
        line: &[&str],
        hand: &str,
    ) -> Result<(), String> {
        let layout = &self.awards.layout;
        let d = layout.tree().decision(line)?;
        let node = &self.chips.nodes[d.index];
        let row = node
            .combos
            .iter()
            .position(|c| c.cards == hand)
            .ok_or("Hand unavailable")?;
        let chips = &node.combos[row];
        let awards = &self.awards.scaled_nodes[d.index].combos[row];
        if node.actions.len() != 2 {
            return Err("This lesson requires a two-action decision.".into());
        }
        let bb = [0, 1].map(|i| chips.ev[i].map(f64::from));
        let prize = [0, 1].map(|i| self.awards.action_ev(d.index, row, i));
        let fixed = !layout.tree().spot().locks.is_empty();

        let side = area.with_min_x(area.right() - (area.width() * 0.39).min(480.));
        self.details(ui, side, gap, fixed);
        let main = area.with_max_x(side.left() - gap);
        panel(ui, main);
        let r = main.shrink(18.);
        let x = r.left();
        let y = r.top();
        let extra = (r.height() - 468.).clamp(0., 150.);
        let w = 48. + extra * 0.12;
        let hero = layout.ranges()[d.player][row].cards;
        let player = if d.player == 0 {
            "OOP · acts first"
        } else {
            "IP · acts last"
        };
        for (left, title, cards) in [
            (x, "River board", layout.board()),
            (r.right() - 2. * w - 8., player, &hero[..]),
        ] {
            heading(ui, pos2(left, y + 9.), title, 15., MUTED);
            for (i, &c) in cards.iter().enumerate() {
                card(
                    ui,
                    rect(left + i as f32 * (w + 8.), y + 30., w, 1.36 * w),
                    c,
                );
            }
        }
        let prompt = if fixed {
            "OOP checked. IP bet 5.25 bb into 5.25 bb."
        } else if d.player == 1 {
            "OOP bet 10 bb into 10 bb. Can queens call?"
        } else {
            "10 bb in the pot. Should OOP bet or check?"
        };
        let top = y + 128. + extra * 0.3;
        heading(ui, pos2(x, top), prompt, 20., TEXT);
        let col = (r.width() - 114.) / 2.;
        let step = 51. + extra * 0.12;
        let first = top + 99. + extra * 0.1;
        label(ui, pos2(x + 10., first - 36.), "Action · bb", 14., MUTED);
        for (i, a) in node.actions.iter().enumerate() {
            let cy = first + i as f32 * step;
            ui.painter()
                .rect_filled(rect(x, cy - 21., r.width(), step - 6.), 8, WELL);
            heading(ui, pos2(x + 10., cy), action(a, i).0, 16., TEXT);
        }
        for (end, title, color, mix, ev, values) in [
            (
                r.right() - col,
                "Chips",
                MINT,
                &chips.strategy,
                "EV · bb",
                bb,
            ),
            (
                r.right(),
                "Prize ICM",
                GOLD,
                &awards.strategy,
                "EV · units",
                prize,
            ),
        ] {
            let pct = end - col * 0.55;
            let center = pos2(end - col / 2., first - 63.);
            ui.painter()
                .text(center, Align2::CENTER_CENTER, title, bold(18.), color);
            right(ui, pos2(pct, first - 36.), "Frequency", 14., MUTED);
            right(ui, pos2(end - 12., first - 36.), ev, 14., MUTED);
            for (i, &p) in mix.iter().enumerate() {
                let cy = first + i as f32 * step;
                right(ui, pos2(pct, cy), frequency(mix, i), 16., color);
                right(ui, pos2(end - 12., cy), value(values[i]), 16., TEXT);
                mix_bar(ui, pos2(pct, cy + 14.), p, color);
            }
        }
        let note = first + 2. * step - 5.;
        paragraph(
            ui,
            rect(x, note, r.width(), 44.),
            "EV is the average result for this hand and action. Chips count from the river start. Prize changes count from before the hand.",
            MUTED,
        );
        let lesson = note + 68. + extra * 0.18;
        let comparison;
        let (title, why) = if bb.contains(&None) || prize.contains(&None) {
            (
                "No value for this action",
                "A dash means no compatible opponent hand reached this decision.",
            )
        } else if self.chips.outcome.stopped == Stop::Deadline
            || self.awards.stopped == Stop::Deadline
        {
            (
                "Time limit",
                "These strategies are provisional. Compare the gains before drawing a conclusion.",
            )
        } else if fixed && let ([Some(fold), Some(call)], [Some(pass), Some(take)]) = (bb, prize) {
            comparison = format!(
                "Compared with folding, a call gains {:.3} bb but costs {:.3} prize units. Losing to kings leaves you with 9 ticks against the third player’s 20. Only two places pay.",
                call - fold,
                pass - take
            );
            ("Call for chips, fold for prizes", comparison.as_str())
        } else if hand == "KsKh" {
            (
                "Kings bet for value",
                "Kings beat queens. Betting can earn an extra call. Compare this with threes, which can win only when queens fold.",
            )
        } else {
            (
                "More bluffs, fewer calls for prizes",
                "A losing call hurts the chance of a paid finish. Queens call less often, and threes bluff more. Switch between Threes and Queens to compare.",
            )
        };
        heading(ui, pos2(x, lesson), title, 19., MINT);
        paragraph(ui, r.with_min_y(lesson + 19.), why, TEXT);
        Ok(())
    }

    fn details(&self, ui: &Ui, side: Rect, gap: f32, fixed: bool) {
        let setup = side.with_max_y(side.top() + side.height() * 0.54);
        panel(ui, setup);
        let r = setup.shrink(15.);
        let x = r.left();
        let y = r.top();
        let scale = self.awards.grid.ticks_per_bb;
        heading(ui, pos2(x, y + 10.), "Tournament", 18., TEXT);
        right(
            ui,
            pos2(r.right(), y + 10.),
            "Prizes   60 / 40 / 0",
            15.,
            GOLD,
        );
        let step = (r.height() * 0.103).min(34.);
        let column = |i: usize| r.right() - (2 - i) as f32 * r.width() * 0.2;
        label(ui, pos2(x, y + 42.), "Seat · ticks", 14., MUTED);
        for (i, name) in ["Pre-hand", "In pot", "Behind"].iter().enumerate() {
            right(ui, pos2(column(i), y + 42.), name, 14., MUTED);
        }
        for (i, name) in ["OOP · first", "IP · last", "Inactive"].iter().enumerate() {
            let cy = y + 42. + (i + 1) as f32 * step;
            label(ui, pos2(x, cy), name, 15., TEXT);
            let paid = self.paid[i];
            let stack = self.stacks[i];
            for (j, n) in [stack, paid, stack - paid].iter().enumerate() {
                right(ui, pos2(column(j), cy), n, 15., TEXT);
            }
        }
        let cy = y + 48. + 4. * step;
        label(
            ui,
            pos2(x, cy),
            format!("Ticks per bb   {scale}   ·   Equal skill   ·   No rake or raises"),
            14.,
            MUTED,
        );
        let note = if fixed {
            "OOP always checks. IP always bets with 3s3d (30%), QdQc (20%) or KsKh (50%). Chip EV splits ties evenly. For ICM the selected seat gets the odd tick."
        } else {
            "No fixed actions. OOP starts with 3s3d or KsKh equally often. IP holds QsQh. Either player can bet the pot. Ties split evenly."
        };
        paragraph(ui, r.with_min_y(cy + 19.), note, TEXT);
        self.progress(ui, side.with_min_y(setup.bottom() + gap), fixed);
    }

    fn progress(&self, ui: &Ui, area: Rect, fixed: bool) {
        panel(ui, area);
        let r = area.shrink(15.);
        let x = r.left();
        let y = r.top();
        let chip = &self.chips.outcome;
        let c = chip.progress;
        let a = &self.awards;
        let p = a.progress;
        heading(ui, pos2(x, y + 9.), "Compact Stock", 17., TEXT);
        right(ui, pos2(r.right(), y + 9.), "Gains · OOP / IP", 14., MUTED);
        let step = (r.height() * 0.31).min(84.);
        let status = |cy, color, stop, rounds, gains: String, target: String| {
            let reason = match stop {
                Stop::Target => "Target met",
                Stop::Iterations => "Limit",
                Stop::Deadline => "Time limit",
            };
            let progress = format!("{rounds} rounds · {reason}");
            label(ui, pos2(x, cy), progress, 14., color);
            right(ui, pos2(r.right(), cy), gains, 14., TEXT);
            label(ui, pos2(x, cy + 22.), target, 14., MUTED);
        };
        let goal = chip.layout.tree().spot().target_exploitability;
        status(
            y + 41.,
            MINT,
            chip.stopped,
            c.iterations,
            format!("{:.7} / {:.7} bb", c.gain[0], c.gain[1]),
            format!(
                "Mean {:.7}% of pot   ·   Target {goal}% of pot",
                c.exploitability_pct
            ),
        );
        status(
            y + 41. + step,
            GOLD,
            a.stopped,
            p.iterations,
            format!("{:.7} / {:.7} units", p.gain[0], p.gain[1]),
            format!(
                "Mean {:.7} units   ·   Target {} units",
                p.mean_gain, a.options.target
            ),
        );
        let note = if fixed {
            "Gain is how much each player could improve alone, keeping the fixed actions."
        } else {
            "The mixes are provisional at the round limit. Gain is how much each player could improve alone."
        };
        paragraph(ui, r.with_min_y(y + 37. + 2. * step), note, MUTED);
    }
}
