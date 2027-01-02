use super::super::{
    combo_index,
    result::{percent, price},
};
use super::*;
use wsolver::table::external::board::Reading;

pub(super) struct Pair {
    pub(super) a: usize,
    pub(super) b: usize,
    pub(super) range: bool,
    pub(super) fresh: Option<pending::Work<wsolver::table::external::board::Analysis>>,
    pub(super) viewing: bool,
}

impl Pair {
    pub(super) fn new(values: &Reading) -> Self {
        let mut order = (0..values.strategy().len()).collect::<Vec<_>>();
        order.sort_by(|&i, &j| {
            values
                .price(j)
                .unwrap()
                .ticks
                .total_cmp(&values.price(i).unwrap().ticks)
        });
        Self {
            a: order[0],
            b: order[1],
            range: false,
            fresh: None,
            viewing: false,
        }
    }
}

impl Study {
    pub(super) fn compare(&mut self, ui: &Ui, head: Rect, area: Rect, hand: [Card; 2]) {
        let exact = self.prices.range.complete();
        if !exact && self.check_prices(ui, head, area, hand) {
            return;
        }
        let title = "Compare moves";
        heading(ui, head.left_center(), title, 19., TEXT);
        readout(
            ui,
            head.with_max_x(head.left() + 220.),
            "comparison heading",
            || title.into(),
        );
        if button(
            ui,
            head.with_min_x(head.right() - 146.),
            "Back to prices",
            None,
        ) || key(ui, Key::Escape)
        {
            self.comparison = None;
            ui.ctx().request_discard("Return to move prices");
            return;
        }
        let p = &self.prices;
        let pair = self.comparison.as_mut().unwrap();
        let board = self.fit.policy().board();
        let node = board.tree().node(p.index).unwrap();
        let hand_price = p.hand(combo_index(hand[0], hand[1]));
        let range = pair.range || hand_price.is_none();
        let values = hand_price.filter(|_| !range).unwrap_or(&p.range);
        let who = seat(board.line().game().stacks.len(), p.seat);
        let name = |i| prices::name(node, p.actions[i]);
        let mid = area.left() + area.width() * 0.38;
        let left = area.with_max_x(mid - 6.);
        let right_box = area.with_min_x(mid + 6.);
        panel(ui, left);
        panel(ui, right_box);
        let b = left.shrink(20.);
        let top = b.min;
        heading(ui, top + vec2(0., 12.), who, 17., TEXT);
        let w = ((b.width() - 32.) / 5.).min(61.);
        for (i, &c) in board.cards().iter().enumerate() {
            card(
                ui,
                rect(b.left() + i as f32 * (w + 8.), b.top() + 41., w, w * 1.4),
                c,
            );
        }
        let y = 41. + w * 1.4;
        let intro = if range {
            "All hands together"
        } else {
            "This example hand"
        };
        heading(ui, top + vec2(0., y + 30.), intro, 17., MINT);
        if !range {
            for (i, c) in hand.into_iter().enumerate() {
                card(
                    ui,
                    rect(
                        b.left() + i as f32 * (w + 8.),
                        b.top() + y + 54.,
                        w,
                        w * 1.4,
                    ),
                    c,
                );
            }
        }
        let portion = if range {
            String::new()
        } else {
            prices::share(
                ui,
                top + vec2(2. * w + 31., y + 42. + w * 0.7),
                values.probability,
            )
        };
        let explain = if range {
            "Compare what would happen if every hand here chose the same move, then returned to the trained strategy."
        } else if values.probability < prices::RARE {
            "This compares one rare hand. Switch to the range to see what the difference looks like for this player overall."
        } else if exact {
            "Both moves face every legal hand and board finish. Each hand counts according to how often it reaches this decision."
        } else {
            "Both choices face the same deals. This helps separate the price difference from a lucky draw."
        };
        paragraph(
            ui,
            b.with_min_y(b.top() + y + 64. + if range { 0. } else { w * 1.4 }),
            explain,
            MUTED,
        );
        let cards = if range {
            String::new()
        } else {
            format!("{}. ", card_names(&hand))
        };
        readout(ui, b, "pair subject", || {
            format!(
                "{who}. Board {}. {intro}. {cards}{portion}{explain}",
                card_names(board.cards())
            )
        });
        if hand_price.is_some()
            && button(
                ui,
                b.with_min_y(b.bottom() - 42.),
                if range { "Show hand" } else { "Show range" },
                None,
            )
        {
            pair.range = !range;
            ui.ctx().request_discard("Compare the same two actions");
        }
        let r = right_box.shrink(21.);
        let at = |y| r.min + vec2(0., y);
        let width = (r.width() - 16.) / 2.;
        let k = p.actions.len();
        for (j, i) in [pair.a, pair.b].into_iter().enumerate() {
            let x = r.left() + j as f32 * (width + 16.);
            let b = rect(x, r.top(), width, 42.);
            let title = name(i);
            let mut moved = false;
            if button(ui, b, &title, Some(if j == 0 { MINT } else { BLUE })) {
                let other = if j == 0 { pair.b } else { pair.a };
                let next = (1..k).map(|d| (i + d) % k).find(|&q| q != other);
                if let Some(next) = next {
                    if j == 0 { pair.a = next } else { pair.b = next }
                } else {
                    std::mem::swap(&mut pair.a, &mut pair.b);
                }
                moved = true;
            }
            let net = price(values.price(i).unwrap().ticks / 2.);
            let freq = percent(values.strategy()[i]);
            let desc = format!("{net} bb    ·    {freq}");
            label(ui, b.left_bottom() + vec2(2., 24.), &desc, 15., TEXT);
            readout(ui, b.translate(vec2(0., 39.)), ("price for", j), || {
                format!("{title}. {desc}")
            });
            if moved {
                ui.ctx().request_discard("Choose another comparison");
                return;
            }
        }
        let tip = if k == 2 {
            "Choose either move to reverse the comparison."
        } else {
            "Select a move to cycle through alternatives."
        };
        label(ui, at(100.), tip, 14., MUTED);
        let separation = values.difference(pair.a, pair.b).unwrap();
        let edge = separation.ticks / 2.;
        let headline = format!("{} vs {}", name(pair.a), name(pair.b));
        let difference = format!("{} bb", price(edge));
        let se = separation.error.map(|v| v / 2.);
        let err = if exact {
            "All legal hand pairs    ·    No sampling error".to_string()
        } else {
            se.map_or("Too few deals for an error estimate".into(), |s| {
                format!("Paired standard error    {s:.4} bb")
            })
        };
        let block = r.with_min_y(r.top() + 128.).with_max_y(r.top() + 269.);
        ui.painter().rect_filled(block, 12, rgb(17, 49, 53));
        let at = |y| block.min + vec2(18., y);
        heading(ui, at(26.), &headline, 16., TEXT);
        heading(ui, at(68.), &difference, 28., MINT);
        label(ui, at(111.), &err, 15., TEXT);
        let close = !exact && (se.is_none_or(|s| edge.abs() <= 2. * s) || values.effective() < 32.);
        let h = if close {
            "These prices are hard to separate"
        } else {
            "How to read the gap"
        };
        let what = if close {
            "The gap is within two standard errors or rests on few deals. Treat the order as tentative."
        } else {
            "A positive gap favors the first move. The most frequent move during training can have a lower price on new deals."
        };
        let detail = if exact {
            "A positive gap favors the first move. We know the prices for the current strategies. More training or different starting ranges can change them.".into()
        } else {
            format!(
                "{what} The error describes fresh deals only. More training can change both prices."
            )
        };
        heading(ui, at(178.), h, 17., TEXT);
        paragraph(
            ui,
            r.with_min_x(r.left() + 18.).with_min_y(r.top() + 333.),
            &detail,
            MUTED,
        );
        readout(ui, block, "price comparison", || {
            format!("{tip} {headline}. {difference}. {err}. {h}. {detail}")
        });
    }
}
