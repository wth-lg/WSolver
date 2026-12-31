use super::{ResultView, hands, key, result::rate};
use crate::desktop::paint::*;
use eframe::egui::*;

struct Row {
    cards: [u8; 2],
    share: f64,
    old: f64,
    new: f64,
}
impl Row {
    fn change(&self) -> f64 {
        self.new - self.old
    }
    fn impact(&self) -> f64 {
        self.change() * self.share
    }
    fn matches(&self, filter: usize) -> bool {
        match filter {
            1 => self.change() >= 0.01,
            2 => self.change() <= -0.01,
            3 => self.change().abs() < 0.01,
            _ => true,
        }
    }
}
fn points(x: f64) -> String {
    if x.abs() < 0.00005 {
        "0.00".into()
    } else {
        format!("{:+.2}", x * 100.)
    }
}
pub(super) struct List {
    rows: Vec<Row>,
    filter: usize,
    page: usize,
}
const SIZE: usize = 6;
impl List {
    pub(super) fn new(v: &ResultView) -> Self {
        let d = &v.both.start;
        let mut rows: Vec<_> = d
            .hands
            .iter()
            .filter(|h| h.reach > 0.)
            .map(|h| Row {
                cards: hands::cards(h.combo),
                share: h.reach / d.reach,
                old: v.only.start.hand(h.combo).unwrap().offers[1].frequency,
                new: h.offers[1].frequency,
            })
            .collect();
        rows.sort_by(|a, b| b.impact().abs().total_cmp(&a.impact().abs()));
        Self {
            rows,
            filter: 0,
            page: 0,
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, row: Rect, area: Rect) -> Option<Option<[u8; 2]>> {
        if button(
            ui,
            row.with_min_x(row.right() - 156.),
            "Back to guide",
            None,
        ) || key(ui, Key::Escape)
            || key(ui, Key::C)
        {
            return Some(None);
        }
        heading(ui, row.left_center(), "Which hands change?", 20., TEXT);
        let filters = ["All hands", "Bet more", "Bet less", "Similar"];
        for (i, name) in filters.into_iter().enumerate() {
            let r = rect(
                row.right() - 685. + i as f32 * 130.,
                row.top(),
                120.,
                row.height(),
            );
            if button(ui, r, name, (self.filter == i).then_some(MINT)) {
                self.filter = i;
                self.page = 0;
                ui.ctx().request_discard("Filter by change in turn betting");
            }
        }
        let rows = self.rows.iter().filter(|x| x.matches(self.filter));
        let count = rows.clone().count();
        let share = if count == self.rows.len() {
            1.
        } else {
            rows.clone().map(|x| x.share).sum()
        };
        let net = rows.clone().map(|x| x.impact()).sum();
        let pages = count.div_ceil(SIZE).max(1);
        let cut = area.left() + area.width() * 0.34;
        let a = area.with_max_x(cut - 7.);
        let b = area.with_min_x(cut + 7.);
        panel(ui, a);
        panel(ui, b);
        let a = a.shrink(19.);
        let b = b.shrink(17.);
        let pt = |y| a.min + vec2(0., y);
        let t = format!("{}   ·   {count}", filters[self.filter]);
        heading(ui, pt(16.), &t, 18., TEXT);
        let weight = format!("{} of the range", rate(share));
        label(ui, pt(50.), &weight, 16., MUTED);
        let amount = format!("{} points", points(net));
        heading(
            ui,
            pt(110.),
            &amount,
            26.,
            if net < 0. { GOLD } else { MINT },
        );
        let what = "Contribution to the change in the whole range’s betting frequency, in percentage points.";
        paragraph(ui, a.with_min_y(pt(137.).y), what, TEXT);
        let text = "Compare turn bets when the river must check through with turn bets when either player can bet the river.";
        paragraph(ui, a.with_min_y(pt(233.).y), text, MUTED);
        let how = "The largest changes after weighting by share come first. Similar means less than a point apart. Press 1–6 to open a row on this page.";
        paragraph(ui, a.with_min_y(pt(331.).y), how, MUTED);
        readout(ui, a, "rank hands", || {
            format!("Which hands change? {t}. {weight}. {amount}. {what} {text} {how}")
        });
        let start = self.page * SIZE;
        let cols = [0.278, 0.471, 0.653, 0.795].map(|q| b.left() + b.width() * q);
        label(ui, b.min + vec2(0., 17.), "Cards", 14., MUTED);
        for (x, s) in cols
            .into_iter()
            .zip(["Share", "No river bets", "Can bet", "Points"])
        {
            right(ui, pos2(x, b.top() + 17.), s, 14., MUTED);
        }
        let height = ((b.height() - 96.) / SIZE as f32).min(99.);
        if count == 0 {
            let hint = "No hands match. Try All hands.";
            paragraph(ui, b.with_min_y(b.top() + 65.), hint, TEXT);
            readout(ui, b, "no changes", || hint.into());
        }
        let keys = [
            Key::Num1,
            Key::Num2,
            Key::Num3,
            Key::Num4,
            Key::Num5,
            Key::Num6,
        ];
        for (i, x) in rows.skip(start).take(SIZE).enumerate() {
            let r = rect(
                b.left(),
                b.top() + 37. + i as f32 * height,
                b.width(),
                height,
            );
            let y = r.center().y;
            ui.painter()
                .hline(r.x_range(), r.top(), Stroke::new(1., LINE));
            for (k, c) in x.cards.into_iter().enumerate() {
                card(ui, rect(r.left() + 37. * k as f32, y - 21., 30., 42.), c)
            }
            let [w, l, h] = [x.share, x.old, x.new].map(rate);
            let diff = points(x.change());
            let color = if x.change().abs() < 0.01 {
                MUTED
            } else if x.change() > 0. {
                MINT
            } else {
                GOLD
            };
            for (j, s) in [&w, &l, &h, &diff].into_iter().enumerate() {
                right(
                    ui,
                    pos2(cols[j], y),
                    s,
                    15.,
                    if j == 3 { color } else { TEXT },
                );
            }
            let rank = start + i + 1;
            let label = format!("Hand {rank}");
            readout(
                ui,
                r.with_max_x(cols[3] + 5.),
                ("compared hand", rank),
                || {
                    format!(
                        "{label}. {}. Share {w}. No river bets {l}. Can bet {h}. Change {diff} points.",
                        card_names(&x.cards)
                    )
                },
            );
            let action = rect(cols[3] + 15., y - 19., b.right() - cols[3] - 15., 38.);
            if button(ui, action, &label, None) || key(ui, keys[i]) {
                return Some(Some(x.cards));
            }
        }
        let foot = b.with_min_y(b.bottom() - 42.);
        let slot = |i: f32| rect(foot.left() + i * 102., foot.top(), 94., 42.);
        let last = pages - 1;
        let next = if self.page > 0 && (button(ui, slot(0.), "First", None) || key(ui, Key::Home)) {
            0
        } else if self.page > 0
            && (button(ui, slot(1.), "Previous", None) || key(ui, Key::ArrowLeft))
        {
            self.page - 1
        } else if self.page < last
            && (button(ui, slot(if self.page > 0 { 2. } else { 0. }), "Next", None)
                || key(ui, Key::ArrowRight))
        {
            self.page + 1
        } else if self.page < last
            && (button(ui, slot(if self.page > 0 { 3. } else { 1. }), "Last", None)
                || key(ui, Key::End))
        {
            last
        } else {
            self.page
        };
        let counter = format!("Page {} of {pages}", self.page + 1);
        right(ui, foot.right_center(), &counter, 15., MUTED);
        readout(ui, foot.with_min_x(slot(3.).right()), "hands page", || {
            counter.clone()
        });
        if self.page != next {
            self.page = next;
            ui.ctx().request_discard("Show the next group");
        }
        None
    }
}
