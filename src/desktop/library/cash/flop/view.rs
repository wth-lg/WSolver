use super::{Family, Line, Preview, Request, Setup, Study, cash};
use crate::desktop::{fields, library::cash::practice, paint::*};
use chop_solver::cards::{Card, card_name, parse_board};
use eframe::egui::*;

pub(in super::super) const ENTRY: &str = "Study another flop";
const PICK: &str = "Pick cards";
const FIELD: &str = "Flop cards";

pub(in super::super) struct Picker {
    line: Line,
    board: String,
    back: &'static str,
    focus: bool,
    deck: bool,
    confirm: bool,
    pub(in super::super) original: Option<Request>,
    pub(in super::super) request: Option<Request>,
    pub(in super::super) preview: Option<Box<Preview>>,
}

impl Picker {
    pub(in super::super) fn new(family: Option<Family>) -> Self {
        Self {
            line: family.map_or(Line::HeadsUp(2), Line::Six),
            board: "Qc 8h 3s".into(),
            back: "Back to Ready cash",
            focus: true,
            deck: false,
            confirm: false,
            original: None,
            request: None,
            preview: None,
        }
    }

    pub(in super::super) fn filtered(
        family: Option<Family>,
        raised: bool,
        cards: [Card; 3],
        training: bool,
    ) -> Self {
        let line = family.map_or(Line::HeadsUp(usize::from(raised)), Line::Six);
        Self {
            line,
            original: Some(Request { line, board: cards }),
            board: cards.map(card_name).join(" "),
            back: if training {
                "Back to practice"
            } else {
                "Back to report"
            },
            ..Self::new(family)
        }
    }

    pub(in super::super) fn take(self) -> Option<(Setup, Option<Study>)> {
        let q = self.preview?;
        (self.request == Some(q.request)).then_some((q.setup, q.ready))
    }

    pub(in super::super) fn show(&mut self, ui: &mut Ui, r: Rect, error: Option<&str>) -> bool {
        let p = r.min;
        let area = |x, y, w, h| Rect::from_min_size(p + vec2(x, y), vec2(w, h));
        heading(ui, p + vec2(0., 18.), ENTRY, 25., TEXT);
        let six = matches!(self.line, Line::Six(_));
        let rules = if six {
            "100 bb each   ·   Blinds 0.5 / 1 bb   ·   No rake"
        } else {
            "20 bb each   ·   Blinds 0.5 / 1 bb   ·   No rake"
        };
        label(ui, p + vec2(255., 18.), rules, 16., MUTED);
        readout(ui, area(0., 0., 660., 36.), "flop title", || {
            format!("{ENTRY}. {rules}")
        });
        if button(ui, area(714., 0., 176., 36.), self.back, None) {
            ui.close();
            return false;
        }
        heading(ui, p + vec2(0., 74.), "Preflop line", 18., TEXT);
        right(
            ui,
            p + vec2(424., 74.),
            "Raises show totals in bb",
            15.,
            MUTED,
        );
        let mut changed = false;
        if six {
            let lead = "Three players fold. The button opens to 2.5 bb.";
            let tail = match self.line {
                Line::Six(Family::SmallBlind) => "The big blind folds. The button calls 6.5 bb.",
                _ => "The big blind adds 1.5 bb to match the button.",
            };
            label(ui, p + vec2(0., 113.), lead, 16., TEXT);
            label(ui, p + vec2(0., 245.), tail, 16., TEXT);
            readout(ui, area(0., 94., 424., 39.), "before raise", || lead.into());
            readout(ui, area(0., 226., 424., 39.), "after raise", || tail.into());
        }
        let lines = if six { 2 } else { cash::LINES.len() };
        for i in 0..lines {
            let (choice, name, top) = if six {
                let (family, name) = if i == 0 {
                    (Family::BigBlind, "Small blind folds   ·   Big blind calls")
                } else {
                    (Family::SmallBlind, "Small blind raises to 9")
                };
                (Line::Six(family), name.to_owned(), 137.)
            } else {
                let line = cash::LINES[i];
                let name = line
                    .iter()
                    .enumerate()
                    .map(|(j, &(seat, action))| {
                        use wsolver::table::Action::*;
                        let player = if seat == 0 { "Button" } else { "BB" };
                        match action {
                            Call if j == 0 => format!("{player} limps"),
                            Call => format!("{player} calls"),
                            Check => format!("{player} checks"),
                            RaiseTo(n) if line.len() < 4 => {
                                format!("{player} raises to {}", n as f32 / 2.)
                            }
                            RaiseTo(n) => format!("{player} to {}", n as f32 / 2.),
                            Fold => format!("{player} folds"),
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("  ·  ");

                (Line::HeadsUp(i), name, 96.)
            };
            let selected = self.line == choice;
            let response = keyed_button(
                ui,
                area(0., top + i as f32 * 44., 424., 37.),
                &name,
                selected.then_some(MINT),
                ("cash line", i),
            );
            if selected {
                ui.painter()
                    .circle_filled(response.rect.left_center() + vec2(13., 0.), 4., INK);
            }
            response.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    true,
                    selected,
                    format!("{name}, in big blinds"),
                )
            });
            if response.clicked() && !selected {
                self.line = choice;
                changed = true;
            }
        }
        heading(ui, p + vec2(0., 341.), FIELD, 18., TEXT);
        right(
            ui,
            p + vec2(424., 341.),
            "Use T for ten and c, d, h or s",
            15.,
            MUTED,
        );
        let id = ui.make_persistent_id(FIELD);
        if self.focus && ui.memory(|m| m.allows_interaction(ui.layer_id())) {
            self.focus = false;
            ui.memory_mut(|m| m.request_focus(id));
        }
        changed |= fields::input(ui, area(0., 363., 198., 40.), FIELD, &mut self.board, false);
        ui.ctx()
            .accesskit_node_builder(id, |n| n.set_label("Flop cards, for example Qc 8h 3s"));
        let toggle = if self.deck { "Done" } else { PICK };
        let pick = keyed_button(ui, area(210., 363., 118., 40.), toggle, None, PICK);
        pick.widget_info(|| WidgetInfo::labeled(Role::Button, true, toggle));
        if pick.clicked() {
            self.deck = !self.deck;
            self.confirm = false;
        }
        if button(ui, area(340., 363., 84., 40.), "Clear", None) {
            self.board.clear();
            changed = true;
            self.focus = !self.deck;
        }
        let mut cards = (self.board.len() <= 32)
            .then(|| parse_board(&self.board).ok())
            .flatten()
            .filter(|v| v.len() <= 3)
            .unwrap_or_default();
        let detail = area(455., 60., 435., 451.);
        if self.deck && deck(ui, detail, &mut cards) {
            self.board = cards
                .iter()
                .copied()
                .map(card_name)
                .collect::<Vec<_>>()
                .join(" ");
            changed = true;
        }
        if changed {
            self.preview = None;
            self.confirm = false;
            ui.ctx().request_discard("Refresh cash preview");
        }

        for (i, &c) in cards.iter().enumerate() {
            card(ui, area(i as f32 * 67., 420., 58., 79.), c);
        }
        readout(ui, area(0., 420., 200., 79.), "cash cards", || {
            card_names(&cards)
        });
        let note = if six {
            "Two players see this flop. Their starting ranges are assumptions you can edit in Study."
        } else {
            "The chart assumes a checkdown after preflop. Study uses the hands that reach this flop."
        };
        paragraph(ui, area(210., 425., 214., 80.), note, MUTED);
        readout(ui, area(210., 425., 214., 80.), "chart assumption", || {
            note.into()
        });
        self.request = cards.try_into().ok().map(|board| Request {
            line: self.line,
            board,
        });
        if self.deck {
            return false;
        }
        let Some(q) = self
            .preview
            .as_ref()
            .filter(|q| Some(q.request) == self.request)
        else {
            let (msg, col) = if self.request.is_none() {
                ("Enter three different cards, like Qc 8h 3s.", CORAL)
            } else if let Some(e) = error {
                (e, CORAL)
            } else {
                ("Checking ranges and memory…", MUTED)
            };
            paragraph(ui, detail, msg, col);
            readout(ui, detail, "cash status", || msg.into());
            return false;
        };
        q.details(ui, detail);
        ui.painter()
            .hline(r.x_range(), p.y + 526., Stroke::new(1., LINE));
        let saved_hint;
        let (title, hint) = if self.confirm {
            (
                "Replace Study",
                "This replaces your current Study and clears unsaved edits.",
            )
        } else if q.ready.is_some() {
            (
                "Open ready result",
                "Solved on this exact line and board. No new solve needed.",
            )
        } else if !q.setup.line.is_empty() {
            let line =
                crate::desktop::solutions::decision(&q.setup.line).expect("checked cash line");
            saved_hint = format!("After solving   ·   {line}");
            ("Open draft", saved_hint.as_str())
        } else if let Some(order) = q.saved_order {
            let pick = keyed_button(
                ui,
                area(469., 546., 219., 46.),
                "Use saved order",
                Some(BLUE),
                ("reorder", q.request),
            );
            pick.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    true,
                    format!("Use saved order {order}. Preview only."),
                )
            });
            if pick.clicked() && !practice::repeating(ui) {
                self.board = order.to_owned();
                self.preview = None;
                self.request = None;
                ui.ctx().request_discard("Preview saved order");
                return false;
            }
            saved_hint = format!("Saved as {order}. Open draft keeps your card order.");
            ("Open draft", saved_hint.as_str())
        } else {
            (
                "Open draft",
                "Unsolved draft. Edit it in Study, then choose Solve spot.",
            )
        };
        heading(
            ui,
            p + vec2(0., 569.),
            hint,
            16.,
            if self.confirm { GOLD } else { TEXT },
        );
        readout(
            ui,
            area(
                0.,
                546.,
                if q.saved_order.is_some() { 460. } else { 547. },
                46.,
            ),
            "cash handoff",
            || hint.into(),
        );
        if self.confirm && button(ui, area(558., 546., 130., 46.), "Keep Study", None) {
            self.confirm = false;
            return false;
        }
        let go = keyed_button(
            ui,
            area(702., 546., 188., 46.),
            title,
            Some(MINT),
            (title, q.request),
        );
        go.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
        if go.clicked() && !practice::repeating(ui) {
            if self.confirm {
                return true;
            }
            self.confirm = true;
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Keep Study")));
            ui.ctx().request_discard("Confirm Study replacement");
        }
        false
    }
}

fn deck(ui: &Ui, r: Rect, cards: &mut Vec<Card>) -> bool {
    let hint = if cards.len() == 3 {
        "Remove a selected card or clear the flop to start over."
    } else {
        "Pick three cards in order. Click again to remove a card."
    };
    label(ui, r.min + vec2(0., 14.), hint, 15., MUTED);
    readout(ui, r.with_max_y(r.top() + 30.), "deck instructions", || {
        hint.into()
    });
    let changed = grid(ui, r, cards);
    if changed && cards.len() == 3 {
        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(PICK)));
    }
    changed
}

pub(in super::super) fn grid(ui: &Ui, r: Rect, cards: &mut Vec<Card>) -> bool {
    for i in 0..52 {
        let c = (12 - i % 13) * 4 + i / 13;
        let pos = r.min + vec2(f32::from(12 - c / 4) * 33.5, 54. + f32::from(c % 4) * 58.);
        let slot = Rect::from_min_size(pos, vec2(29., 43.));
        let selected = cards.contains(&c);
        if !selected && cards.len() == 3 {
            card(ui, slot, c);
            ui.painter()
                .rect_filled(slot, 7, Color32::from_black_alpha(86));
            continue;
        }
        let b = hit(ui, slot, ("choose flop", c));
        b.widget_info(|| WidgetInfo::selected(Role::CheckBox, true, selected, card_names(&[c])));
        if selected {
            ui.painter().rect_filled(slot.expand(2.), 7, MINT);
        }
        card(ui, slot, c);
        if selected {
            ui.painter()
                .circle_filled(slot.right_top() + vec2(-3., 3.), 4., MINT);
            ui.painter()
                .circle_stroke(slot.right_top() + vec2(-3., 3.), 4., Stroke::new(1., INK));
        }
        if b.hovered() || b.has_focus() {
            outline(ui, slot.expand(2.), 7, TEXT);
        }
        if b.clicked() && !practice::repeating(ui) {
            if selected {
                cards.retain(|&x| x != c);
            } else {
                cards.push(c);
            }
            return true;
        }
    }
    false
}

pub(in super::super) fn count(value: usize) -> String {
    let mut s = value.to_string();
    for i in (1..s.len()).rev().skip(2).step_by(3) {
        s.insert(i, ',');
    }
    s
}

impl Preview {
    fn details(&self, ui: &Ui, r: Rect) {
        ui.painter().rect_filled(r, 12, WELL);
        let at = |x, y| r.min + vec2(x, y);
        let s = &self.setup;
        let pot = format!("Pot {} bb    ·    {} bb behind each", s.pot, s.stack);
        heading(ui, at(20., 32.), &pot, 20., TEXT);
        let small = matches!(self.request.line, Line::Six(Family::SmallBlind));
        let seat = if small {
            "Small blind (SB) acts first. Button is in position."
        } else {
            "Big blind (BB) acts first. Button is in position."
        };
        label(ui, at(20., 63.), seat, 15., MUTED);
        let detail = if let Some([prior, given]) = self.chance {
            let given = format!("{:.6}%", given * 100.);
            let prior = format!("{:.6}%", prior * 100.);
            heading(ui, at(20., 114.), "Chance of this line", 17., TEXT);
            for (y, k, v, col) in [
                (145., "Given this flop", &given, MINT),
                (176., "Before the flop", &prior, TEXT),
            ] {
                label(ui, at(20., y), k, 16., TEXT);
                right(ui, at(414., y), v, 18., col);
            }
            format!("Chance of this line given this flop {given}, before the flop {prior}.")
        } else {
            let title = "How the pot adds up";
            let price = if small {
                "9 bb each + 1 bb from the big blind"
            } else {
                "2.5 bb each + 0.5 bb from the small blind"
            };
            let scope = "Assumed ranges. No preflop frequency.";
            heading(ui, at(20., 114.), title, 17., TEXT);
            label(ui, at(20., 145.), price, 17., MINT);
            label(ui, at(20., 176.), scope, 15., TEXT);
            format!("{title}. {price}. {scope}")
        };
        let blind = if small { "SB" } else { "BB" };
        let hands = format!(
            "{} {blind} hands   ·   {} button hands",
            count(self.hands[0]),
            count(self.hands[1])
        );
        let pairs = format!(
            "{} legal hand pairs have positive weight.",
            count(self.pairs)
        );
        label(ui, at(20., 218.), &hands, 15., TEXT);
        label(ui, at(20., 242.), &pairs, 15., MUTED);
        let bets = "Half pot on flop and turn, 75% on river.\nOne bet per street, up to all-in. No raises.";
        heading(ui, at(20., 288.), "Bet sizes", 17., TEXT);
        label(ui, at(20., 328.), bets, 15., TEXT);
        let memory = format!(
            "Estimated memory   ·   {:.1} of {} MiB",
            self.bytes as f64 / 1048576.,
            s.limits.max_memory_mb
        );
        heading(ui, at(20., 390.), &memory, 16., TEXT);
        let method = "Compact Stock   ·   Physical f32   ·   0.1% pot goal";
        label(ui, at(20., 418.), method, 15., MUTED);
        readout(ui, r, "cash quote", || {
            format!("{pot}. {seat} {detail} {hands}. {pairs} {bets} {memory}. {method}")
        });
    }
}
