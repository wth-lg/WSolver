//! Sort the displayed street. Every probability remains conditional on
//! the same hand filter and betting history as the grid.
mod groups;
use super::*;
pub(super) use groups::Display;
use wsolver::three::physical::CardBreakdown;

#[derive(Default, Clone, Copy, PartialEq)]
enum Group {
    #[default]
    Card,
    Rank,
    Suit,
}
#[derive(Default, Clone, Copy, PartialEq)]
enum Order {
    #[default]
    Best,
    Worst,
    Chance,
}

#[derive(Default)]
pub(super) struct List {
    group: Group,
    order: Order,
    page: usize,
}

pub(super) enum Pick {
    Stay,
    Back,
    Card(Card),
}

impl List {
    fn name(&self, key: u8) -> String {
        match self.group {
            Group::Card => card_names(&[key]),
            Group::Suit => ["Clubs", "Diamonds", "Hearts", "Spades"][key as usize].into(),
            Group::Rank => [
                "Twos", "Threes", "Fours", "Fives", "Sixes", "Sevens", "Eights", "Nines", "Tens",
                "Jacks", "Queens", "Kings", "Aces",
            ][key as usize]
                .into(),
        }
    }

    pub fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        board: &[Card],
        view: &CardBreakdown,
        seat: usize,
        scope: &str,
    ) -> Pick {
        self.table(ui, r, board, Display::Net(view, seat), scope)
    }

    pub(super) fn table(
        &mut self,
        ui: &Ui,
        r: Rect,
        board: &[Card],
        source: Display<'_>,
        scope: &str,
    ) -> Pick {
        panel(ui, r);
        let col_index = source.column();
        let baseline = source.baseline();
        let rates = matches!(source, Display::Action(..));
        let seat = match source {
            Display::Net(_, s) => s,
            Display::Action(data, ..) => data.seat,
        };
        let r = r.shrink(20.);
        let x = r.left();
        let y = r.top();
        let right_edge = r.right();
        let title = if board.len() == 3 {
            "Compare turns"
        } else {
            "Compare rivers"
        };
        heading(ui, pos2(x, y + 19.), title, 24., TEXT);
        let note = match source {
            Display::Net(..) => format!(
                "{scope}  ·  Seat {} average  {} bb",
                seat + 1,
                net_bb(baseline / 100.)
            ),
            Display::Action(_, _, name) => format!(
                "{scope}  ·  Seat {}  ·  {name}   {} on average",
                seat + 1,
                frequency(baseline)
            ),
        };
        label(ui, pos2(x, y + 54.), &note, 14., MUTED);
        for (i, &v) in board.iter().enumerate() {
            card(ui, rect(right_edge - 368. + 41. * i as f32, y, 36., 51.), v);
        }
        readout(
            ui,
            rect(x, y, r.width() - 169., 64.),
            "report heading",
            || format!("{title}. {note}. Board {}", card_names(board)),
        );
        if button(
            ui,
            rect(right_edge - 144., y + 6., 144., 40.),
            "Back to grid",
            None,
        ) {
            return Pick::Back;
        }
        let tab = |start: f32, name: &str, on: bool| {
            let bounds = rect(start, y + 77., 112., 37.);
            let response = hit(ui, bounds, ("sort report", name));
            let color = nav_tab(ui, &response, name, on);
            ui.painter().text(
                bounds.center(),
                Align2::CENTER_CENTER,
                name,
                bold(15.),
                color,
            );
            response.clicked()
        };
        for (i, (name, group)) in [
            ("Cards", Group::Card),
            ("Ranks", Group::Rank),
            ("Suits", Group::Suit),
        ]
        .into_iter()
        .enumerate()
        {
            if tab(x + 116. * i as f32, name, group == self.group) {
                self.group = group;
                self.page = 0;
                ui.ctx().request_discard("Group next cards");
            }
        }
        for (i, (name, order)) in [
            (if rates { "Highest" } else { "Best first" }, Order::Best),
            (if rates { "Lowest" } else { "Worst first" }, Order::Worst),
            ("Most likely", Order::Chance),
        ]
        .into_iter()
        .enumerate()
        {
            if tab(
                right_edge - 344. + 116. * i as f32,
                name,
                order == self.order,
            ) {
                self.order = order;
                self.page = 0;
                ui.ctx().request_discard("Sort next cards");
            }
        }
        let rows = source.rows(self.group, self.order);
        let per = ((r.height() - 205.) / 41.).max(1.) as usize;
        let pages = rows.len().div_ceil(per).max(1);
        self.page = self.page.min(pages - 1);
        let start = per * self.page;
        let col = |k: usize| x + 207. + (r.width() - 229.) * (k + 1) as f32 / 5.;
        let difference = |row: &groups::Row| {
            row.values[col_index].map(|v| {
                if rates {
                    (v - baseline) * 100.
                } else {
                    (v - baseline) / 100.
                }
            })
        };
        let peak = rows
            .iter()
            .filter_map(difference)
            .map(f64::abs)
            .fold(0., f64::max);
        let head = y + 140.;
        let change = if rates {
            "Change (pp)".to_owned()
        } else {
            format!("Seat {} change", seat + 1)
        };
        label(
            ui,
            pos2(x + 13., head),
            match self.group {
                Group::Card => "Card",
                Group::Rank => "Rank",
                Group::Suit => "Suit",
            },
            14.,
            MUTED,
        );
        let heads = if rates {
            [
                "After bets",
                "Before bets",
                "Line rate",
                "Move rate",
                change.as_str(),
            ]
        } else {
            [
                "Chance",
                "Seat 1 bb",
                "Seat 2 bb",
                "Seat 3 bb",
                change.as_str(),
            ]
        };
        for (i, title) in heads.into_iter().enumerate() {
            right(
                ui,
                pos2(col(i), head),
                title,
                14.,
                if i == col_index + 1 { MINT } else { MUTED },
            );
        }
        for (i, row) in rows.iter().skip(start).take(per).enumerate() {
            let cell = rect(x, y + 158. + i as f32 * 41., r.width(), 37.);
            let mid = cell.center().y;
            let name = self.name(row.key);
            let odds = row.probability.map_or_else(|| "—".into(), frequency);
            let count = if row.count == 1 {
                "1 card".into()
            } else {
                format!("{} cards", row.count)
            };
            let mut text = if rates {
                format!("{name}, {count}. {odds} after bets.")
            } else {
                format!("{name}, {count}. {odds} chance.")
            };
            let mut bg = WELL;
            let exact = self.group == Group::Card;
            if exact {
                let response = hit(ui, cell, ("price row", row.key));
                if response.clicked() {
                    return Pick::Card(row.key);
                }
                if response.hovered() || response.has_focus() {
                    bg = rgb(40, 54, 76);
                }
                response.widget_info(|| {
                    WidgetInfo::labeled(Role::Button, true, format!("Inspect {name}"))
                });
            }
            ui.painter().rect_filled(cell, 7, bg);
            if exact {
                card_badge(ui, rect(x + 13., mid - 12., 41., 24.), row.key);
                label(ui, pos2(x + 69., mid), &name, 15., TEXT);
            } else {
                heading(ui, pos2(x + 14., mid), &name, 15., TEXT);
                label(ui, pos2(x + 112., mid), &count, 14., MUTED);
            }
            right(ui, pos2(col(0), mid), &odds, 15., TEXT);
            for k in 0..3 {
                let v = row.values[k].map_or_else(
                    || "—".into(),
                    |n| {
                        if rates {
                            frequency(n)
                        } else {
                            net_bb(n / 100.)
                        }
                    },
                );
                right(
                    ui,
                    pos2(col(k + 1), mid),
                    &v,
                    15.,
                    if k == col_index { MINT } else { TEXT },
                );
                if rates {
                    text += &format!(" {} {v}.", heads[k + 1]);
                } else {
                    text += &format!(" Seat {} {v} bb.", k + 1);
                }
            }
            let delta = difference(row);
            let d = delta.map_or_else(|| "—".into(), net_bb);
            let color = match delta {
                Some(v) if v > 0. => MINT,
                Some(v) if v < 0. => CORAL,
                _ => MUTED,
            };
            right(ui, pos2(col(4), mid), &d, 15., color);
            if let Some(d) = delta.filter(|_| peak > 0.) {
                let y = mid + 13.;
                let track = (col(4) - col(3) - 32.).min(124.);
                let center = col(4) - 0.5 * track;
                let w = (d / peak) as f32 * 0.5 * track;
                ui.painter()
                    .rect_filled(rect(col(4) - track, y, track, 2.), 1, rgb(51, 65, 83));
                ui.painter()
                    .rect_filled(rect(center + w.min(0.), y, w.abs(), 2.), 1, color);
                ui.painter()
                    .rect_filled(rect(center, y - 2., 1., 6.), 0, MUTED);
            }
            if rates {
                text += &format!(" Change {d} percentage points.");
            } else {
                text += &format!(" {change} {d} bb.");
            }
            readout(ui, cell, ("compared", i), || text.clone());
        }
        let bottom = r.bottom() - 37.;
        let hint = if rates {
            "Line rate is the chance of these bets. Change is in percentage points."
        } else if self.group == Group::Card {
            "Choose a card to see it in the grid."
        } else {
            "Each card counts in proportion to its chance."
        };
        label(ui, pos2(x, bottom + 18.), hint, 14., MUTED);
        let page = format!("Page {} of {pages}", self.page + 1);
        right(ui, pos2(right_edge - 246., bottom + 18.), &page, 14., TEXT);
        readout(
            ui,
            rect(x, bottom, r.width() - 240., 39.),
            "report pages",
            || format!("{page}. {hint}"),
        );
        if self.page > 0
            && button(
                ui,
                rect(right_edge - 228., bottom, 109., 37.),
                "Previous",
                None,
            )
        {
            self.page -= 1;
        }
        if self.page + 1 < pages
            && button(ui, rect(right_edge - 111., bottom, 111., 37.), "Next", None)
        {
            self.page += 1;
        }
        Pick::Stay
    }
}
