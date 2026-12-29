//! Temporary choices. Leave the priced example intact until both hands fit.
use super::{show::put, *};
use crate::desktop::study::compare::HandQuery;

const PER_PAGE: usize = 5;

struct List {
    selected: usize,
    text: String,
    rows: Vec<usize>,
    page: usize,
    gives: bool,
}

impl List {
    fn new(selected: usize, gives: bool, hands: &[ExchangeHand]) -> Self {
        let mut list = Self {
            selected,
            text: String::new(),
            rows: Vec::new(),
            page: 0,
            gives,
        };
        list.filter(hands);
        list.page = list.rows.iter().position(|i| *i == selected).unwrap_or(0) / PER_PAGE;
        list
    }

    fn room(&self, h: ExchangeHand) -> f64 {
        if self.gives { h.give() } else { h.take() }
    }

    fn filter(&mut self, hands: &[ExchangeHand]) {
        self.page = 0;
        let q = HandQuery::new(&self.text);
        self.rows.clear();
        for (i, h) in hands.iter().enumerate() {
            if self.room(*h) > 0. && (self.text.is_empty() || q.matches(&name(h.cards))) {
                self.rows.push(i);
            }
        }
        self.rows.sort_unstable_by(|i, j| {
            let score = |k: usize| {
                if self.gives {
                    hands[k].give()
                } else {
                    hands[k].take()
                }
            };
            score(*j).total_cmp(&score(*i)).then(i.cmp(j))
        });
    }

    fn hidden(&self, h: ExchangeHand) -> bool {
        !self.text.is_empty() && !HandQuery::new(&self.text).matches(&name(h.cards))
    }

    fn show(&mut self, ui: &mut Ui, panel: Rect, hands: &[ExchangeHand], s: f32) {
        ui.painter().rect_filled(panel, 12, WELL);
        let r = panel.shrink(12.);
        let x = r.left();
        let y = r.top();
        let w = r.width();
        let (side, color) = if self.gives {
            ("Give up", GOLD)
        } else {
            ("Take on", MINT)
        };
        let selected = name(hands[self.selected].cards);
        let head = format!("{side}   ·   {selected}");
        let top = rect(x, y, w, 26.);
        put(ui, top, &head, 18. * s, color);
        readout(ui, top, ("chosen", side), || head.clone());
        let id = ui.make_persistent_id(("search trades", side));
        let enter = ui.memory(|m| m.has_focus(id)) && selection_key(ui, Key::Enter);
        let search = rect(x, y + 34., w - 100., 36.);
        let edit = ui.put(
            search,
            TextEdit::singleline(&mut self.text)
                .id(id)
                .char_limit(24)
                .hint_text("Rank, AKs or AcKc")
                .align(Align2::LEFT_CENTER)
                .margin(Margin::symmetric(8, 3))
                .font(FontId::proportional(15. * s)),
        );
        ui.ctx()
            .accesskit_node_builder(id, |n| n.set_label(format!("{side} hand search")));
        if edit.has_focus() {
            outline(ui, search, 7, color);
        }
        let clear = control(
            ui,
            rect(r.right() - 90., y + 34., 90., 36.),
            if self.gives {
                "Clear left"
            } else {
                "Clear right"
            },
            None,
            s,
        );
        if clear {
            self.text.clear();
            edit.request_focus();
        }
        if edit.changed() || clear {
            self.filter(hands);
        }
        let start = self.page * PER_PAGE;
        let count = self.rows.len();
        let end = (start + PER_PAGE).min(count);
        let h = (r.height() - 126.) / PER_PAGE as f32;
        if count == 0 {
            let msg = if self.text.is_empty() {
                "No hands have this move available. Try another move."
            } else {
                "No eligible hands match. Clear this search or choose another move."
            };
            note(ui, rect(x, y + 104., w, 91.), msg, 16. * s, MUTED);
        }
        for (n, &i) in self.rows[start..end].iter().enumerate() {
            let hand = hands[i];
            let area = rect(x, y + 80. + n as f32 * h, w, h - 4.);
            let b = hit(ui, area, (side, i));
            let active = i == self.selected;
            ui.painter().rect_filled(
                area,
                7,
                if active {
                    color.gamma_multiply(0.22)
                } else if b.hovered() || b.has_focus() {
                    LINE
                } else {
                    rgb(30, 40, 55)
                },
            );
            if b.has_focus() || active {
                outline(ui, area, 7, if b.has_focus() { TEXT } else { color });
            }
            let mid = area.center().y;
            for (k, c) in hand.cards.iter().enumerate() {
                card(ui, rect(x + 8. + k as f32 * 28., mid - 16., 24., 32.), *c);
            }
            let text = name(hand.cards);
            let share = percent(self.room(hand));
            put(ui, area.with_min_x(x + 74.), &text, 16. * s, TEXT);
            let room = if share.starts_with('<') {
                "Under 0.01% of deals".to_owned()
            } else {
                format!("Up to {share} of deals")
            };
            let size = fit(ui, &room, 14. * s, w - 161.);
            ui.painter().text(
                pos2(r.right() - 11., mid),
                Align2::RIGHT_CENTER,
                &room,
                size,
                if active { color } else { MUTED },
            );
            b.widget_info(|| {
                WidgetInfo::labeled(Role::Button, b.enabled(), format!("{side} with {text}"))
            });
            ui.ctx().accesskit_node_builder(b.id, |node| {
                node.set_selected(active);
                node.set_description(format!("{}. {room}", card_names(&hand.cards)));
            });
            if b.clicked() || (enter && n == 0) {
                self.selected = i;
                ui.ctx().request_discard("Choose a holding");
            }
        }
        let bottom = r.bottom() - 35.;
        let info = if count == 0 {
            "No matches".into()
        } else {
            format!("{}–{end} of {count}", start + 1)
        };
        let caption = rect(x, bottom, w - 225., 34.);
        put(ui, caption, &info, 14. * s, MUTED);
        readout(ui, caption, ("trade page", side), || {
            format!("{side}. {info}")
        });
        let (prev, next) = if self.gives {
            ("Prev left", "Next left")
        } else {
            ("Prev right", "Next right")
        };
        if start > 0 && control(ui, rect(r.right() - 214., bottom, 102., 34.), prev, None, s) {
            self.page -= 1;
        }
        if end < count && control(ui, rect(r.right() - 104., bottom, 104., 34.), next, None, s) {
            self.page += 1;
        }
    }
}

pub(super) struct Picker {
    lists: [List; 2],
    other: Option<(usize, String, OpeningExchange)>,
    error: Option<String>,
}

impl Picker {
    pub(super) fn new(pair: &Pair) -> Self {
        let hands = pair.terms.hands();
        Self {
            lists: [
                List::new(pair.from, true, hands),
                List::new(pair.to, false, hands),
            ],
            other: None,
            error: None,
        }
    }

    fn alternatives(&mut self, ui: &Ui, r: Rect, pair: &Pair, game: &Solved, s: f32) {
        let Some(rule) = game.opening_rate() else {
            return;
        };
        let choices = &game.tree().decisions()[0].choices;
        let title = format!("Trade {} for", pair.labels[0]);
        readout(ui, r.with_max_x(r.left() + 217.), "trade action", || {
            title.clone()
        });
        put(ui, r.with_max_x(r.left() + 217.), &title, 17. * s, TEXT);
        let count = choices.len() - 1;
        let step = (r.width() - 218.) / count.max(1) as f32;
        let current = self.other.as_ref().map_or(pair.column, |o| o.0);
        for (i, c) in choices
            .iter()
            .filter(|c| c.column != rule.column)
            .enumerate()
        {
            let title = action(&c.action, c.column).0;
            let a = rect(
                r.left() + 223. + step * i as f32,
                r.top(),
                (step - 8.).min(180.),
                r.height(),
            );
            let active = current == c.column;
            if control(ui, a, &title, active.then_some(MINT), s) && !active {
                let terms = match game.opening_exchange(&c.key) {
                    Ok(value) => value,
                    Err(msg) => {
                        self.error = Some(msg);
                        return;
                    }
                };
                for list in &mut self.lists {
                    list.filter(terms.hands());
                }
                self.other = Some((c.column, title, terms));
                self.error = None;
                ui.ctx().request_discard("Use another opening move");
            }
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        pair: &mut Pair,
        game: &Solved,
        s: f32,
    ) -> bool {
        let x = r.left();
        let y = r.top();
        let w = r.width();
        self.alternatives(ui, rect(x, y + 64., w, 41.), pair, game, s);
        let (alt, hands) = self
            .other
            .as_ref()
            .map_or((&pair.labels[1], pair.terms.hands()), |o| {
                (&o.1, o.2.hands())
            });
        let step = (w + 16.) / 2.;
        for (i, list) in self.lists.iter_mut().enumerate() {
            list.show(
                ui,
                rect(x + i as f32 * step, y + 119., step - 16., r.height() - 190.),
                hands,
                s,
            );
        }
        let [from, to] = self.lists.each_ref().map(|l| l.selected);
        let (a, b) = (hands[from], hands[to]);
        let capacity = a.give().min(b.take());
        let (give, take) = (name(a.cards), name(b.cards));
        let action = &pair.labels[0];
        let amount = percent(capacity);
        let amount = if amount.starts_with('<') {
            "under 0.01%".into()
        } else {
            format!("up to {amount}")
        };
        let (tip, ok) = if let Some(err) = &self.error {
            (err.clone(), false)
        } else if self.lists[0].hidden(a) {
            (
                "Select a match on the left or clear the left search.".into(),
                false,
            )
        } else if self.lists[1].hidden(b) {
            (
                "Select a match on the right or clear the right search.".into(),
                false,
            )
        } else if from == to {
            ("Choose two different hands to make a trade.".into(), false)
        } else if a.give() <= 0. {
            (
                format!("{give} cannot give up {action}. Choose another hand on the left."),
                false,
            )
        } else if b.take() <= 0. {
            (
                format!("{take} has no {alt} to trade. Choose another hand on the right."),
                false,
            )
        } else {
            (
                format!(
                    "Move {action} from {give} to {take} on {amount} of deals. {alt} moves the other way."
                ),
                true,
            )
        };
        let foot = rect(x, r.bottom() - 56., w - 238., 55.);
        note(ui, foot, &tip, 16. * s, if ok { TEXT } else { GOLD });
        if ok
            && control(
                ui,
                rect(r.right() - 215., r.bottom() - 51., 215., 46.),
                "Use these hands",
                Some(MINT),
                s,
            )
        {
            if let Some((col, alt, terms)) = self.other.take() {
                pair.terms = terms;
                pair.column = col;
                pair.labels[1] = alt;
            }
            pair.from = from;
            pair.to = to;
            return true;
        }
        false
    }
}
