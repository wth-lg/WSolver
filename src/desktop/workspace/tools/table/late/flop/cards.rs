//! Edit a separate draft. The old decisions remain intact until Start flop.
use super::*;
use crate::desktop::fields;
use chop_solver::cards::{card_name, parse_board};

const FIELD: &str = "Two hand cards, then three flop cards";
const NAMES: [&str; 5] = ["Hand 1", "Hand 2", "Flop 1", "Flop 2", "Flop 3"];

fn text(v: [u8; 5]) -> String {
    v.map(card_name).join(" ")
}

fn parse(s: &str) -> Result<[u8; 5], &'static str> {
    if s.len() > 128 {
        return Err("Use five cards, for example Ad Ks Ah 7d 2c.");
    }
    let clean = s
        .replace('♣', "c")
        .replace('♦', "d")
        .replace('♥', "h")
        .replace('♠', "s")
        .replace(['\u{fe0e}', '\u{fe0f}'], "")
        .replace("10", "T");
    let cards = parse_board(&clean)
        .map_err(|_| "Use different cards. Write each as a rank and suit, like Ad or Ks.")?;
    cards
        .try_into()
        .map_err(|_| "Enter exactly five cards. Put your two cards first.")
}

pub(in super::super) struct Editor {
    pub(super) node: usize,
    pub(super) seat: usize,
    draft: Draft,
}

pub(in super::super::super) struct Draft {
    value: String,
    slot: usize,
    focus: bool,
    original: [u8; 5],
    last: [u8; 5],
}

pub(in super::super::super) enum Edit {
    Cancel,
    Start([u8; 5]),
}

impl Editor {
    pub(super) fn new(view: &Play) -> Self {
        let [h, k] = view.cards.hand();
        let [a, b, c] = view.cards.flop();
        let original = [h, k, a, b, c];
        Self {
            node: view.node,
            seat: view.seat,
            draft: Draft::new(original),
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, row: Rect, r: Rect, n: Node) -> Option<Edit> {
        self.draft.show(ui, row, r, "Start flop", |ui, row| {
            let width = (row.width() + 8.) / 3.;
            for (i, name) in SEATS.iter().enumerate() {
                let b = rect(row.left() + i as f32 * width, row.top(), width - 8., 37.);
                let live = n.live_mask() & (1 << (i + 3)) != 0;
                let pressed = ui
                    .add_enabled_ui(live, |ui| {
                        let selected = self.seat == i + 3;
                        let resp =
                            keyed_button(ui, b, name, selected.then_some(BLUE), ("edit seat", i));
                        resp.widget_info(|| {
                            WidgetInfo::selected(Role::RadioButton, live, selected, *name)
                        });
                        ui.ctx()
                            .accesskit_node_builder(resp.id, |a| a.set_selected(selected));
                        resp.clicked()
                    })
                    .inner;
                if live && pressed {
                    self.seat = i + 3;
                }
                if !live {
                    ui.painter()
                        .rect_filled(b, 7, Color32::from_black_alpha(122));
                }
            }
        })
    }
}

impl Draft {
    pub(in super::super::super) fn new(original: [u8; 5]) -> Self {
        Self {
            value: text(original),
            slot: 2,
            focus: true,
            original,
            last: original,
        }
    }

    pub(in super::super::super) fn show(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        r: Rect,
        submit_name: &str,
        top: impl FnOnce(&mut Ui, Rect),
    ) -> Option<Edit> {
        let title = "Change cards";
        heading(ui, row.left_center(), title, 20., TEXT);
        let hint = "Keep preflop moves and start again on the flop.";
        label(ui, row.left_center() + vec2(162., 0.), hint, 15., MUTED);
        readout(ui, row, "card editor", || format!("{title}. {hint}"));
        if button(
            ui,
            rect(row.right() - 251., row.top(), 104., row.height()),
            "Cancel",
            None,
        ) || (can_focus(ui) && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
        {
            return Some(Edit::Cancel);
        }
        panel(ui, r);
        let r = r.shrink(21.);
        let x = r.left() + r.width() * 0.48;
        let field = rect(x, r.top() + 91., r.right() - x, 40.);
        if self.focus && can_focus(ui) {
            self.focus = false;
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(FIELD)));
        }
        top(ui, rect(x, r.top(), field.width(), 37.));
        heading(ui, pos2(x, r.top() + 66.), FIELD, 15., TEXT);
        fields::input(ui, field, FIELD, &mut self.value, false);
        ui.ctx()
            .accesskit_node_builder(ui.make_persistent_id(FIELD), |a| a.set_label(FIELD));
        let draft = parse(&self.value);
        let submit = ui
            .add_enabled_ui(draft.is_ok(), |ui| {
                button(
                    ui,
                    row.with_min_x(row.right() - 139.),
                    submit_name,
                    draft.is_ok().then_some(MINT),
                )
            })
            .inner;
        if let Ok(cards) = draft {
            self.last = cards;
            if submit {
                return Some(Edit::Start(cards));
            }
        }
        let cards = self.last;
        for (i, &c) in cards.iter().enumerate() {
            let left = r.left() + i as f32 * 76. + if i >= 2 { 20. } else { 0. };
            let b = rect(left, r.top() + 31., 64., 91.);
            let active = i == self.slot;
            let response = hit(ui, b, ("card slot", i));
            ui.ctx()
                .accesskit_node_builder(response.id, |a| a.set_selected(active));
            response.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    response.enabled(),
                    active,
                    format!("{} · {}", NAMES[i], card_names(&[c])),
                )
            });
            if response.clicked() {
                self.slot = i;
                ui.ctx().request_discard("New card slot");
            }
            let hot = response.hovered() || response.has_focus();
            let color = if active {
                MINT
            } else if hot {
                TEXT
            } else {
                MUTED
            };
            heading(ui, pos2(left + 7., r.top() + 8.), NAMES[i], 14., color);
            card(ui, b, c);
            if active || hot {
                outline(ui, b.expand(4.), 9, color);
                if active {
                    outline(ui, b.expand(5.), 10, color);
                }
            }
        }
        let msg = match draft {
            Ok(_) => format!(
                "Replacing {}. Choose a new card below or select a card already in use to swap.",
                NAMES[self.slot]
            ),
            Err(e) => format!("{e} The deck edits the last valid cards."),
        };
        let tip = rect(r.left(), r.top() + 148., r.width() - 143., 43.);
        paragraph(ui, tip, &msg, if draft.is_ok() { TEXT } else { GOLD });
        if button(
            ui,
            rect(r.right() - 130., r.top() + 141., 130., 38.),
            "Reset cards",
            None,
        ) {
            self.value = text(self.original);
            self.focus = true;
            self.slot = 2;
            ui.ctx().request_discard("Reset hand and board");
        }
        readout(ui, r.with_max_y(r.top() + 183.), "swap", || msg.clone());
        self.deck(ui, r.with_min_y(r.top() + 193.), cards);
        None
    }

    fn deck(&mut self, ui: &Ui, r: Rect, mut cards: [u8; 5]) {
        let size = vec2(r.width() / 13., r.height() / 4.);
        let h = (size.y - 12.).min(85.).min(size.x * 1.14);
        for i in 0..52 {
            let c = (12 - i % 13) * 4 + i / 13;
            let offset = vec2(
                (f32::from(i % 13) + 0.5) * size.x,
                (f32::from(i / 13) + 0.5) * size.y,
            );
            let b = Rect::from_center_size(r.min + offset, vec2(h * 0.79, h));
            let response = hit(ui, b, ("flop deck", c));
            let used = cards.iter().position(|x| *x == c);
            let name = card_names(&[c]);
            response.widget_info(|| WidgetInfo::labeled(Role::Button, response.enabled(), &name));
            ui.ctx().accesskit_node_builder(response.id, |a| {
                let slot = NAMES[self.slot];
                let hint = match used {
                    Some(pos) => format!("Swap {} with {slot}", NAMES[pos]),
                    None => format!("Replace {slot}"),
                };
                a.set_description(hint);
            });
            card(ui, b, c);
            if used.is_some() {
                ui.painter()
                    .rect_filled(b, 7, Color32::from_black_alpha(97));
                outline(ui, b.expand(2.), 8, MINT);
            }
            if response.hovered() || response.has_focus() {
                outline(ui, b.expand(4.), 9, TEXT);
            }
            if response.clicked() {
                if let Some(j) = used {
                    cards.swap(j, self.slot)
                } else {
                    cards[self.slot] = c
                }
                self.value = text(cards);
                self.slot = (self.slot + 1) % 5;
                ui.ctx().request_discard("Updated card selection");
                return;
            }
        }
    }
}
