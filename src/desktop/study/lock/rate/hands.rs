//! Explain the opening equality over a fixed population of legal deals.
mod exchange;
mod filter;
use super::*;
use crate::desktop::study::grid::percent;
use wsolver::{
    Stop,
    navigation::distribution::{ActionChange, HandChange},
};

pub(in crate::desktop::study::lock) const OPEN: &str = "Which hands?";
const BACK: &str = "Back to rate";
const PAGE: usize = 6;

pub(in crate::desktop::study::lock) struct Hands {
    pub(in crate::desktop::study::lock) visible: bool,
    data: ActionChange,
    filter: filter::Filter,
    label: String,
    provisional: bool,
    page: usize,
    by_change: bool,
    focus: bool,
    exchange: Option<exchange::Page>,
    focus_swap: bool,
    last: Option<[Card; 2]>,
}

// Fraction of all deals that have this hand AND choose the action.
fn mass(h: &HandChange) -> f64 {
    h.shares[1] * h.rates[1].unwrap_or(0.)
}

fn points(x: f64) -> String {
    if x.abs() < 1e-10 {
        return "0.00".into();
    }
    if x.abs() < 0.005 {
        if x > 0. {
            "<0.01".into()
        } else {
            "down <0.01".into()
        }
    } else {
        format!("{x:.2}")
    }
}

impl Hands {
    pub(super) fn new(original: &Solved, game: &Solved, key: &str) -> Result<Self, String> {
        let root = &original.tree().decisions()[0];
        let c = root.choice(key)?;
        let data = original
            .compare_action(game, &root.line, key, None)?
            .ok_or("No legal opening deals.")?;
        let provisional = [original, game]
            .iter()
            .any(|s| s.solution().stopped != Stop::Target);
        let mut page = Self {
            data,
            filter: filter::Filter::default(),
            provisional,
            label: action(&c.action, c.column).0,
            page: 0,
            by_change: false,
            visible: false,
            focus: false,
            exchange: None,
            focus_swap: false,
            last: None,
        };
        page.sort(false);
        Ok(page)
    }

    fn sort(&mut self, changes: bool) {
        self.by_change = changes;
        self.page = 0;
        self.last = None;
        let key = |row: &HandChange| {
            if changes {
                row.delta_pp().abs()
            } else {
                mass(row)
            }
        };
        self.data
            .hands
            .sort_by(|a, b| key(b).total_cmp(&key(a)).then(a.cards.cmp(&b.cards)));
        self.filter.apply(&self.data);
    }

    pub(super) fn open(&mut self) {
        self.visible = true;
        self.focus = true;
    }

    pub(in crate::desktop::study::lock) fn close_exchange(&mut self) -> bool {
        if self.exchange.as_mut().is_some_and(exchange::Page::cancel) {
            return true;
        }
        if self.exchange.take().is_some() {
            self.focus_swap = true;
            true
        } else {
            false
        }
    }

    pub(in crate::desktop::study::lock) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        study: &Study,
        game: &Solved,
        s: f32,
        view: &mut compare::Selection,
    ) -> bool {
        if let Some(page) = &mut self.exchange {
            return page.show(ui, r, study, game, s);
        }
        if self.focus_swap && !ui.is_sizing_pass() {
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(exchange::OPEN)));
            self.focus_swap = false;
        }
        if self.focus && !ui.is_sizing_pass() {
            let id = self.last.map_or_else(
                || ui.make_persistent_id(BACK),
                |c| ui.make_persistent_id(("inspect source", c)),
            );
            ui.memory_mut(|m| m.request_focus(id));
            self.focus = false;
        }
        let x = r.left();
        let y = r.top();
        let w = r.width();
        let title = format!("{}   ·   Which hands?", self.label);
        ui.painter().text(
            pos2(x, y + 21.),
            Align2::LEFT_CENTER,
            &title,
            fit(ui, &title, 24. * s, w - 608.),
            TEXT,
        );
        for (i, c) in study.board.iter().enumerate() {
            card(ui, rect(r.right() - 408. + i as f32 * 42., y, 36., 50.), *c);
        }
        if let Some(&i) = self.filter.rows.get(self.page * PAGE)
            && control(
                ui,
                rect(r.right() - 588., y, 164., 42.),
                exchange::OPEN,
                None,
                s,
            )
        {
            self.exchange = Some(exchange::Page::new(game, self.data.hands[i].cards));
            ui.ctx()
                .request_discard("Price an exchange between two hands");
        }
        let back = control(ui, rect(r.right() - 176., y, 176., 42.), BACK, None, s);
        let [old, now] = self.data.rates;
        let scope = format!(
            "{} originally    ·    {} overall{}",
            percent(old),
            percent(now),
            if self.provisional {
                "   ·   Provisional"
            } else {
                ""
            }
        );
        ui.painter().text(
            pos2(x, y + 76.),
            Align2::LEFT_CENTER,
            &scope,
            fit(ui, &scope, 18. * s, w - 406.),
            MINT,
        );
        readout(ui, rect(x, y + 51., w - 424., 47.), "source scope", || {
            format!("{title}. {scope}")
        });
        for (i, label) in ["Top contributors", "Largest change"].iter().enumerate() {
            let change = i == 1;
            if control(
                ui,
                rect(r.right() - 388. + i as f32 * 198., y + 58., 190., 38.),
                label,
                (self.by_change == change).then_some(MINT),
                s,
            ) && self.by_change != change
            {
                self.sort(change);
                ui.ctx().request_discard("Sort opening hands");
            }
        }
        let columns = [0.287, 0.41, 0.543, 0.683, 0.823, 0.98];
        label(ui, pos2(x + 12., y + 126.), "Open hand", 14. * s, MUTED);
        for (i, title) in [
            "Deal share",
            "Original",
            "With rate",
            "Adds (pp)",
            "Move share",
            "Change (pp)",
        ]
        .iter()
        .enumerate()
        {
            ui.painter().text(
                pos2(x + columns[i] * w, y + 126.),
                Align2::RIGHT_CENTER,
                *title,
                fit(ui, title, 14. * s, w * 0.122),
                MUTED,
            );
        }
        let foot = r.bottom() - 130.;
        let field = rect(x + 266., foot, w - 564., 38.);
        let enter = self.find(ui, field, s);
        let start = self.page * PAGE;
        let n = self.filter.rows.len();
        if n == 0 {
            note(
                ui,
                rect(x + 12., y + 180., w - 28., 78.),
                "No opening hands match. Try a rank, a class like AKs, or two exact cards in either order. Cards on the board are unavailable.",
                17. * s,
                GOLD,
            );
            note(
                ui,
                rect(x, foot + 7., 257., 32.),
                "No matches",
                15. * s,
                TEXT,
            );
            return back;
        }
        let end = (start + PAGE).min(n);
        let split = if n <= 3 || (n == 4 && self.filter.active()) {
            112.
        } else {
            0.
        };
        let step = ((foot - y - 158. - split) / (end - start).max(1) as f32).min(94.);
        for (i, &index) in self.filter.rows[start..end].iter().enumerate() {
            let h = &self.data.hands[index];
            let area = rect(x, y + 148. + step * i as f32, w, step - 5.);
            if row(ui, area, h, now, columns, s) || (enter && i == 0) {
                self.last = Some(h.cards);
                self.visible = false;
                *view = compare::Selection::named(study, 0, &h.cards.map(card_name).concat());
                ui.ctx().request_discard("Compare this opening hand");
            }
        }
        if split > 0. {
            chart(
                ui,
                rect(x, foot - split, w, 101.),
                &self.data,
                &self.filter,
                s,
            );
        }
        let shown = if self.filter.active() {
            format!("Matches {}–{end} of {n}", start + 1)
        } else {
            format!("Hands {}–{end} of {n}", start + 1)
        };
        label(ui, pos2(x, foot + 18.), &shown, 15. * s, TEXT);
        readout(ui, rect(x, foot, 258., 36.), "opening page", || {
            shown.clone()
        });
        if start > 0
            && control(
                ui,
                rect(r.right() - 282., foot, 136., 38.),
                "Previous",
                None,
                s,
            )
        {
            self.page -= 1;
            self.last = None;
            ui.ctx().request_discard("Previous opening hands");
        }
        if end < n && control(ui, rect(r.right() - 136., foot, 136., 38.), "Next", None, s) {
            self.page += 1;
            self.last = None;
            ui.ctx().request_discard("Next opening hands");
        }
        let tip = if self.filter.active() {
            self.filter.summary(now)
        } else if now == 0. {
            "No hand takes this action, so it has no shares to divide. Change shows the difference in percentage points (pp) of all deals.".to_owned()
        } else {
            let h = &self.data.hands[start];
            format!(
                "{} gets {} of deals and takes this action {} of the time. It adds {} percentage points (pp) to the overall rate. Move share counts its part of this action. Change compares its contribution with the original. Totals use unrounded values.",
                h.cards.map(card_name).concat(),
                percent(h.shares[1]),
                percent(h.rates[1].unwrap_or_default()),
                points(100. * mass(h))
            )
        };
        note(ui, rect(x, foot + 50., w, 79.), &tip, 15. * s, MUTED);
        back
    }
}
fn row(ui: &Ui, r: Rect, h: &HandChange, total: f64, columns: [f32; 6], s: f32) -> bool {
    let name = h.cards.map(card_name).concat();
    let b = hit(ui, r, ("inspect source", h.cards));
    ui.painter().rect_filled(
        r,
        9,
        if b.hovered() || b.has_focus() {
            LINE
        } else {
            WELL
        },
    );
    if b.has_focus() {
        outline(ui, r.shrink(1.), 9, TEXT);
    }
    let x = r.left();
    let y = r.center().y;
    let w = r.width();
    for (i, c) in h.cards.iter().enumerate() {
        card(ui, rect(x + 10. + i as f32 * 31., y - 19., 27., 37.), *c);
    }
    heading(ui, pos2(x + 82., y), &name, 15. * s, TEXT);
    label(ui, pos2(x + 143., y), "›", 20. * s, MINT);
    let [old, after] = h.rates.map(|v| v.map_or_else(|| "—".into(), percent));
    let dealt = percent(h.shares[1]);
    let adds = points(100. * mass(h));
    let part = if total > 0. {
        percent(mass(h) / total)
    } else {
        "—".into()
    };
    let delta = points(h.delta_pp());
    for (i, val) in [&dealt, &old, &after, &adds, &part, &delta]
        .into_iter()
        .enumerate()
    {
        let col = match i {
            1 => MUTED,
            2 | 3 => MINT,
            5 if h.delta_pp() < 0. => GOLD,
            _ => TEXT,
        };
        let end = x + columns[i] * w;
        let mid = if i == 2 || i == 1 {
            let bar = rect(end - w * 0.09, y + 13., w * 0.09, 4.);
            ui.painter().rect_filled(bar, 2, rgb(60, 74, 95));
            let p = h.rates[i - 1].unwrap_or(0.);
            if p > 0. {
                ui.painter().rect_filled(
                    bar.with_max_x(bar.left() + p as f32 * bar.width()),
                    2,
                    col,
                );
            }
            y - 4.
        } else {
            y
        };
        ui.painter().text(
            pos2(end, mid),
            Align2::RIGHT_CENTER,
            val,
            fit(ui, val, 16. * s, w * 0.108),
            col,
        );
    }
    b.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            b.enabled(),
            format!("Compare opening hand {name}"),
        )
    });
    ui.ctx().accesskit_node_builder(b.id,|n|n.set_description(format!("{name}, {}. Share of deals {dealt}. Original {old}. With rate {after}. Adds {adds} percentage points. Share of action {part}. Change {delta} percentage points.",card_names(&h.cards))));
    b.clicked()
}
// A short range fits in a single bar. Include the alternative moves so
// the whole width always represents 100% of the legal opening deals.
fn chart(ui: &Ui, r: Rect, data: &ActionChange, filter: &filter::Filter, s: f32) {
    let x = r.left() + 12.;
    let y = r.top();
    let w = r.width() - 24.;
    let colors = [MINT, GOLD, BLUE, rgb(86, 101, 123)];
    let title = "How 100 deals split on average";
    label(ui, pos2(x, y + 12.), title, 16. * s, TEXT);
    let track = rect(x, y + 37., w, 16.);
    ui.painter().rect_filled(track, 4, colors[3]);
    let mut from = 0.;
    let matches = filter.rows.len() != data.hands.len() || data.hands.len() > 3;
    let count = if matches { 2 } else { data.hands.len() };
    let slot = w / (count + 1) as f32;
    let mut sentence = title.to_owned();
    for i in 0..=count {
        let (name, p, col) = if i < count {
            let (name, p) = if matches {
                if i == 0 {
                    ("Matching hands".to_owned(), filter.joint)
                } else {
                    (
                        "Other hands".to_owned(),
                        (data.rates[1] - filter.joint).max(0.),
                    )
                }
            } else {
                let h = &data.hands[i];
                (h.cards.map(card_name).concat(), mass(h))
            };
            let to = (from + p).min(1.);
            if to > from {
                ui.painter().rect_filled(
                    rect(
                        x + w * from as f32,
                        track.top(),
                        w * (to - from) as f32,
                        16.,
                    ),
                    2,
                    colors[i],
                );
            }
            from = to;
            (name, p, colors[i])
        } else {
            (
                "Other moves".into(),
                (1. - data.rates[1]).clamp(0., 1.),
                colors[3],
            )
        };
        let left = x + slot * i as f32;
        ui.painter()
            .circle_filled(pos2(left + 6., y + 77.), 5., col);
        let t = format!("{name}   {}", percent(p));
        ui.painter().text(
            pos2(left + 21., y + 77.),
            Align2::LEFT_CENTER,
            &t,
            fit(ui, &t, 15. * s, slot - 24.),
            TEXT,
        );
        sentence.push_str(&format!(". {t}"));
    }
    readout(ui, r, "opening split", || sentence.clone());
}
