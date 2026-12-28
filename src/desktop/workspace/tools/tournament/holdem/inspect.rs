use super::*;
use crate::desktop::model::{display_chips as bb, schedule_name};
use wsolver::navigation::Kind;

pub(super) struct Report {
    pair: Comparison,
    entry: usize,
    node: usize,
    hand: usize,
}

fn amount(n: f64) -> String {
    if n == 0. {
        "0".into()
    } else if n.abs() < 0.0001 || n.abs() >= 1000. {
        format!("{n:.3e}")
    } else {
        format!("{n:.5}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .into()
    }
}

fn action_name(action: &wsolver::navigation::Action, paid: f32) -> String {
    match action.kind {
        Kind::Call => format!("Call {}", bb(action.amount - paid)),
        Kind::Raise => format!("Raise to {}", bb(action.amount)),
        Kind::AllIn => format!("All-in to {}", bb(action.amount)),
        _ => study_action(action, 0).0,
    }
}

impl Report {
    pub fn new(pair: Comparison, entry: usize) -> Self {
        Self {
            pair,
            entry,
            node: entry,
            hand: 0,
        }
    }

    pub fn show(&mut self, ui: &mut Ui, area: Rect, gap: f32) {
        let pair = &self.pair;
        let nodes = &pair.chips.nodes;
        let layout = &pair.awards.layout;
        let side = area.with_min_x(area.right() - area.width() * 0.37);
        panel(ui, side);
        pair.summary(ui, side.shrink(16.));
        let main = area.with_max_x(side.left() - gap);
        panel(ui, main);
        let r = main.shrink(16.);
        let x = r.left();
        let y = r.top();
        let old = self.node;
        let study = self.entry;
        for (i, (text, dest, k)) in [
            ("Start", 0, Key::Home),
            (
                "Previous",
                (old + nodes.len() - 1) % nodes.len(),
                Key::ArrowLeft,
            ),
            ("Next", (old + 1) % nodes.len(), Key::ArrowRight),
            ("Study line", study, Key::End),
        ]
        .into_iter()
        .enumerate()
        {
            if button(ui, rect(x + 97. * i as f32, y, 91., 32.), text, None) || key(ui, k) {
                self.node = dest;
            }
        }
        if old != self.node {
            self.hand = 0;
        }
        let node = &nodes[self.node];
        let seat = ["OOP", "IP"][node.player];
        let index = format!("Decision {} / {}", self.node + 1, nodes.len());
        right(ui, pos2(r.right(), y + 16.), index, 15., MUTED);
        let line = if self.node == study {
            "Study line"
        } else {
            "Other line"
        };
        let mut path = vec![line.to_owned()];
        let mut put = [0.; 2];
        for (i, key) in node.line.iter().enumerate() {
            let parent = layout
                .tree()
                .decision(&node.line[..i])
                .expect("reported line");
            let action = parent.choice(key).expect("legal action").action;
            put[parent.player] = action.amount;
            path.push(format!(
                "{} {}",
                ["OOP", "IP"][parent.player],
                action_name(&action, 0.)
            ));
        }
        if node.line.is_empty() {
            path.push("Street start".into());
        }
        paragraph(
            ui,
            rect(x, y + 42., r.width(), 40.),
            path.join("  ›  "),
            MINT,
        );
        let paid = put[node.player];
        let pot = layout.tree().spot().pot + put[0] + put[1];
        let call = put[1 - node.player] - paid;
        let context = format!(
            "{seat} to act   ·   Pot {} bb   ·   {} bb to call",
            bb(pot),
            bb(call)
        );
        heading(ui, pos2(x, y + 91.), context, 18., TEXT);
        for (i, &c) in layout.board().iter().enumerate() {
            card(ui, rect(x + 45. * i as f32, y + 116., 39., 53.), c);
        }
        let hands = &node.combos;
        if key(ui, Key::ArrowDown) {
            self.hand = (self.hand + 1) % hands.len();
        }
        if key(ui, Key::ArrowUp) {
            self.hand = (self.hand + hands.len() - 1) % hands.len();
        }
        let menu = rect(r.right() - 166., y + 119., 166., 40.);
        let mut child = ui.new_child(UiBuilder::new().max_rect(menu));
        child.spacing_mut().interact_size.y = 37.;
        ComboBox::from_id_salt(("prize hand", self.node))
            .width(menu.width())
            .height(238.)
            .selected_text(format!(
                "{}   ·   {}/{}",
                hands[self.hand].cards,
                self.hand + 1,
                hands.len()
            ))
            .show_ui(&mut child, |ui| {
                let row = 25.;
                ScrollArea::vertical().show_rows(ui, row, hands.len(), |ui, rows| {
                    for j in rows {
                        if ui
                            .selectable_label(j == self.hand, &hands[j].cards)
                            .clicked()
                        {
                            self.hand = j;
                            ui.close();
                            ui.ctx().request_discard("Select a holding");
                        }
                    }
                });
            });
        for (i, &c) in layout.ranges()[node.player][self.hand]
            .cards
            .iter()
            .enumerate()
        {
            card(
                ui,
                rect(menu.left() - 101. + 45. * i as f32, y + 116., 39., 53.),
                c,
            );
        }
        self.actions(ui, r, paid);
    }

    fn actions(&self, ui: &Ui, r: Rect, paid: f32) {
        let x = r.left();
        let y = r.top();
        let node = &self.pair.chips.nodes[self.node];
        let award = &self.pair.awards;
        let chips = &node.combos[self.hand];
        let prizes = &award.scaled_nodes[self.node].combos[self.hand];
        let col = |fraction: f32| x + fraction * r.width();
        let top = y + 201.;
        label(ui, pos2(x, top), "Action · bb", 14., MUTED);
        let step = ((r.bottom() - top - 69.) / node.actions.len() as f32).min(58.);
        for (i, a) in node.actions.iter().enumerate() {
            let cy = top + 12. + (i as f32 + 0.5) * step;
            ui.painter()
                .rect_filled(rect(x, cy - step / 2. + 2., r.width(), step - 4.), 6, WELL);
            label(ui, pos2(x + 6., cy), action_name(a, paid), 14., TEXT);
        }
        let column = |hand: &chop_solver::solve::ComboReport,
                      name: &str,
                      color,
                      freq,
                      ev,
                      unit: &str,
                      value: &dyn Fn(usize) -> Option<f64>| {
            let a = col(freq);
            let b = col(ev);
            right(ui, pos2(a, top), name, 14., color);
            right(ui, pos2(b, top), unit, 14., MUTED);
            let live = hand.reach > 0. && hand.ev[0].is_some();
            for i in 0..node.actions.len() {
                let cy = top + 12. + (i as f32 + 0.5) * step;
                if live {
                    right(
                        ui,
                        pos2(a, cy),
                        view::frequency(&hand.strategy, i),
                        15.,
                        color,
                    );
                    view::mix_bar(ui, pos2(a, cy + 12.), hand.strategy[i], color);
                    right(
                        ui,
                        pos2(b, cy),
                        value(i).map_or_else(|| "—".into(), amount),
                        15.,
                        TEXT,
                    );
                } else {
                    right(
                        ui,
                        pos2(b, cy),
                        if hand.reach == 0. {
                            "No own reach"
                        } else {
                            "No opponent reach"
                        },
                        14.,
                        MUTED,
                    );
                }
            }
        };
        column(chips, "Chip mix", MINT, 0.39, 0.575, "EV · bb", &|i| {
            chips.ev[i].map(f64::from)
        });
        column(
            prizes,
            "Prize mix",
            GOLD,
            0.79,
            0.985,
            "EV · units",
            &|i| award.action_ev(self.node, self.hand, i),
        );
        paragraph(
            ui,
            r.with_min_y(r.bottom() - 47.),
            "EV is the average result against each strategy. Chips count from the street start, prizes from before funding. Left/right change line. Up/down change hand.",
            MUTED,
        );
    }
}

impl Comparison {
    fn summary(&self, ui: &Ui, r: Rect) {
        let ch = &self.chips.outcome;
        let c = ch.progress;
        let aw = &self.awards;
        let p = aw.progress;
        let x = r.left();
        let y = r.top();
        let step = (r.height() * 0.28).min(160.);
        heading(
            ui,
            pos2(x, y + 9.),
            format!("Compact {}", schedule_name(aw.options.method)),
            18.,
            TEXT,
        );
        right(
            ui,
            pos2(r.right(), y + 9.),
            if aw.storage == Mode::Physical {
                "Physical"
            } else {
                "Shared suits"
            },
            14.,
            MUTED,
        );
        let status = |top: f32,
                      title: &str,
                      color,
                      stop,
                      rounds,
                      seconds: f64,
                      gain: [f64; 2],
                      mean,
                      target,
                      unit: &str,
                      bytes: usize| {
            let reason = match stop {
                Stop::Target => "Target met",
                Stop::Iterations => "Round limit",
                Stop::Deadline => "Time limit",
            };
            heading(ui, pos2(x, top), title, 16., color);
            right(ui, pos2(r.right(), top), reason, 15., color);
            let elapsed = if seconds < 0.001 {
                "<1 ms".into()
            } else {
                format!("{seconds:.3} s")
            };
            let rows = [
                format!(
                    "OOP gain {}   ·   IP gain {}",
                    amount(gain[0]),
                    amount(gain[1])
                ),
                format!(
                    "Mean {}{unit}   ·   Target {}{unit}",
                    amount(mean),
                    amount(target)
                ),
                format!("{rounds} rounds  ·  {elapsed}  ·  {bytes} B est."),
            ];
            for (i, text) in rows.iter().enumerate() {
                label(ui, pos2(x, top + 25. + i as f32 * 22.), text, 14., TEXT);
            }
        };
        let spot = aw.layout.tree().spot();
        status(
            y + 50.,
            "Chips · bb",
            MINT,
            ch.stopped,
            c.iterations,
            c.seconds,
            c.gain,
            c.exploitability_pct,
            spot.target_exploitability.into(),
            "% pot",
            ch.estimated_bytes,
        );
        status(
            y + 50. + step,
            "Prizes · units",
            GOLD,
            aw.stopped,
            p.iterations,
            p.seconds,
            p.gain,
            p.mean_gain,
            aw.options.target,
            "",
            aw.estimated_bytes,
        );
        let dead: u64 = self.paid[2..].iter().map(|&v| u64::from(v)).sum();
        let rule = if aw.grid.odd_tick == OddTick::Oop {
            "OOP"
        } else {
            "IP"
        };
        let note = format!(
            "Gain is what one seat can improve alone. Prize targets use absolute units. A limit means provisional play.\n\nTicks per bb   {}   ·   Inactive seats paid {dead} {}.\nChips split evenly on ties. ICM gives {rule} any extra tick.",
            aw.grid.ticks_per_bb,
            if dead == 1 { "tick" } else { "ticks" }
        );
        paragraph(ui, r.with_min_y(y + 29. + step * 2.), note, MUTED);
    }
}
