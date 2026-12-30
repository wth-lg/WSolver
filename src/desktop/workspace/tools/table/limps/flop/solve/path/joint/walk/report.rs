mod rank;
use super::super::super::deck::card_at;
use super::super::result::rate;
use super::{FULL, Screen, ThreadPoolBuilder, Walk, bb, id, key, wager};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::table::turn::{Breakdown, RiverReport};

#[derive(Clone, Copy, PartialEq)]
enum Measure {
    Bet,
    Net,
    Chance,
}

pub(super) struct Cards {
    data: RiverReport,
    hand: [u8; 2],
    bet: u32,
    private: bool,
    metric: Measure,
    list: Option<rank::Filters>,
    index: u8,
}

impl Walk {
    pub(super) fn compare_cards(&self) -> Screen<Cards> {
        let solution = self.solution.clone();
        let node = self.path.last().unwrap().id;
        let p = solution.plan();
        let at = p.tree().node(node).unwrap();
        let seat = p.runouts().chance().seats()[at.actor().unwrap()];
        let pair = self
            .path
            .iter()
            .rev()
            .find_map(|s| {
                let (d, h) = s.prices.as_ref()?;
                (d.seat == seat).then_some(*h)
            })
            .unwrap();
        let bet = wager(at);
        Screen::launch(move |stop| {
            let pool = ThreadPoolBuilder::new()
                .num_threads(8)
                .build()
                .map_err(|_| "Could not start the river workers.")?;
            let data = solution
                .river_report(node, Some(id(pair)), &pool, stop)?
                .ok_or("Stopped.")?;
            let mut view = Cards {
                data,
                bet,
                hand: pair,
                private: false,
                metric: Measure::Bet,
                list: None,
                index: 51,
            };
            view.shift(1);
            Ok(view)
        })
    }
}

impl Cards {
    fn get(&self, i: u8) -> Option<&Breakdown> {
        let row = self.data.cards.iter().find(|r| r.card == card_at(i))?;
        if self.private {
            row.hand.as_ref()
        } else {
            row.range.as_ref()
        }
    }
    fn shift(&mut self, step: u8) {
        for _ in 0..52 {
            self.index = (self.index + step) % 52;
            if self.get(self.index).is_some() {
                return;
            }
        }
        if let Some(i) = (0..52).find(|&i| self.get(i).is_some()) {
            self.index = i
        }
    }
    fn measure(&self, b: &Breakdown, total: f64) -> f64 {
        match self.metric {
            Measure::Bet => b.mix[1],
            Measure::Net => b.net_bb,
            Measure::Chance => b.reach / total,
        }
    }
    fn description(&self, c: u8, b: &Breakdown, total: f64) -> String {
        format!(
            "{}. Chance {:.3}%. Bet {}. Net {:+.4} bb.",
            card_names(&[c]),
            100. * b.reach / total,
            rate(b.mix[1]),
            b.net_bb
        )
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        area: Rect,
        board: [u8; 4],
    ) -> Option<Option<u8>> {
        if button(ui, row.with_min_x(row.right() - 145.), "Back to turn", None)
            || key(ui, Key::Escape)
        {
            return Some(None);
        }
        heading(ui, row.left_center(), "River report", 19., TEXT);
        let btn = |x: f32, w| rect(row.right() - x, row.top(), w, row.height());
        let toggle = if self.list.is_some() {
            "Card grid"
        } else {
            "Rank cards"
        };
        if button(ui, btn(850., 116.), toggle, None) || key(ui, Key::L) {
            self.list = if self.list.is_none() {
                Some(rank::Filters::default())
            } else {
                None
            };
            ui.ctx().request_discard("Change the river view");
        }
        let previous = (self.private, self.metric);
        let have = self.data.hand.is_some();
        if button(
            ui,
            btn(720., 120.),
            "Range",
            (!self.private).then_some(MINT),
        ) {
            self.private = false
        }
        let private = have
            && button(
                ui,
                btn(593., 120.),
                "This hand",
                self.private.then_some(MINT),
            );
        if have && (private || key(ui, Key::H)) {
            self.private = private || !self.private;
            if let Some(f) = &mut self.list {
                f.page = 0
            }
            if self.get(self.index).is_none() {
                self.shift(1)
            }
            ui.ctx().request_discard("Change river weights");
            return None;
        }
        for (i, (m, title)) in [
            (Measure::Bet, "Bet %"),
            (Measure::Net, "Net bb"),
            (Measure::Chance, "Chance"),
        ]
        .into_iter()
        .enumerate()
        {
            if button(
                ui,
                btn(448. - i as f32 * 99., 93.),
                title,
                (m == self.metric).then_some(BLUE),
            ) {
                self.metric = m;
                ui.ctx().request_discard("Change river measure");
            }
        }
        if let Some(f) = &mut self.list
            && previous != (self.private, self.metric)
        {
            f.page = 0;
        }
        if self.list.is_none() {
            for (k, step) in [
                (Key::ArrowLeft, 51),
                (Key::ArrowRight, 1),
                (Key::ArrowUp, 39),
                (Key::ArrowDown, 13),
            ] {
                if key(ui, k) {
                    self.shift(step)
                }
            }
        }
        let weighted = if self.private {
            self.data.hand.as_ref().unwrap()
        } else {
            &self.data.range
        };
        let total = weighted.reach;
        let active = if self.private { "This hand" } else { "Range" };
        let vals = (0..52)
            .filter_map(|i| self.get(i))
            .map(|b| self.measure(b, total));
        let n = vals.clone().count();
        let small = vals.clone().fold(f64::INFINITY, f64::min);
        let large = vals.fold(f64::NEG_INFINITY, f64::max);
        let top = area.with_max_y(area.top() + 79.);
        panel(ui, top);
        for (i, &c) in board.iter().enumerate() {
            card(
                ui,
                rect(top.left() + 14. + i as f32 * 47., top.top() + 10., 42., 59.),
                c,
            );
        }
        let x = top.left() + 220.;
        if self.private {
            for (i, &c) in self.hand.iter().enumerate() {
                card(ui, rect(x + i as f32 * 47., top.top() + 10., 42., 59.), c);
            }
        }
        let start = x + if self.private { 108. } else { 0. };
        let title = format!("{}   ·   {active}   ·   {n} cards", FULL[self.data.seat]);
        let mix = format!("Bet {} bb   ·   {}", bb(self.bet), rate(weighted.mix[1]));
        let net = format!("{:+.3} bb average", weighted.net_bb);
        heading(ui, pos2(start, top.top() + 25.), &title, 17., TEXT);
        let note = if have {
            "Weighted by the chance of each card"
        } else {
            "The example never reaches this line."
        };
        label(ui, pos2(start, top.bottom() - 23.), note, 14., MUTED);
        right(ui, top.right_top() + vec2(-17., 25.), &mix, 17., GOLD);
        right(ui, top.right_bottom() - vec2(17., 23.), &net, 15., TEXT);
        readout(ui, top, "report header", || {
            let hand = if self.private {
                format!("{}.", card_names(&self.hand))
            } else {
                String::new()
            };
            format!(
                "River report. Board {}. {title}. {hand} {mix}. {net}. {note}",
                card_names(&board)
            )
        });
        let footer = area.with_min_y(area.bottom() - 92.);
        let grid = area
            .with_min_y(top.bottom() + 10.)
            .with_max_y(footer.top() - 10.);
        if let Some(mut f) = self.list {
            let click = f.draw(ui, area.with_min_y(grid.top()), self, board, total);
            self.list = Some(f);
            return click.map(Some);
        }
        let step = vec2((grid.width() + 5.) / 13., (grid.height() + 5.) / 4.);
        for i in 0..52 {
            let start = grid.min + vec2(f32::from(i % 13) * step.x, f32::from(i / 13) * step.y);
            let r = Rect::from_min_size(start, step - vec2(5., 5.));
            let c = card_at(i);
            let v = self.get(i);
            let h = (r.height() - 29.).min(74.).min((r.width() - 10.) / 0.73);
            let tile = rect(r.center().x - h * 0.365, r.top() + 5., h * 0.73, h);
            let Some(b) = v else {
                ui.painter().rect_filled(r, 6, WELL);
                card(ui, tile, c);
                ui.painter()
                    .rect_filled(tile.expand(1.), 7, Color32::from_black_alpha(168));
                continue;
            };
            let value = self.measure(b, total);
            let rel = if large > small {
                ((value - small) / (large - small)) as f32
            } else {
                0.5
            };
            let (text, end) = match self.metric {
                Measure::Bet => (rate(value), rgb(119, 75, 25)),
                Measure::Net => (format!("{value:+.2}"), rgb(28, 100, 98)),
                Measure::Chance => (format!("{:.2}%", value * 100.), rgb(49, 84, 143)),
            };
            let ink = Color32::from_rgb(
                (26. + rel * (end.r() as f32 - 26.)) as u8,
                (34. + rel * (end.g() as f32 - 34.)) as u8,
                (48. + rel * (end.b() as f32 - 48.)) as u8,
            );
            ui.painter().rect_filled(r, 6, ink);
            card(ui, tile, c);
            ui.painter().text(
                r.center_bottom() - vec2(0., 5.),
                Align2::CENTER_BOTTOM,
                text,
                bold(14.),
                TEXT,
            );
            let response = hit(ui, r, ("report card", c));
            response.widget_info(|| {
                WidgetInfo::selected(
                    Role::Button,
                    true,
                    i == self.index,
                    self.description(c, b, total),
                )
            });
            if i == self.index || response.hovered() || response.has_focus() {
                outline(
                    ui,
                    r.expand(1.),
                    7,
                    if i == self.index { MINT } else { TEXT },
                );
            }
            if response.clicked() {
                self.index = i;
                ui.ctx().request_discard("Preview another river");
                return None;
            }
        }
        let c = card_at(self.index);
        let picked = self.get(self.index).unwrap();
        panel(ui, footer);
        card(
            ui,
            rect(footer.left() + 15., footer.top() + 11., 50., 70.),
            c,
        );
        let freq = rate(picked.mix[1]);
        let summary = format!(
            "Chance {:.3}%   ·   Bet {freq}   ·   Net {:+.4} bb",
            100. * picked.reach / total,
            picked.net_bb
        );
        let guide = "Brighter means higher. Select a card with the arrows or click it.";
        heading(ui, footer.min + vec2(86., 28.), &summary, 17., TEXT);
        label(ui, footer.min + vec2(86., 61.), guide, 14., MUTED);
        readout(
            ui,
            footer.with_max_x(footer.right() - 196.),
            "chosen river",
            || format!("Selected {}. {summary}. {guide}", card_names(&[c])),
        );
        if button(
            ui,
            rect(footer.right() - 180., footer.top() + 22., 164., 48.),
            "See river",
            Some(MINT),
        ) || key(ui, Key::Enter)
        {
            return Some(Some(c));
        }
        None
    }
}
