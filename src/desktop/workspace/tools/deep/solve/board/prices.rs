use super::super::{
    combo_index,
    result::{percent, price},
};
use super::*;
use crate::desktop::workspace::tools::table::hands::action_color;
use wsolver::table::streets::Node;

pub(super) fn name(node: Node<'_>, action: Move) -> String {
    let actor = node.actor().unwrap();
    let before = node.bets();
    let child = node.play(actor, action).unwrap();
    if let Move::RaiseTo(to) = action
        && before.iter().all(|&v| v == 0)
    {
        return format!("Bet {} bb", amount(to));
    }
    title(action, child.bets()[actor] - before[actor])
}

pub(super) const RARE: f64 = 0.0001;

pub(super) fn share(ui: &Ui, pos: Pos2, prob: f64) -> String {
    let rare = prob < RARE;
    let rate = percent(prob);
    let name = if rare { "Rare hand" } else { "Range share" };
    heading(ui, pos, &rate, 18., if rare { GOLD } else { MINT });
    label(
        ui,
        pos + vec2(0., 24.),
        name,
        14.,
        if rare { GOLD } else { MUTED },
    );
    format!("{name}. This exact hand makes up {rate} of the range. ")
}

impl Study {
    pub(super) fn show(
        &mut self,
        ui: &Ui,
        head: Rect,
        area: Rect,
        hand: [Card; 2],
        past: &[Study],
    ) -> Option<usize> {
        if self.open_drill(ui, head) || self.open_report(ui, head) {
            return None;
        }
        let mut next = None;
        let fit = &self.fit;
        let board = fit.policy().board();
        let node = board.tree().node(self.prices.index).unwrap();
        let who = seat(board.line().game().stacks.len(), self.prices.seat);
        let pot = node.committed().iter().map(|&v| u64::from(v)).sum::<u64>();
        let spent = node.committed()[self.prices.seat];
        let p = &self.prices;
        let own = p.hand(combo_index(hand[0], hand[1]));
        let selected = own.unwrap_or(&p.range);
        let title = match board.cards().len() {
            3 => "Flop prices",
            4 => "Turn prices",
            _ => "River prices",
        };
        heading(ui, head.left_center(), title, 20., TEXT);
        if button(
            ui,
            rect(head.right() - 476., head.top(), 148., head.height()),
            "Browse hands",
            None,
        ) || key(ui, Key::G)
        {
            self.hands = Some(super::hands::Chart::new(
                super::hands::Range::from_board(p, fit.policy()),
                hand,
            ));
            ui.ctx().request_discard("Review board range");
            return None;
        }
        let compare = rect(head.right() - 318., head.top(), 170., head.height());
        if button(ui, compare, "Compare moves", Some(BLUE)) || key(ui, Key::C) {
            self.comparison = Some(super::compare::Pair::new(selected));
            ui.ctx().request_discard("Compare a pair of moves");
        }
        let mid = area.left() + area.width() * 0.36;
        let left = area.with_max_x(mid - 6.);
        let right_box = area.with_min_x(mid + 6.);
        panel(ui, left);
        panel(ui, right_box);
        let b = left.shrink(20.);
        let tools = b.with_min_y(b.bottom() - 41.);
        if button(
            ui,
            tools.with_max_x(tools.center().x - 4.),
            "Review line",
            None,
        ) || key(ui, Key::H)
        {
            self.path = Some(history::Path::new(self, past));
            ui.ctx().request_discard("Trace this hand");
            return None;
        }
        if button(
            ui,
            tools.with_min_x(tools.center().x + 4.),
            "Explain hand",
            None,
        ) || key(ui, Key::E)
        {
            self.why = Some(explain::Guide::new(board.cards(), hand));
            ui.ctx().request_discard("Inspect the best five cards");
            return None;
        }
        let at = |y| b.min + vec2(0., y);
        let info = format!("Pot {} bb", amount(pot));
        heading(ui, at(11.), who, 17., TEXT);
        right(ui, at(11.) + vec2(b.width(), 0.), &info, 15., MINT);
        let w = (b.width() / 5. - 6.).min(65.);
        for (i, &c) in board.cards().iter().enumerate() {
            card(
                ui,
                rect(b.left() + i as f32 * (w + 7.), b.top() + 39., w, w * 1.4),
                c,
            );
        }
        let y = 39. + w * 1.4;
        let label_hand = if own.is_some() {
            "Example hand"
        } else {
            "Hand outside this range"
        };
        heading(ui, at(y + 33.), label_hand, 16., TEXT);
        for (i, c) in hand.into_iter().enumerate() {
            card(
                ui,
                rect(
                    b.left() + i as f32 * (w + 7.),
                    b.top() + y + 56.,
                    w,
                    w * 1.4,
                ),
                c,
            );
        }
        let portion = own
            .map(|v| {
                share(
                    ui,
                    at(y + 56. + w * 0.7 - 12.) + vec2(2. * w + 31., 0.),
                    v.probability,
                )
            })
            .unwrap_or_default();
        let cost = format!("{} bb invested", amount(spent));
        let exact = p.range.complete();
        let stats = if exact {
            "All legal hand pairs".to_string()
        } else {
            format!("{:.1} effective draws", selected.effective())
        };
        let start = y + 56. + w * 1.4;
        heading(ui, at(start + 32.), &cost, 17., MINT);
        label(ui, at(start + 57.), &stats, 14., MUTED);
        let why = if own.is_some_and(|v| v.probability < RARE) {
            "This exact hand appears on fewer than 1 in 10,000 deals for this player here. It has little weight in the range."
        } else if own.is_some() && p.index != 0 {
            "The example shows what this player could do with these cards. They do not belong to the previous player."
        } else if own.is_some() {
            "Frequencies show how often to play each move. Prices include what you already put in."
        } else if exact {
            "This hand has no weight in the current range. Showing the full range instead."
        } else {
            "No weight for this hand on the sampled deals. Showing the full range instead."
        };
        paragraph(ui, b.with_min_y(b.top() + start + 80.), why, TEXT);
        readout(ui, b, "flop hand", || {
            format!(
                "{who}. {info}. Board {}. {label_hand} {}. {portion}{cost}. {stats}. {why}",
                card_names(board.cards()),
                card_names(&hand)
            )
        });
        let r = right_box.shrink(20.);
        let top = if own.is_some() {
            "Choose a move to play"
        } else {
            "Play a range move"
        };
        heading(ui, r.min + vec2(0., 10.), top, 19., TEXT);
        let compact = p.actions.len() > 3;
        let boxes = if compact {
            let y = r.top() + 52.;
            let mut columns = "Move    ·    Hand    ·    Range    ·    Net bb    ·    From here bb";
            if own.is_none() {
                columns = "Move    ·    Use    ·    Range    ·    Net bb    ·    From here bb";
            }
            label(ui, pos2(r.left() + 12., y), "Move", 14., MUTED);
            for (part, name) in [
                (0.46, if own.is_none() { "Use" } else { "Hand" }),
                (0.62, "Range"),
                (0.79, "Net bb"),
                (0.98, "From here bb"),
            ] {
                right(ui, pos2(r.left() + part * r.width(), y), name, 13., MUTED);
            }
            readout(
                ui,
                r.with_min_y(y - 12.).with_max_y(y + 12.),
                "price columns",
                || columns.into(),
            );
            r.with_min_y(r.top() + 74.).with_max_y(r.bottom() - 138.)
        } else {
            r.with_min_y(r.top() + 44.).with_max_y(r.bottom() - 150.)
        };
        let h = ((boxes.height() + 10.) / p.actions.len() as f32).min(136.);
        for (i, &m) in p.actions.iter().enumerate() {
            let row = rect(
                boxes.left(),
                boxes.top() + h * i as f32,
                boxes.width(),
                h - if compact { 5. } else { 10. },
            );
            let title = name(node, m);
            let action = hit(ui, row, ("board play", node.index(), i));
            let hot = action.has_focus() || action.hovered();
            action.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Play {title}")));
            let keys = [
                Key::Num1,
                Key::Num2,
                Key::Num3,
                Key::Num4,
                Key::Num5,
                Key::Num6,
                Key::Num7,
                Key::Num8,
                Key::Num9,
            ];
            if action.clicked() || keys.get(i).is_some_and(|&k| key(ui, k)) {
                next = Some(node.play(p.seat, m).unwrap().index());
            }
            let rate = percent(selected.strategy()[i]);
            let avg = percent(p.range.strategy()[i]);
            let cost = selected.price(i).unwrap().ticks / 2.;
            let net = format!("{} bb", price(cost));
            let now = format!("From here {} bb", price(cost + f64::from(spent) / 2.));
            let range = format!("Range {avg}");
            let color = action_color(&p.actions, m);
            ui.painter().rect_filled(row, 11, WELL);
            if hot {
                outline(ui, row, 11, color);
            }
            let at = |x, y| pos2(row.left() + x, row.center().y + y);
            let x = row.width() - 16.;
            let key_label = format!("{}   {title}", i + 1);
            if compact {
                let w = row.width();
                heading(ui, at(12., 0.), &key_label, 14., TEXT);
                right(ui, at(w * 0.46, 0.), &rate, 14., color);
                right(ui, at(w * 0.62, 0.), &avg, 14., MUTED);
                right(ui, at(w * 0.79, 0.), price(cost), 14., TEXT);
                right(
                    ui,
                    at(w * 0.98, 0.),
                    price(cost + f64::from(spent) / 2.),
                    14.,
                    TEXT,
                );
            } else {
                heading(ui, at(16., -14.), &key_label, 16., TEXT);
                heading(ui, at(row.width() * 0.39, -14.), &rate, 18., color);
                right(ui, at(x, -14.), &net, 17., TEXT);
                label(ui, at(16., 11.), &range, 14., MUTED);
                right(ui, at(x, 11.), &now, 14., MUTED);
                let track = rect(row.left() + 16., row.bottom() - 12., x - 16., 4.);
                ui.painter().rect_filled(track, 2, rgb(49, 59, 74));
                ui.painter().rect_filled(
                    track.with_max_x(track.left() + track.width() * selected.strategy()[i] as f32),
                    2,
                    color,
                );
            }
            readout(ui, row, ("flop price", i), || {
                format!("{title}. {rate}. {range}. Net {net}. {now}.")
            });
        }
        let prior = fit.policy().actions(node.index()).unwrap();
        if let Some(&(seat_id, m)) = prior.last() {
            let who = seat(board.line().game().stacks.len(), seat_id);
            let before = prior[..prior.len() - 1]
                .iter()
                .fold(board.tree().root(), |n, &(s, a)| n.play(s, a).unwrap());
            let line = format!("{who}   ·   {}", name(before, m));
            right(ui, r.right_top() + vec2(0., 10.), &line, 14., MUTED);
            readout(ui, r.with_max_y(r.top() + 36.), "previous", || {
                format!("Last move. {line}.")
            });
        }
        let count = fit.plan().config().batches;
        let workers = fit.plan().workers;
        let work = format!(
            "{workers} training worker{}",
            if workers == 1 { "" } else { "s" }
        );
        label(ui, r.left_bottom() - vec2(0., 18.), &work, 14., MUTED);
        let coverage = match (exact, p.draws) {
            (true, 1) => "Full river".into(),
            (true, n) => format!("All {n} board finishes"),
            (false, n) => format!("{n} pricing draws"),
        };
        let method = format!(
            "{}    ·    {count} batches    ·    {coverage}",
            method::name(fit.plan().config().rule)
        );
        heading(ui, r.left_bottom() - vec2(0., 108.), &method, 15., MINT);
        let note = match board.cards().len() {
            3 if exact => {
                "Flop bets only, then check to showdown. Prices cover all legal deals for these strategies. Earlier play stays fixed. No rake."
            }
            4 if exact => {
                "Turn bets only, then check to showdown. Prices cover all legal deals for these strategies. Earlier play stays fixed. No rake."
            }
            3 => {
                "Earlier play stays fixed. Flop bets only, then check to showdown. No rake. Close prices can switch order on new deals."
            }
            4 => {
                "Earlier play stays fixed. Turn bets only, then check to showdown. No rake. Close prices can switch order on new deals."
            }
            _ if exact => {
                "Only two players were dealt in. River prices cover every legal hand pair at these strategies. Earlier play stays fixed. No rake."
            }
            _ => {
                "Earlier play stays fixed. River bets only. No rake. Close prices can switch order on new deals."
            }
        };
        paragraph(ui, r.with_min_y(r.bottom() - 82.), note, MUTED);
        readout(ui, r.with_min_y(r.bottom() - 130.), "flop rules", || {
            format!("{top} {method}. {note} {work}.")
        });
        next
    }
}
