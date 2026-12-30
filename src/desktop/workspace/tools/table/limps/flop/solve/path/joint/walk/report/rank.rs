use super::{Cards, Measure, card_at, key, rate};
use crate::desktop::paint::*;
use eframe::egui::*;

#[derive(Clone, Copy, Default, PartialEq)]
enum Kind {
    #[default]
    All,
    Pair,
    High,
    Flush,
}

impl Kind {
    fn accepts(self, c: u8, board: [u8; 4]) -> bool {
        match self {
            Self::All => true,
            Self::Pair => board.iter().any(|&b| b / 4 == c / 4),
            Self::High => board.iter().all(|&b| b / 4 < c / 4),
            Self::Flush => {
                (0..4).any(|s| board.into_iter().chain([c]).filter(|b| b % 4 == s).count() >= 3)
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Filters {
    pub page: usize,
    low: bool,
    suit: Option<u8>,
    kind: Kind,
}

impl Filters {
    pub fn draw(
        &mut self,
        ui: &mut Ui,
        area: Rect,
        view: &Cards,
        board: [u8; 4],
        total: f64,
    ) -> Option<u8> {
        let cut = area.left() + area.width() * 0.56;
        let a = area.with_max_x(cut - 6.);
        let b = area.with_min_x(cut + 6.);
        panel(ui, a);
        panel(ui, b);
        let a = a.shrink(13.);
        let b = b.shrink(16.);
        let pt = |y| b.min + vec2(0., y);
        let order = if self.low { "Low first" } else { "High first" };
        let metric = match view.metric {
            Measure::Net => "Net result",
            Measure::Bet => "Bet frequency",
            Measure::Chance => "Card chance",
        };
        heading(ui, pt(18.), metric, 18., TEXT);
        if button(
            ui,
            rect(b.right() - 127., b.top(), 127., 37.),
            order,
            Some(BLUE),
        ) {
            self.low = !self.low;
            self.page = 0;
            ui.ctx().request_discard("Reverse ranking");
            return None;
        }
        let step = (b.width() + 6.) / 4.;
        for (i, suit) in ["Clubs", "Diamonds", "Hearts", "Spades"]
            .into_iter()
            .enumerate()
        {
            let active = self.suit == Some(i as u8);
            let r = rect(b.left() + i as f32 * step, pt(53.).y, step - 6., 37.);
            if button(ui, r, suit, active.then_some(MINT)) {
                self.suit = (!active).then_some(i as u8);
                self.page = 0;
                ui.ctx().request_discard("Filter suits");
            }
        }
        let width = (b.width() + 6.) / 2.;
        for (i, (k, title)) in [
            (Kind::All, "Any rank"),
            (Kind::Pair, "Pairs the board"),
            (Kind::High, "Overcards"),
            (Kind::Flush, "Flush possible"),
        ]
        .into_iter()
        .enumerate()
        {
            let r = rect(
                b.left() + (i % 2) as f32 * width,
                pt(102. + (i / 2) as f32 * 43.).y,
                width - 6.,
                37.,
            );
            if button(ui, r, title, (self.kind == k).then_some(MINT)) {
                self.kind = k;
                self.page = 0;
                ui.ctx().request_discard("Filter the board");
            }
        }
        let mut list: Vec<_> = (0..52)
            .filter_map(|i| {
                let c = card_at(i);
                if self.suit.is_some_and(|s| s != c % 4) || !self.kind.accepts(c, board) {
                    return None;
                }
                let v = view.get(i)?;
                Some((c, v, view.measure(v, total)))
            })
            .collect();
        list.sort_by(|a, b| {
            let order = a.2.total_cmp(&b.2);
            if self.low { order } else { order.reverse() }
        });
        let count = list.len();
        let mass = list.iter().map(|(_, v, _)| v.reach).sum::<f64>();
        let chance = if mass >= total * (1. - 1e-12) {
            "100.00%".into()
        } else {
            rate(mass / total)
        };
        let top = if count == 0 {
            "No matching rivers".into()
        } else {
            format!(
                "{count} {}   ·   {chance} combined chance",
                if count == 1 { "card" } else { "cards" }
            )
        };
        let net = if count == 0 {
            "Clear a filter or choose a different suit.".into()
        } else {
            let avg = list.iter().map(|(_, v, _)| v.net_bb * v.reach).sum::<f64>() / mass;
            let freq = list.iter().map(|(_, v, _)| v.mix[1] * v.reach).sum::<f64>() / mass;
            format!("Bet {}   ·   Net {avg:+.3} bb", rate(freq))
        };
        ui.painter()
            .hline(b.x_range(), pt(198.).y, Stroke::new(1., LINE));
        heading(ui, pt(222.), &top, 17., TEXT);
        label(ui, pt(251.), &net, 16., MINT);
        let tip = if count == 0 {
            "Flush possible means at least three board cards share a suit. Overcards rank above all four turn cards."
        } else {
            "Select a row to play that river. The average above uses the chance of each card that matches your filters."
        };
        let r = b.with_min_y(pt(275.).y).with_max_y(b.bottom() - 47.);
        paragraph(ui, r, tip, MUTED);
        let suit = self.suit.map_or("All suits", |i| {
            ["Clubs", "Diamonds", "Hearts", "Spades"][i as usize]
        });
        let kind = match self.kind {
            Kind::All => "Any rank",
            Kind::Pair => "Pairs the board",
            Kind::High => "Overcards",
            Kind::Flush => "Flush possible",
        };
        readout(
            ui,
            b.with_min_y(pt(200.).y).with_max_y(r.bottom()),
            "rankings",
            || {
                format!(
                    "{metric}. {order}. {suit}. {kind}. {top}. {}. {tip}",
                    net.trim_end_matches('.')
                )
            },
        );
        if button(ui, b.with_min_y(b.bottom() - 39.), "Clear filters", None) {
            self.kind = Kind::All;
            self.suit = None;
            self.page = 0;
            ui.ctx().request_discard("Clear filters");
            return None;
        }
        let per_page = 6;
        let pages = count.div_ceil(per_page).max(1);
        let end = a.with_min_y(a.bottom() - 37.);
        self.page = self.page.min(pages - 1);
        if self.page > 0
            && (button(ui, end.with_max_x(end.left() + 125.), "Previous", None)
                || key(ui, Key::ArrowLeft))
        {
            self.page -= 1;
            ui.ctx().request_discard("Previous rivers");
        }
        if self.page + 1 < pages
            && (button(ui, end.with_min_x(end.right() - 125.), "Next", None)
                || key(ui, Key::ArrowRight))
        {
            self.page += 1;
            ui.ctx().request_discard("More rivers");
        }
        if count == 0 {
            heading(ui, a.min + vec2(19., 42.), "Try another group", 21., TEXT);
            paragraph(
                ui,
                a.shrink(19.).with_min_y(a.top() + 71.),
                "No remaining card meets these conditions. Try another suit, select Any rank or clear both filters.",
                MUTED,
            );
            return None;
        }
        let page = format!("Page {} of {pages}", self.page + 1);
        ui.painter()
            .text(end.center(), Align2::CENTER_CENTER, &page, bold(15.), MUTED);
        readout(ui, end.shrink2(vec2(125., 0.)), "page", || page.clone());
        let x = |t: f32| a.left() + a.width() * t;
        heading(ui, a.min + vec2(7., 13.), "River", 15., TEXT);
        for (i, (m, label)) in [
            (Measure::Chance, "Chance %"),
            (Measure::Bet, "Bet"),
            (Measure::Net, "Net (bb)"),
        ]
        .into_iter()
        .enumerate()
        {
            right(
                ui,
                pos2(x(0.41 + i as f32 * 0.236), a.top() + 13.),
                label,
                15.,
                if m == view.metric { MINT } else { MUTED },
            )
        }
        let h = (a.height() - 76.) / per_page as f32;
        for (i, &(c, b, _)) in list
            .iter()
            .skip(self.page * per_page)
            .take(per_page)
            .enumerate()
        {
            let rr = rect(a.left(), a.top() + 31. + i as f32 * h, a.width(), h - 5.);
            let response = keyed_button(ui, rr, "", None, ("ranked river", c));
            let rank = self.page * per_page + i + 1;
            response.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    true,
                    format!("River {rank}. {}", view.description(c, b, total)),
                )
            });
            let y = rr.center().y;
            let face = (h - 12.).min(56.);
            label(ui, pos2(x(0.02), y), rank, 14., MUTED);
            card(ui, rect(x(0.09), y - face / 2., face * 0.72, face), c);
            right(
                ui,
                pos2(x(0.41), y),
                format!("{:.3}%", 100. * b.reach / total),
                15.,
                TEXT,
            );
            right(ui, pos2(x(0.646), y), rate(b.mix[1]), 15., GOLD);
            right(
                ui,
                pos2(x(0.882), y),
                format!("{:+.3}", b.net_bb),
                15.,
                TEXT,
            );
            right(ui, pos2(x(0.97), y), "›", 22., MINT);
            if response.clicked() {
                return Some(c);
            }
        }
        None
    }
}
