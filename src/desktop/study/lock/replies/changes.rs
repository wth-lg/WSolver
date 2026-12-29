//! Attribute one selected reply without changing either strategy.
use super::*;
use wsolver::navigation::distribution::{ActionChange, HandChange};

const BACK: &str = "Back to replies";
const PAGE: usize = 5;

pub(super) fn button(ui: &Ui, r: Rect, i: usize, label: &str, color: Color32, s: f32) -> bool {
    let b = hit(ui, r, ("Inspect change", i));
    b.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            b.enabled(),
            format!("Show changes for {label}"),
        )
    });
    ui.painter().rect_filled(
        r,
        8,
        if b.hovered() || b.has_focus() {
            LINE
        } else {
            rgb(31, 42, 58)
        },
    );
    if b.has_focus() {
        outline(ui, r.expand(2.), 10, TEXT);
    }
    ui.painter().text(
        r.left_center() + vec2(11., 0.),
        Align2::LEFT_CENTER,
        label,
        fit(ui, label, 18. * s, r.width() - 45.),
        color,
    );
    right(ui, r.right_center() - vec2(12., 0.), "›", 24. * s, MUTED);
    b.clicked()
}

pub(super) struct Detail {
    pub(super) column: usize,
    title: String,
    context: String,
    data: Option<ActionChange>,
    page: usize,
    focus: bool,
    pub(super) opened: Option<[Card; 2]>,
}

fn pp(n: f64) -> String {
    if n.abs() < 1e-10 {
        "0.00".into()
    } else if n.abs() < 0.005 {
        if n < 0. {
            "down <0.01".into()
        } else {
            "up <0.01".into()
        }
    } else {
        format!("{n:+.2}")
    }
}

impl Detail {
    pub(super) fn new(
        study: &Study,
        locked: &Solved,
        index: usize,
        column: usize,
        holding: Option<[Card; 2]>,
        provisional: bool,
    ) -> Self {
        let child = &study.solved.tree().decisions()[index];
        let key = &child.choices[column].key;
        let d = &study.decisions[index];
        let title = action(&d.actions[column], column).0;
        let filter = holding.map_or_else(
            || "All hands".into(),
            |pair| format!("Holding {}", pair.map(card_name).concat()),
        );
        let context = format!(
            "{}   ·   {}   ·   {filter}{}",
            line(d).replace('\n', " › "),
            d.position,
            if provisional {
                "   ·   Provisional"
            } else {
                ""
            }
        );
        let mut data = study
            .solved
            .compare_action(locked, &child.line, key, holding)
            .ok()
            .flatten();
        if let Some(result) = &mut data {
            result
                .hands
                .sort_by(|a, b| b.delta_pp().abs().total_cmp(&a.delta_pp().abs()));
        }
        Self {
            column,
            title,
            context,
            data,
            page: 0,
            focus: true,
            opened: None,
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, r: Rect, study: &Study, s: f32) -> bool {
        let x = r.left();
        let y = r.top();
        let w = r.width();
        if self.focus && !ui.is_sizing_pass() {
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(BACK)));
            self.focus = false;
        }
        if let Some(hand) = self.opened.take() {
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(("Inspect hand", hand))));
        }
        let title = format!("{}   ·   What changed?", self.title);
        ui.painter().text(
            pos2(x, y + 20.),
            Align2::LEFT_CENTER,
            &title,
            fit(ui, &title, 23. * s, w - 460.),
            TEXT,
        );
        for (i, c) in study.board.iter().enumerate() {
            card(ui, rect(r.right() - 415. + i as f32 * 41., y, 36., 50.), *c);
        }
        let back = control(ui, rect(r.right() - 190., y, 190., 42.), BACK, None, s);
        ui.painter().text(
            pos2(x, y + 62.),
            Align2::LEFT_CENTER,
            &self.context,
            fit(ui, &self.context, 15. * s, w - 10.),
            MUTED,
        );
        readout(ui, rect(x, y, w - 422., 74.), "change scope", || {
            format!("{title}. {}", self.context)
        });
        let Some(data) = &self.data else {
            note(
                ui,
                rect(x, y + 132., w, 94.),
                "These two replies could not be matched. Choose another action.",
                16. * s,
                GOLD,
            );
            return back;
        };
        let rate = format!("{} to {}", percent(data.rates[0]), percent(data.rates[1]));
        let size = (w + 10.) / 3.;
        for (i, (text, n, color)) in [
            (rate.as_str(), 100. * (data.rates[1] - data.rates[0]), MINT),
            ("How each hand plays", data.strategy_pp, TEXT),
            ("Which hands arrive", data.composition_pp, TEXT),
        ]
        .into_iter()
        .enumerate()
        {
            let area = rect(x + i as f32 * size, y + 88., size - 10., 82.);
            ui.painter().rect_filled(area, 12, WELL);
            let val = format!("{} pp", pp(n));
            label(ui, area.min + vec2(16., 22.), text, 15. * s, MUTED);
            heading(ui, area.min + vec2(16., 55.), &val, 22. * s, color);
            readout(ui, area, ("parts", i), || format!("{text}. {val}"));
        }
        let columns = [0.268, 0.39, 0.51, 0.627, 0.75, 0.86, 0.98];
        let caption = |f: f32, t: &str| {
            ui.painter().text(
                pos2(x + w * f, y + 198.),
                Align2::CENTER_CENTER,
                t,
                bold(15. * s),
                TEXT,
            );
        };
        caption(0.277, "Action frequency");
        caption(0.511, "Share of deals");
        caption(0.823, "Contribution (pp)");
        label(ui, pos2(x + 14., y + 225.), "Open hand", 14. * s, MUTED);
        for (f, name) in columns.into_iter().zip([
            "Original",
            "With rules",
            "Original",
            "With rules",
            "Play",
            "Share",
            "Total",
        ]) {
            right(ui, pos2(x + w * f, y + 225.), name, 14. * s, MUTED);
        }
        let start = self.page * PAGE;
        let n = data.hands.len();
        let end = (start + PAGE).min(n);
        let step = (r.height() - 377.) / PAGE as f32;
        for (i, h) in data.hands[start..end].iter().enumerate() {
            let area = rect(x, y + 242. + i as f32 * step, w, step - 2.);
            if row(ui, area, h, columns, s) {
                self.opened = Some(h.cards);
            }
        }
        let foot = r.bottom() - 120.;
        let count = format!(
            "Hands {}–{end} of {n}   ·   Largest changes first",
            start + 1
        );
        label(ui, pos2(x, foot + 18.), &count, 15. * s, TEXT);
        readout(ui, rect(x, foot, 460., 36.), "hands shown", || {
            count.clone()
        });
        if start > 0
            && control(
                ui,
                rect(r.right() - 272., foot, 130., 36.),
                "Previous",
                None,
                s,
            )
        {
            self.page -= 1;
            ui.ctx().request_discard("Previous hands");
        }
        if end < n && control(ui, rect(r.right() - 132., foot, 132., 36.), "Next", None, s) {
            self.page += 1;
            ui.ctx().request_discard("Next hands");
        }
        note(
            ui,
            rect(x, foot + 50., w, 68.),
            "Play counts changes in how often each hand makes this move. Share counts changes in which hands reach it. A dash means no deals. Totals use unrounded percentage points (pp).",
            15. * s,
            MUTED,
        );
        back
    }
}

fn row(ui: &Ui, r: Rect, h: &HandChange, columns: [f32; 7], s: f32) -> bool {
    let name = h.cards.map(card_name).concat();
    let b = hit(ui, r, ("Inspect hand", h.cards));
    let active = b.has_focus() || b.hovered();
    ui.painter()
        .rect_filled(r, 7, if active { LINE } else { WELL });
    if b.has_focus() {
        outline(ui, r.shrink(1.), 7, TEXT);
    }
    for (i, c) in h.cards.iter().enumerate() {
        card(
            ui,
            rect(r.left() + 7. + i as f32 * 29., r.center().y - 18., 25., 34.),
            *c,
        );
    }
    label(ui, r.left_center() + vec2(71., 0.), &name, 15. * s, MINT);
    label(ui, r.left_center() + vec2(130., 0.), "›", 20. * s, MINT);
    let played = h.rates.map(|p| p.map_or_else(|| "—".to_owned(), percent));
    let shares = h.shares.map(percent);
    let parts = [pp(h.strategy_pp), pp(h.composition_pp), pp(h.delta_pp())];
    for (i, val) in played.iter().chain(&shares).chain(&parts).enumerate() {
        let color = match i {
            0 | 2 => MUTED,
            6 if h.delta_pp() > 0. => MINT,
            6 if h.delta_pp() < 0. => GOLD,
            _ => TEXT,
        };
        ui.painter().text(
            pos2(r.left() + r.width() * columns[i], r.center().y),
            Align2::RIGHT_CENTER,
            val,
            fit(ui, val, 15. * s, r.width() * 0.1),
            color,
        );
    }
    b.widget_info(|| WidgetInfo::labeled(Role::Button, b.enabled(), format!("Inspect {name}")));
    ui.ctx().accesskit_node_builder(b.id, |node| {
        node.set_description(format!(
            "{name}, {}. Action frequency {} to {}. Share of deals {} to {}. Contributions in percentage points. Play {}, share {}, total {}.",
            card_names(&h.cards),
            played[0],
            played[1],
            shares[0],
            shares[1],
            parts[0],
            parts[1],
            parts[2]
        ));
    });
    b.clicked()
}
