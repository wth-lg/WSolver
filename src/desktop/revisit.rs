//! A detached exercise. The question renderer gets no access to the saved answer.
mod result;

use super::{model::display_chips, paint::*};
use eframe::egui::*;
use wsolver::{
    navigation::{Action, Kind},
    play::retry::{Question, Retry, Seat},
};

pub(super) struct Panel {
    retry: Retry,
    selected: Option<usize>,
    focus: bool,
}

impl Panel {
    pub(super) fn new(retry: Retry) -> Self {
        Self {
            retry,
            selected: None,
            focus: true,
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, r: Rect, back: &str) {
        let q = self.retry.question();
        let focus = std::mem::take(&mut self.focus);
        ui.ctx().accesskit_node_builder(ui.layer_id().id, |n| {
            n.set_modal();
            n.set_label("River practice");
        });
        heading(ui, r.min + vec2(0., 18.), "River practice", 25., TEXT);
        if button(ui, rect(r.right() - 158., r.top(), 158., 36.), back, None) && !repeating(ui) {
            ui.close();
            return;
        }
        let body = r.with_min_y(r.top() + 94.).with_max_y(r.bottom() - 64.);
        let left = body.with_max_x(r.left() + r.width() * 0.43);
        let side = body.with_min_x(left.right() + 30.);
        situation(ui, q, left, r.width());
        let next = if let Some(column) = self.selected {
            let grade = self.retry.score(column).expect("displayed retry column");
            if result::show(ui, q, side, grade, column, focus) {
                None
            } else {
                Some(column)
            }
        } else {
            prompt(ui, q, side, focus)
        };
        if next != self.selected {
            self.selected = next;
            self.focus = true;
            ui.ctx().request_discard("Change river practice view");
        }
        ui.painter()
            .hline(r.x_range(), r.bottom() - 43., Stroke::new(1., LINE));
        let note = "Practice only. Your saved answer and session totals stay unchanged.";
        label(ui, r.left_bottom() - vec2(0., 16.), note, 14., MUTED);
        right(
            ui,
            r.right_bottom() - vec2(0., 16.),
            "Esc to go back",
            14.,
            MUTED,
        );
        readout(ui, r.with_min_y(r.bottom() - 36.), "replay note", || {
            format!("{note} Escape to go back.")
        });
    }
}

// A held activation must never submit the next focused control.
fn repeating(ui: &Ui) -> bool {
    ui.input(|i| {
        i.events.iter().any(|e| {
            matches!(
                e,
                Event::Key {
                    key: Key::Enter | Key::Space,
                    pressed: true,
                    repeat: true,
                    ..
                }
            )
        })
    })
}

fn name(a: Action) -> String {
    let n = display_chips(a.amount);
    match a.kind {
        Kind::Check => "Check".into(),
        Kind::Fold => "Fold".into(),
        Kind::Bet => format!("Bet {n} bb"),
        Kind::Call => format!("Call {n} bb"),
        Kind::Raise => format!("Raise to {n} bb"),
        Kind::AllIn => format!("All-in to {n} bb"),
    }
}

fn choice(q: &Question, i: usize) -> String {
    let mut a = q.choices[i];
    if a.kind == Kind::Call {
        a.amount = q.price;
    }
    name(a)
}

fn situation(ui: &Ui, q: &Question, r: Rect, width: f32) {
    let mut line = String::from("River start");
    for step in &q.line {
        let who = if step.actor == Seat::Oop { "OOP" } else { "IP" };
        line.push_str(&format!("   ›   {who} {}", name(step.action)));
    }
    let top = r.min - vec2(0., 31.);
    label(ui, top, &line, 16., MUTED);
    readout(
        ui,
        rect(top.x, top.y - 14., width, 28.),
        "river line",
        || line.replace(" bb", " big blinds"),
    );

    let p = q.actor as usize;
    let seat = if p == 0 {
        "Out of position (OOP)"
    } else {
        "In position (IP)"
    };
    let felt = r.with_max_y(r.bottom() - 131.);
    ui.painter().rect_filled(felt, 14, rgb(20, 55, 53));
    let h = ((felt.height() - 114.) / 2.).min(93.);
    for (y, cards, title) in [
        (
            felt.top() + felt.height() * 0.25,
            q.board.as_slice(),
            "Board",
        ),
        (felt.top() + felt.height() * 0.75, q.hand.as_slice(), seat),
    ] {
        let mid = pos2(felt.center().x, y + 12.);
        ui.painter().text(
            mid - vec2(0., h / 2. + 18.),
            Align2::CENTER_CENTER,
            title,
            bold(15.),
            TEXT,
        );
        let w = h * 0.72;
        for (i, &c) in cards.iter().enumerate() {
            let off = (i as f32 - (cards.len() - 1) as f32 / 2.) * (w + 8.);
            card(
                ui,
                Rect::from_center_size(mid + vec2(off, 0.), vec2(w, h)),
                c,
            );
        }
    }
    let call = if q.price > 0. {
        format!("{} bb", display_chips(q.price))
    } else {
        "Free check".into()
    };
    for (i, (title, value)) in [
        ("Pot", format!("{} bb", display_chips(q.pot))),
        ("To call", call),
        ("You paid", format!("{} bb", display_chips(q.paid[p]))),
        ("They paid", format!("{} bb", display_chips(q.paid[1 - p]))),
        ("Your stack", format!("{} bb", display_chips(q.behind[p]))),
        (
            "Their stack",
            format!("{} bb", display_chips(q.behind[1 - p])),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let x = r.left() + (i % 2) as f32 * (r.width() / 2. + 8.);
        let y = felt.bottom() + 28. + (i / 2) as f32 * 37.;
        label(ui, pos2(x, y), title, 14., MUTED);
        right(
            ui,
            pos2(x + r.width() / 2. - 8., y),
            value,
            16.,
            if i < 2 { MINT } else { TEXT },
        );
    }
    readout(ui, r, "river situation", || {
        format!(
            "Board {}. Your hand {}. {seat}. Pot {} big blinds. {} to call. You paid {}, opponent paid {}. Stacks left {} and {} big blinds.",
            card_names(&q.board),
            card_names(&q.hand),
            q.pot,
            q.price,
            q.paid[p],
            q.paid[1 - p],
            q.behind[p],
            q.behind[1 - p]
        )
    });
}

fn prompt(ui: &Ui, q: &Question, r: Rect, focus: bool) -> Option<usize> {
    heading(ui, r.min + vec2(0., 21.), "What would you do?", 23., TEXT);
    let hint = "Choose a move to compare it with your saved answer.";
    label(ui, r.min + vec2(0., 54.), hint, 15., MUTED);
    readout(ui, r.with_max_y(r.top() + 68.), "prompt", || {
        format!("What would you do? {hint}")
    });
    let keys = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5];
    let shortcut = ui.input(|s| {
        s.events.iter().find_map(|e| match e {
            Event::Key {
                key,
                modifiers,
                pressed: true,
                repeat: false,
                ..
            } if s.focused && modifiers.is_none() => Some(*key),
            _ => None,
        })
    });
    let active = !focus && ui.memory(|m| m.allows_interaction(ui.layer_id()));
    let n = q.choices.len() as f32;
    let step = ((r.height() - 104.) / n).min(88.);
    let mut picked = None;
    for (i, a) in q.choices.iter().enumerate() {
        let tile = rect(
            r.left(),
            r.top() + 90. + step * i as f32,
            r.width(),
            step - 10.,
        );
        let title = choice(q, i);
        let extra = if matches!(a.kind, Kind::Raise | Kind::AllIn) {
            format!("Pay {} bb more", display_chips(q.cost(i).unwrap()))
        } else {
            String::new()
        };
        let b = hit(ui, tile, ("retry choice", i));
        if focus && i == 0 {
            b.request_focus();
        }
        b.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!("{}. {title} {extra}", i + 1)
                    .trim_end()
                    .replace(" bb", " big blinds"),
            )
        });
        let hot = b.hovered() || b.has_focus();
        ui.painter().rect_filled(
            tile,
            10,
            if hot {
                rgb(43, 57, 76)
            } else {
                rgb(34, 44, 60)
            },
        );
        outline(ui, tile, 10, if hot { TEXT } else { LINE });
        let key = tile.left_center() + vec2(29., 0.);
        ui.painter()
            .rect_filled(Rect::from_center_size(key, vec2(28., 28.)), 6, WELL);
        ui.painter()
            .text(key, Align2::CENTER_CENTER, i + 1, bold(15.), TEXT);
        heading(ui, tile.left_center() + vec2(58., 0.), title, 18., TEXT);
        right(ui, tile.right_center() - vec2(16., 0.), extra, 15., MUTED);
        if active && (shortcut == Some(keys[i]) || b.clicked() && !repeating(ui)) {
            picked.get_or_insert(i);
        }
    }
    label(
        ui,
        r.left_bottom() - vec2(0., 10.),
        format!("Press 1–{} or use Tab and Return.", q.choices.len()),
        14.,
        MUTED,
    );
    picked
}
