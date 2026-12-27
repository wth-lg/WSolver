//! One pass through the graded decisions. Only row and action indices identify a choice.
use super::{panel::loss, *};
use chop_solver::tree::Kind;
use history::{analysis::ActionValue, batch::Status, review::Position};
use std::cmp::Reverse;

pub(super) struct Drill {
    order: Vec<usize>,
    index: usize,
    picked: Option<usize>,
    answered: usize,
    cost: f64,
    recorded: f64,
}

impl Drill {
    pub(super) fn new(report: &Report) -> Self {
        // Start with the last hand in the list. Keep its streets in order so
        // a river question can't give away the next card on a turn question.
        let mut order: Vec<_> = report.ranked.iter().map(|r| r.request_index).collect();
        order.sort_by_key(|&i| {
            let row = &report.rows[i];
            (Reverse(row.hand_index), row.decision_index)
        });
        Self {
            order,
            index: 0,
            picked: None,
            answered: 0,
            cost: 0.,
            recorded: 0.,
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        report: &Report,
        records: &[Record],
    ) -> bool {
        let row = &report.rows[self.order[self.index]];
        let Status::Graded {
            actions,
            observed_index,
            ev_loss_bb,
            ..
        } = &row.status
        else {
            unreachable!("only graded rows are ranked")
        };
        let review = records[row.hand_index]
            .review
            .as_ref()
            .expect("graded hand");
        let d = &review.decisions[row.decision_index];
        let p = r.min;
        heading(ui, p + vec2(0., 17.), "Session retry", 23., TEXT);
        label(
            ui,
            p + vec2(186., 18.),
            format!("Decision {} of {}", self.index + 1, self.order.len()),
            15.,
            MINT,
        );
        let key = shortcut(ui);
        if button(
            ui,
            rect(r.right() - 152., p.y, 152., 34.),
            "Back to session",
            None,
        ) {
            return true;
        }
        scene(ui, p + vec2(0., 54.), d);
        let area = rect(p.x + 370., p.y + 54., 430., 408.);
        let name = |i: usize| action(actions[i].kind, actions[i].to_bb, d.observed.to_call_bb);
        let best = actions
            .iter()
            .map(|a| a.ev_bb)
            .fold(f32::NEG_INFINITY, f32::max);
        // Match the original grade's f32 subtraction before widening for totals.
        let cost = |i: usize| f64::from(best - actions[i].ev_bb);
        if let Some(choice) = self.picked {
            let delta = ev_loss_bb - cost(choice);
            let (title, color) = if delta > 0. {
                (format!("{} less EV loss", loss(delta)), MINT)
            } else if delta < 0. {
                (format!("{} more EV loss", loss(-delta)), GOLD)
            } else {
                ("Same EV loss".into(), TEXT)
            };
            heading(ui, area.min + vec2(0., 19.), title, 22., color);
            label(
                ui,
                area.min + vec2(0., 55.),
                format!(
                    "Your loss   {}     ·     Recorded loss   {}",
                    loss(cost(choice)),
                    loss(*ev_loss_bb)
                ),
                15.,
                TEXT,
            );
            feedback(ui, area, actions, choice, *observed_index, best, name);
            let last = self.index + 1 == self.order.len();
            if button(
                ui,
                rect(r.right() - 282., p.y + 495., 126., 42.),
                "Try again",
                None,
            ) {
                self.picked = None;
            } else if button(
                ui,
                rect(r.right() - 144., p.y + 495., 144., 42.),
                if last { "Start over" } else { "Next decision" },
                Some(MINT),
            ) || matches!(key, Some(Key::Enter | Key::Space)) && !last
            {
                if last {
                    *self = Self::new(report);
                } else {
                    self.index += 1;
                    self.picked = None;
                }
            }
        } else if let Some(i) = choices(ui, area, actions, name, key) {
            self.picked = Some(i);
            if self.answered == self.index {
                self.answered += 1;
                self.cost += cost(i);
                self.recorded += ev_loss_bb;
            }
        }
        ui.painter()
            .hline(r.x_range(), p.y + 478., Stroke::new(1., LINE));
        if self.picked.is_some() {
            label(
                ui,
                p + vec2(0., 502.),
                format!(
                    "First attempts   ·   {} of {} answered",
                    self.answered,
                    self.order.len()
                ),
                14.,
                MUTED,
            );
            heading(
                ui,
                p + vec2(0., 527.),
                format!(
                    "EV loss   {}     /     Recorded   {}",
                    loss(self.cost),
                    loss(self.recorded)
                ),
                16.,
                TEXT,
            );
        } else {
            label(
                ui,
                p + vec2(0., 510.),
                "Only your first attempt counts. You can retry each decision.",
                15.,
                MUTED,
            );
            right(
                ui,
                pos2(r.right(), p.y + 510.),
                "Esc   ·   Back to session",
                14.,
                MUTED,
            );
        }
        false
    }
}

fn action(kind: Kind, to: f32, price: f64) -> String {
    match kind {
        Kind::Fold => "Fold".into(),
        Kind::Check => "Check".into(),
        Kind::Call => format!("Call {} bb", chips(price as f32)),
        Kind::Bet => format!("Bet {} bb", chips(to)),
        Kind::Raise => format!("Raise to {} bb", chips(to)),
        Kind::AllIn => format!("All-in to {} bb", chips(to)),
    }
}

fn scene(ui: &mut Ui, p: Pos2, d: &Decision) {
    let (hero, role) = match d.hero {
        Position::Oop => (d.oop.seat, "Out of position"),
        Position::Ip => (d.ip.seat, "In position"),
    };
    let x = p.x + 18.;
    let surface = rect(p.x, p.y, 346., 408.);
    ui.painter().rect_filled(surface, 12, WELL);
    ui.painter()
        .rect_filled(surface.with_max_y(p.y + 205.), 12, rgb(22, 59, 60));
    heading(ui, pos2(x, p.y + 24.), format!("{:?}", d.street), 16., TEXT);
    right(ui, pos2(x + 310., p.y + 24.), "Hold’em", 14., MINT);
    for (i, card_name) in d.board.iter().enumerate() {
        card(
            ui,
            rect(x + i as f32 * 64., p.y + 46., 54., 68.),
            parse_card(card_name).unwrap(),
        );
    }
    for (i, card_name) in d.hero_cards.iter().enumerate() {
        card(
            ui,
            rect(x + i as f32 * 53., p.y + 132., 46., 58.),
            parse_card(card_name).unwrap(),
        );
    }
    heading(ui, pos2(x + 121., p.y + 150.), "Your hand", 16., TEXT);
    label(ui, pos2(x + 121., p.y + 175.), role, 15., MINT);
    let paid = d
        .line
        .iter()
        .rev()
        .find(|a| a.seat == hero)
        .map_or(0., |a| a.to_bb);
    for (i, (title, amount)) in [
        ("Pot now", d.pot_before_bb),
        ("To call", d.observed.to_call_bb),
        ("Effective left", d.stack_start_bb - paid),
    ]
    .into_iter()
    .enumerate()
    {
        let a = pos2(x + 106. * i as f32, p.y + 231.);
        label(ui, a, title, 13., MUTED);
        fit(
            ui,
            rect(a.x, a.y + 11., 102., 24.),
            &format!("{} bb", chips(amount as f32)),
            16.,
            TEXT,
        );
    }
    ui.painter()
        .hline(x..=x + 310., p.y + 278., Stroke::new(1., LINE));
    label(ui, pos2(x, p.y + 298.), "This street so far", 14., MUTED);
    if d.line.is_empty() {
        label(ui, pos2(x, p.y + 330.), "You act first.", 15., TEXT);
    }
    for (i, a) in d.line.iter().enumerate() {
        let y = p.y + 324. + i as f32 * 22.;
        let (who, color) = if a.seat == hero {
            ("You", MINT)
        } else {
            ("Opponent", TEXT)
        };
        label(ui, pos2(x, y), who, 14., color);
        right(
            ui,
            pos2(x + 310., y),
            action(a.kind, a.to_bb as f32, a.to_call_bb),
            14.,
            color,
        );
    }
}

fn choices(
    ui: &Ui,
    r: Rect,
    actions: &[ActionValue],
    name: impl Fn(usize) -> String,
    key: Option<Key>,
) -> Option<usize> {
    let p = r.min;
    heading(ui, p + vec2(0., 20.), "What would you do?", 22., TEXT);
    label(
        ui,
        p + vec2(0., 55.),
        "Choose an action or press its number key.",
        15.,
        MUTED,
    );
    let step = (266. / actions.len() as f32).min(74.);
    for (i, a) in actions.iter().enumerate() {
        let n = (i + 1).to_string();
        let b = rect(p.x, p.y + 88. + step * i as f32, r.width(), step - 9.);
        let response = hit(ui, b, ("retry action", i));
        let hot = response.hovered() || response.has_focus();
        let color = match a.kind {
            Kind::Fold => BLUE,
            Kind::Check | Kind::Call => MINT,
            _ => GOLD,
        };
        ui.painter().rect_filled(
            b,
            9,
            if hot {
                WELL.lerp_to_gamma(color, 0.12)
            } else {
                WELL
            },
        );
        outline(ui, b, 9, if hot { color } else { LINE });
        let k = b.left_center() + vec2(31., 0.);
        ui.painter()
            .rect_filled(Rect::from_center_size(k, vec2(26., 26.)), 6, color);
        ui.painter()
            .text(k, Align2::CENTER_CENTER, &n, bold(15.), INK);
        heading(ui, k + vec2(34., 0.), name(i), 18., TEXT);
        if response.clicked() || key.is_some_and(|k| Some(k) == Key::from_name(&n)) {
            return Some(i);
        }
    }
    paragraph(
        ui,
        r.with_min_y(p.y + 365.),
        "This uses the same ranges and sizes as your session, with no rake. The cash result stays hidden.",
        MUTED,
    );
    None
}

fn feedback(
    ui: &Ui,
    r: Rect,
    actions: &[ActionValue],
    choice: usize,
    original: usize,
    best: f32,
    name: impl Fn(usize) -> String,
) {
    let x = r.left();
    let y = r.top() + 100.;
    label(ui, pos2(x + 10., y), "Action", 14., MUTED);
    right(ui, pos2(r.right() - 115., y), "Frequency", 14., MUTED);
    right(ui, pos2(r.right() - 10., y), "EV (bb)", 14., MUTED);
    let step = (204. / actions.len() as f32).min(52.);
    for (i, a) in actions.iter().enumerate() {
        let row = rect(x, y + 18. + i as f32 * step, r.width(), step - 4.);
        let color = if a.ev_bb == best { MINT } else { TEXT };
        ui.painter().rect_filled(
            row,
            6,
            if a.ev_bb == best {
                rgb(25, 60, 62)
            } else {
                WELL
            },
        );
        let tag = match (i == choice, i == original) {
            (true, true) => "Both",
            (true, _) => "You",
            (_, true) => "Recorded",
            _ => "",
        };
        let mid = row.center().y;
        label(ui, pos2(x + 10., mid), name(i), 15., color);
        right(ui, pos2(x + 226., mid), tag, 13., MUTED);
        right(
            ui,
            pos2(r.right() - 115., mid),
            format!("{:.2}%", a.probability * 100.),
            14.,
            color,
        );
        right(
            ui,
            pos2(r.right() - 10., mid),
            format!("{:.4}", a.ev_bb + 0.),
            15.,
            color,
        );
    }
    let top = actions.iter().position(|a| a.ev_bb == best).unwrap();
    heading(
        ui,
        pos2(x, r.top() + 339.),
        format!("Highest EV   ·   {}   ·   {:.4} bb", name(top), best + 0.),
        16.,
        MINT,
    );
    paragraph(
        ui,
        r.with_min_y(r.top() + 363.),
        "EV is the average payoff from this street’s start. Frequency shows how often the model plays each action.",
        MUTED,
    );
}

fn shortcut(ui: &Ui) -> Option<Key> {
    if ui.ctx().text_edit_focused() || !ui.memory(|m| m.allows_interaction(ui.layer_id())) {
        return None;
    }
    let focused = ui.ctx().egui_wants_keyboard_input();
    ui.input(|input| {
        input.events.iter().find_map(|event| match event {
            Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } if input.focused
                && modifiers.is_none()
                && !(focused && matches!(key, Key::Enter | Key::Space)) =>
            {
                Some(*key)
            }
            _ => None,
        })
    })
}
