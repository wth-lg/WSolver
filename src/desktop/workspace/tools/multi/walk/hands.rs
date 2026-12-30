use super::*;
use crate::desktop::deal;
use wsolver::three::physical::{Hand, Prices};

#[derive(Default)]
pub(super) struct Picker {
    pub(super) index: usize,
    code: String,
}

fn matches(h: &Hand, code: &str) -> bool {
    let [a, b] = h.cards.map(card_name);
    code.eq_ignore_ascii_case(&format!("{a}{b}")) || code.eq_ignore_ascii_case(&format!("{b}{a}"))
}

impl Picker {
    pub fn at(index: usize) -> Self {
        Self {
            index,
            ..Self::default()
        }
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        node: Node<'_>,
        a: &Analysis,
        from_map: bool,
    ) -> bool {
        let d = &a.decision;
        let count = d.hands.len();
        let x = r.left();
        let y = r.top();
        let exit = rect(r.right() - 129., y, 129., 35.);
        if button(
            ui,
            exit,
            if from_map {
                "Back to map"
            } else {
                "Range view"
            },
            None,
        ) {
            return true;
        }
        if count == 0 {
            paragraph(
                ui,
                r.with_min_y(y + 72.),
                "No combinations fit the board.",
                MUTED,
            );
            return false;
        }
        let pos = format!(
            "Seat {}    ·    Hand {} of {count}",
            d.seat + 1,
            self.index + 1
        );
        heading(ui, pos2(x, y + 16.), &pos, 19., TEXT);
        let h = &d.hands[self.index];
        let price = a.prices[self.index].as_ref();
        let strip = rect(x, y + 54., r.width(), 67.);
        for (i, c) in h.cards.iter().enumerate() {
            card(ui, rect(x + i as f32 * 50., strip.top(), 45., 63.), *c);
        }
        let share = h.share.map_or_else(
            || "Line never played".to_string(),
            |p| format!("{} of the range", frequency(p)),
        );
        let avg = price.map_or_else(
            || "No opposing hands".into(),
            |p| format!("Mix EV   {} bb", net_bb(p.policy / 100.)),
        );
        label(ui, pos2(x + 111., y + 70.), &share, 14., MUTED);
        heading(ui, pos2(x + 111., y + 100.), &avg, 16., TEXT);
        readout(ui, strip.with_max_x(x + 322.), "hand", || {
            format!("{pos}. {}. {share}. {avg}.", card_names(&h.cards))
        });
        if count == 1 {
            rows(ui, r.with_min_y(y + 142.), node, h, price);
            return false;
        }
        let prev = button(
            ui,
            rect(r.right() - 227., y + 64., 105., 38.),
            "Previous",
            None,
        );
        let next = button(
            ui,
            rect(r.right() - 112., y + 64., 112., 38.),
            "Next hand",
            Some(BLUE),
        );
        if prev || next {
            self.index = (self.index + if next { 1 } else { count - 1 }) % count;
            self.code.clear();
            ui.ctx().request_discard("Step through the range");
        }

        let seek = rect(x, y + 135., 107., 32.);
        fields::named_input(
            ui,
            seek,
            "Find hand",
            "Find hand by cards",
            &mut self.code,
            false,
        );
        if self.code.trim().is_empty() {
            label(
                ui,
                pos2(x + 123., seek.center().y),
                "Enter two cards, like As5s",
                14.,
                MUTED,
            );
        } else {
            let code = self
                .code
                .chars()
                .filter(|c| !c.is_whitespace())
                .take(5)
                .collect::<String>();
            if let Some(i) = d.hands.iter().position(|h| matches(h, &code)) {
                if button(
                    ui,
                    rect(x + 119., seek.top(), 109., 32.),
                    "Show hand",
                    Some(MINT),
                ) {
                    self.index = i;
                    self.code.clear();
                    ui.ctx().request_discard("Show the chosen hand");
                }
            } else {
                let text = "No matching hand in this range.";
                let rr = seek.translate(vec2(121., 0.)).with_max_x(r.right());
                label(ui, rr.left_center(), text, 14., MUTED);
                readout(ui, rr, "not found", || text.into());
            }
        }
        rows(ui, r.with_min_y(y + 183.), node, h, price);
        false
    }
}

fn rows(ui: &Ui, r: Rect, node: Node<'_>, h: &Hand, price: Option<&Prices>) {
    let at = |f: f32, mid| pos2(r.left() + f * r.width(), mid);
    let y = r.top() + 11.;
    label(ui, at(0.02, y), "Action", 14., MUTED);
    for (col, title) in [
        (0.53, "Frequency"),
        (0.755, "As played"),
        (0.98, "Best later"),
    ] {
        right(ui, at(col, y), title, 14., MUTED);
    }
    let step = ((r.height() - 105.) / node.choices().len() as f32).min(59.);
    for (i, (action, child)) in node.choices().enumerate() {
        let area = rect(
            r.left(),
            r.top() + 31. + i as f32 * step,
            r.width(),
            step - 4.,
        );
        ui.painter().rect_filled(area, 7, WELL);
        let mid = area.center().y;
        let name = decision::name(action, node, child);
        let value = |best: bool| {
            price.map_or_else(
                || "—".into(),
                |p| net_bb((if best { p.best[i] } else { p.after[i] }) / 100.),
            )
        };
        let (fixed, better) = (value(false), value(true));
        let rate = h.lock.and_then(|m| m.shares().nth(i).flatten());
        let locked = rate.is_some();
        let color = if rate == Some(0) { MUTED } else { TEXT };
        heading(ui, at(0.02, mid), &name, 14., color);
        let freq = match rate {
            Some(0) => "Locked out".into(),
            Some(bp) => format!("Fixed {}%", f64::from(bp) / 100.),
            None => frequency(h.policy[i]),
        };
        right(
            ui,
            at(0.53, mid),
            freq,
            15.,
            if locked { GOLD } else { MINT },
        );
        right(ui, at(0.755, mid), &fixed, 15., color);
        right(ui, at(0.98, mid), &better, 15., color);
        let detail = format!(
            "{name}. {}{}. As played {fixed} bb. Best later {better} bb.",
            if locked { "Fixed " } else { "" },
            deal::frequency(h.policy[i])
        );
        let detail = if rate == Some(0) {
            format!("{detail} Locked out for this hand. Both prices are hypothetical.")
        } else {
            detail
        };
        readout(ui, area, ("action price", i), || detail.clone());
        ui.interact(
            area,
            ui.make_persistent_id(("price detail", i)),
            Sense::hover(),
        )
        .on_hover_text(detail);
    }
    let hint = if price.is_none() {
        "No compatible opposing hands reach this line. Action values are unavailable."
    } else if h.lock.is_some() {
        "Fixed rates include forced remainders. Locked out means fixed at zero. Prices try each move once in net bb. As played keeps later locks. Best later frees this seat."
    } else {
        "Both columns show net bb from the start. As played follows the strategy after this move. Best later lets you optimize your future choices without locks."
    };
    let hint_area = r.with_min_y(r.bottom() - 64.);
    paragraph(ui, hint_area, hint, MUTED);
    readout(ui, hint_area, "meaning", || hint.into());
}
