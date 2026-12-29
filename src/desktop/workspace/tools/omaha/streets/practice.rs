//! One reached decision, separate from the hand selected in the explorer.
use super::{
    super::report::pct,
    view::{self, SEAT, Values, shortcut},
    *,
};
use chop_solver::cards::Card;
use std::hash::{BuildHasher, RandomState};
use wsolver::{
    equity::omaha::{
        Selection, best_five,
        postflop::navigation::{Holding, Position, Step},
    },
    pot_limit::Action,
};

struct Row {
    cards: [Card; 4],
    share: f64,
    mix: Vec<f64>,
    ev: Option<Vec<f64>>,
}

struct Answer {
    picked: usize,
    five: Option<Selection>,
}

// Keep only the actor's rows at this decision. Redrawing never traverses the runouts.
pub(super) struct Practice {
    board: Vec<Card>,
    line: String,
    seat: usize,
    behind: [u32; 2],
    paid: [u32; 2],
    pot: u32,
    reach: f64,
    price: String,
    moves: Vec<String>,
    rows: Vec<Row>,
    group: Vec<usize>,
    prizes: bool,
    hand: usize,
    answer: Option<Answer>,
    changed: u64,
    last_frame: u64,
}

fn sample(rows: &[Row], pool: impl Iterator<Item = usize> + Clone, unit: f64) -> usize {
    let mut point = unit * pool.clone().map(|i| rows[i].share).sum::<f64>();
    let mut last = 0;
    for i in pool {
        last = i;
        if point < rows[i].share {
            return i;
        }
        point -= rows[i].share;
    }
    last // rounding at the end of the last positive interval
}

pub(super) fn unit() -> f64 {
    let bits = RandomState::new().hash_one(()) >> 11;
    bits as f64 / (1_u64 << 53) as f64
}

pub(super) fn ready(ui: &Ui, changed: u64) -> bool {
    ui.ctx().cumulative_frame_nr() != changed && !repeated(ui)
}

pub(super) fn repeated(ui: &Ui) -> bool {
    // Held Enter/Space can activate egui's newly focused button on the next frame.
    ui.input(|i| {
        i.events.iter().any(|e| {
            matches!(
                e,
                Event::Key {
                    key: Key::Enter | Key::Space,
                    repeat: true,
                    pressed: true,
                    ..
                }
            )
        })
    })
}

pub(super) fn stacks(ui: &Ui, r: Rect, y: f32, pot: u32, behind: [u32; 2], paid: [u32; 2]) {
    let names = ["Pot", "OOP behind", "IP behind"];
    let amounts = [pot, behind[0], behind[1]];
    for (i, (name, n)) in names.into_iter().zip(amounts).enumerate() {
        let p = pos2(r.left() + i as f32 * r.width() / 3., y);
        label(ui, p, name, 14., MUTED);
        heading(
            ui,
            p + vec2(0., 26.),
            n,
            21.,
            if i == 0 { GOLD } else { TEXT },
        );
        if i > 0 {
            label(
                ui,
                p + vec2(0., 49.),
                format!("{} paid", paid[i - 1]),
                14.,
                MUTED,
            );
        }
    }
}

pub(super) fn number(ui: &Ui, index: usize) -> bool {
    [Key::Num1, Key::Num2, Key::Num3, Key::Num4]
        .get(index)
        .is_some_and(|&key| shortcut(ui, key))
}

pub(super) fn choices(
    ui: &Ui,
    r: Rect,
    moves: &[String],
    changed: u64,
    ready: bool,
) -> Option<usize> {
    let top = (r.height() * 0.37).min(220.);
    let stride = ((r.height() - top - 56.) / moves.len() as f32).min(102.);
    for (i, name) in moves.iter().enumerate() {
        let b = rect(
            r.left() + 36.,
            r.top() + top + i as f32 * stride,
            r.width() - 36.,
            stride - 12.,
        );
        heading(ui, pos2(r.left() + 4., b.center().y), i + 1, 16., MUTED);
        let response = button_response(ui, b, name, None);
        response
            .widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{}. {name}", i + 1)));
        if i == 0 && ui.ctx().cumulative_frame_nr() == changed {
            response.request_focus();
        }
        if ready && (response.clicked() || number(ui, i)) {
            return Some(i);
        }
    }
    None
}

pub(super) fn price<T>(
    seat: usize,
    actions: &[(Action, T)],
    bets: [u32; 2],
    behind: [u32; 2],
    pot: u32,
) -> String {
    let Some(cost) = actions.iter().find_map(|&(a, _)| match a {
        Action::Call(n) => Some(n),
        _ => None,
    }) else {
        return "No bet to match. You can check for free".into();
    };
    let refund = bets[1 - seat] - bets[seat] - cost;
    let pot = pot + cost - refund;
    let mut raises = actions.iter().filter_map(|&(action, _)| match action {
        Action::RaiseTo(total) => Some(total),
        _ => None,
    });
    if refund > 0 {
        format!(
            "Call {cost} more  ·  {refund} returned to {}  ·  {pot} contested",
            SEAT[1 - seat]
        )
    } else if let Some(total) = raises.next() {
        if let Some(other) = raises.next() {
            return format!("Call {cost} more  ·  Raise to {total} or {other} total");
        }
        let extra = total - bets[seat];
        let kind = if extra - cost == pot {
            "Pot raise"
        } else {
            "Raise"
        };
        format!("Call {cost} more  ·  {kind} to {total} total ({extra} now)")
    } else if behind[1 - seat] == 0 {
        format!("Facing all-in  ·  Call {cost} more  ·  Pot after call {pot}")
    } else {
        format!("Call {cost} more  ·  {pot} chips in the pot after calling")
    }
}

impl Practice {
    pub(super) fn start<M: Values, N>(
        ui: &Ui,
        line: &[Step],
        seat: usize,
        actions: &[(Action, f64)],
        hands: &[Holding<'_, M>],
        pos: &Position<'_, N>,
    ) -> Option<Box<Self>> {
        let mut game = Self::prepare(line, seat, actions, hands, pos)?;
        game.draw(ui);
        Some(game)
    }

    pub(super) fn prepare<M: Values, N>(
        line: &[Step],
        seat: usize,
        actions: &[(Action, f64)],
        hands: &[Holding<'_, M>],
        pos: &Position<'_, N>,
    ) -> Option<Box<Self>> {
        if actions.len() < 2 {
            return None;
        }
        // The breakdown traverses the same holdings in source order and skips zero share.
        let rows: Vec<_> = hands
            .iter()
            .filter(|h| h.share > 0.)
            .map(|h| Row {
                cards: h.combo.cards,
                share: h.share,
                mix: h.policy.to_vec(),
                ev: h
                    .metrics
                    .values()
                    .filter(|v| v.len() == actions.len() && v.iter().all(|n| n.is_finite()))
                    .map(<[f64]>::to_vec),
            })
            .collect();
        if rows.is_empty() || pos.reach <= 0. {
            return None;
        }
        Some(Box::new(Self {
            group: Vec::new(),
            prizes: M::PRIZES,
            board: pos.board.to_vec(),
            line: view::line_text(line),
            seat,
            behind: pos.behind,
            paid: pos.committed,
            pot: pos.pot,
            reach: pos.reach,
            price: price(seat, actions, pos.bets, pos.behind, pos.pot),
            moves: actions
                .iter()
                .map(|&(a, _)| view::move_name(a, seat, pos))
                .collect(),
            rows,
            hand: 0,
            answer: None,
            changed: 0,
            last_frame: 0,
        }))
    }

    pub(super) fn values(&self, i: usize, cards: [Card; 4]) -> Option<&[f64]> {
        let row = self.rows.get(i)?;
        if row.cards != cards {
            return None;
        }
        row.ev.as_deref()
    }

    pub(super) fn start_group(&mut self, ui: &Ui, members: &[usize]) {
        self.group.clear();
        self.group.extend_from_slice(members);
        self.draw(ui);
    }

    pub(super) fn in_group(&self) -> bool {
        !self.group.is_empty()
    }

    pub(super) fn leave_group(&mut self) {
        self.group.clear();
        self.answer = None;
    }

    fn draw(&mut self, ui: &Ui) {
        self.hand = if self.in_group() {
            sample(&self.rows, self.group.iter().copied(), unit())
        } else {
            sample(&self.rows, 0..self.rows.len(), unit())
        };
        self.last_frame = ui.ctx().cumulative_frame_nr();
        self.answer = None;
        self.changed = ui.ctx().cumulative_frame_nr();
    }

    pub(super) fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32, stats: &Measurement) -> bool {
        let frame = ui.ctx().cumulative_frame_nr();
        // Leaving Tools or changing tabs ends this drill. A discarded pass is still the same frame.
        if frame > self.last_frame + 1 || shortcut(ui, Key::Escape) {
            return false;
        }
        self.last_frame = frame;
        let ui = &ui.new_child(
            UiBuilder::new()
                .id_salt(("Omaha practice", self.changed))
                .max_rect(body),
        );
        let prizes = self.prizes;
        let left = body.with_max_x(body.left() + body.width() * 0.44);
        let right_pane = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right_pane);
        let row = &self.rows[self.hand];
        self.context(ui, left.shrink(20.), row, prizes);
        let r = right_pane.shrink(20.);
        let at = |y| r.min + vec2(0., y);
        let title = if self.answer.is_some() {
            "Compare moves"
        } else {
            "Your move"
        };
        heading(ui, at(17.), title, 23., TEXT);
        let back = rect(r.right() - 151., r.top(), 151., 34.);
        right(ui, back.left_center() - vec2(10., 0.), "Esc", 14., MUTED);
        let ready = ready(ui, self.changed);
        let exit = if self.in_group() {
            "Back to group"
        } else {
            "Back to explorer"
        };
        if button(ui, back, exit, None) && ready {
            return false;
        }
        heading(ui, at(66.), &self.price, 16., GOLD);
        let info = if self.answer.is_some() {
            "Mix shows how often a move is played. Loss is the gap to the best EV."
        } else if prizes {
            "Bets in chips  ·  Prizes 60 / 40 / 0  ·  Third stack 20"
        } else {
            "Bets and stacks in chips  ·  No rake"
        };
        label(ui, at(92.), info, 14., MUTED);
        readout(ui, r.with_max_y(at(106.).y), "prompt", || {
            format!("{title}. {}. {info}", self.price)
        });
        if let Some(answer) = &self.answer {
            self.feedback(ui, r, row, answer.picked, stats, prizes);
            let label = if self.group.len() == 1 {
                "Repeat hand"
            } else {
                "Draw again"
            };
            let again = button_response(
                ui,
                rect(r.right() - 153., r.bottom() - 40., 153., 40.),
                label,
                Some(MINT),
            );
            again.widget_info(|| WidgetInfo::labeled(Role::Button, true, label));
            if frame == self.changed {
                again.request_focus();
            }
            if ready && (again.clicked() || shortcut(ui, Key::N)) {
                self.draw(ui);
                ui.ctx().request_discard("Draw another Omaha hand");
            }
        } else {
            // Keep every choice below the launch button, even on a double click.
            let guide = format!(
                "Click or press 1–{} to choose. Practice stays out of History.",
                self.moves.len()
            );
            label(ui, at(138.), &guide, 14., TEXT);
            readout(
                ui,
                rect(r.left(), at(121.).y, r.width(), 34.),
                "keys",
                || guide.clone(),
            );

            if let Some(i) = choices(ui, r, &self.moves, self.changed, ready) {
                self.answer = Some(Answer {
                    picked: i,
                    five: best_five(&self.board, row.cards).ok(),
                });
                self.changed = frame;
                ui.ctx().request_discard("Review Omaha choice");
            }
            let draw = match self.group.len() {
                0 => "Hands are drawn by how often they reach this decision.".to_owned(),
                1 => "This group has one hand. You can repeat it after answering.".to_owned(),
                n => format!("Drawn from {n} hands in this group, weighted by reach."),
            };
            label(ui, r.left_bottom() - vec2(0., 20.), &draw, 14., MUTED);
            readout(ui, r.with_min_y(r.bottom() - 40.), "draw", || draw.clone());
        }
        true
    }

    fn context(&self, ui: &Ui, r: Rect, row: &Row, prizes: bool) {
        let mode = if prizes { "Prize ICM" } else { "Chips" };
        let street = match self.board.len() {
            3 => "Flop",
            4 => "Turn",
            _ => "River",
        };
        let who = if self.seat == 0 {
            "OOP · out of position"
        } else {
            "IP · in position"
        };
        let at = |y| r.min + vec2(0., y);
        heading(ui, at(17.), "Omaha practice", 22., MINT);
        right(
            ui,
            pos2(r.right(), at(17.).y),
            format!("{street}  ·  {mode}"),
            15.,
            TEXT,
        );
        let width = ((r.height() - 327.) / 2.72)
            .min((r.width() - 28.) / 5.)
            .min(96.);
        let stride = width * 1.36 + 53.;
        let five = self.answer.as_ref().and_then(|a| a.five.as_ref());
        let strip = |y, title: &str, hand: &[Card], used: &[Card]| {
            label(ui, at(y), title, 15., MUTED);
            cards(ui, at(y + 17.), width, hand, used);
        };
        strip(61., "Board", &self.board, five.map_or(&[], |f| &f.board));
        let title = format!("Your hand   ·   {who}");
        strip(
            61. + stride,
            &title,
            &row.cards,
            five.map_or(&[], |f| &f.hole),
        );
        let y = at(50. + 2. * stride).y;
        stacks(ui, r, y, self.pot, self.behind, self.paid);
        let line = if self.line.is_empty() {
            "First action of the street"
        } else {
            &self.line
        };
        paragraph(
            ui,
            r.with_min_y(y + 69.).with_max_y(r.bottom() - 42.),
            line,
            TEXT,
        );
        let rule = if five.is_some() {
            "Best five now  ·  2 from your hand, 3 from the board"
        } else {
            "Use exactly 2 of your cards and 3 from the board."
        };
        label(ui, r.left_bottom() - vec2(0., 17.), rule, 15., MINT);
        readout(ui, r, "context", || {
            let selection = five.map_or_else(String::new, |f| {
                format!(". {} with {}.", card_names(&f.hole), card_names(&f.board))
            });
            format!(
                "Omaha practice. {street}. {mode}. Board: {}. Your hand, {who}: {}. Pot {} chips. OOP paid {} with {} left. IP paid {} with {} left. {line}. {rule}{selection}",
                card_names(&self.board),
                card_names(&row.cards),
                self.pot,
                self.paid[0],
                self.behind[0],
                self.paid[1],
                self.behind[1]
            )
        });
    }

    fn feedback(
        &self,
        ui: &Ui,
        r: Rect,
        row: &Row,
        picked: usize,
        stats: &Measurement,
        prizes: bool,
    ) {
        Self::comparison(
            ui,
            r,
            &self.moves,
            &row.mix,
            row.ev.as_deref(),
            picked,
            prizes,
        );
        let y = r.bottom() - 112.;
        let status = format!(
            "Whole game  ·  {}  ·  {} rounds",
            stats.status, stats.rounds
        );
        heading(ui, pos2(r.left(), y), &status, 14., stats.color);
        label(ui, pos2(r.left(), y + 23.), &stats.score, 14., MUTED);
        let shares = format!(
            "Line reach {}  ·  Hand share of full range {}",
            pct(self.reach),
            pct(row.share)
        );
        label(ui, pos2(r.left(), y + 46.), &shares, 14., MUTED);
        let hint = if self.group.len() == 1 {
            "N  ·  Try this hand again"
        } else if prizes {
            "N  ·  Same decision, new draw"
        } else {
            "N · Draw again    A small gap can hide rare errors."
        };
        label(ui, r.left_bottom() - vec2(0., 20.), hint, 14., MUTED);
        readout(ui, r.with_min_y(y - 12.), "result", || {
            format!("{status}. {}. {shares}. {hint}", stats.score)
        });
    }

    pub(super) fn comparison(
        ui: &Ui,
        r: Rect,
        moves: &[String],
        mix: &[f64],
        ev: Option<&[f64]>,
        picked: usize,
        prizes: bool,
    ) {
        let top = ev.and_then(|values| values.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)));
        let best = top.map(|(_, &value)| value);
        let tied = ev
            .zip(best)
            .is_some_and(|(values, b)| values.iter().filter(|&&v| v == b).count() > 1);
        let unit = if prizes { "prize units" } else { "chips" };
        let at = |y| r.min + vec2(0., y);
        let col = |k: f32, y: f32| pos2(r.left() + r.width() * k, r.top() + y);
        let ev_label = if prizes { "Prize change" } else { "Net chips" };
        label(ui, at(135.), "Action", 14., MUTED);
        for (x, s) in [(0.54, "Hand mix"), (0.77, ev_label), (0.98, "EV loss")] {
            right(ui, col(x, 135.), s, 14., MUTED);
        }
        let step = ((r.height() - 345.) / moves.len().max(3) as f32).min(73.);
        for (i, name) in moves.iter().enumerate() {
            let y = 154. + (i as f32 + 0.5) * step;
            let area = rect(
                r.left() - 6.,
                at(y).y - step * 0.5 + 1.,
                r.width() + 12.,
                step - 2.,
            );
            let value = ev.map(|v| v[i]);
            let high = best.is_some() && value == best;
            let tags = match (i == picked, high) {
                (true, true) if tied => "Your choice  ·  Tied for best",
                (false, true) if tied => "Tied for best",
                (true, true) => "Your choice  ·  Highest EV",
                (true, false) => "Your choice",
                (false, true) => "Highest EV",
                _ => "",
            };
            if i == picked {
                ui.painter().rect_filled(area, 8, rgb(23, 57, 61));
                outline(ui, area, 8, MINT);
            }
            let mix = pct(mix[i]);
            let ev = value.map_or_else(|| "—".into(), |v| decimal(v, 5));
            let loss = best
                .zip(value)
                .map_or_else(|| "—".into(), |(b, v)| decimal(b - v, 5));
            heading(
                ui,
                at(y - if tags.is_empty() { 0. } else { 9. }),
                name,
                15.,
                TEXT,
            );
            if !tags.is_empty() {
                label(ui, at(y + 11.), tags, 13., MINT);
            }
            right(ui, col(0.54, y), &mix, 15., TEXT);
            right(ui, col(0.77, y), &ev, 15., TEXT);
            right(ui, col(0.98, y), &loss, 15., if high { MINT } else { TEXT });
            readout(ui, area, ("action", i), || {
                let gap = if tags.is_empty() { "" } else { " " };
                format!(
                    "{name}{gap}{tags}. Hand mix {mix}. {ev_label} {ev}. EV loss {loss} {unit}."
                )
            });
        }
        let tiny = ev
            .zip(best)
            .is_some_and(|(v, b)| v[picked] < b && b - v[picked] < 0.00001);
        // Translate the selected probability into a natural frequency only
        // when rounding to a hundred still represents both alternatives.
        let times = (mix[picked] * 100.).round() as usize;
        let mixed = ev.is_some() && !tiny && !tied && (1..100).contains(&times);
        let message = match (ev, top) {
            _ if tiny => format!("Your move trails by less than 0.00001 {unit}."),
            (Some(v), Some((_, &b))) if tied && v[picked] == b => {
                if moves.len() == 2 {
                    "Both moves have the same expected value.".into()
                } else {
                    "Your move ties for the highest expected value.".into()
                }
            }
            (Some(v), Some((_, &b))) if v[picked] == b => {
                format!("Highest measured EV for these cards  ·  {}", moves[picked])
            }
            (Some(v), Some((_, &b))) if tied => format!(
                "A top move earns {} {unit} more on average.",
                decimal(b - v[picked], 5)
            ),
            (Some(v), Some((top, &b))) if mixed => {
                format!(
                    "{} leads by {} {unit} in this solve.",
                    moves[top],
                    decimal(b - v[picked], 5)
                )
            }
            (Some(v), Some((top, &b))) => {
                format!(
                    "{} {unit} more on average with {}.",
                    decimal(b - v[picked], 5),
                    moves[top]
                )
            }
            _ => "Action values unavailable. No loss comparison.".into(),
        };
        let frequency;
        let basis = if mixed {
            let count = if times == 1 {
                "once".to_owned()
            } else {
                format!("{times} times")
            };
            frequency =
                format!("Your move appears about {count} in 100. More rounds can shift EVs.");
            &frequency
        } else if tiny {
            "Values are rounded. Such a small lead can change with more rounds."
        } else if tied {
            "Hand mix shows how often the strategy chooses each move."
        } else if prizes {
            "ICM estimates prize units gained or lost since the hand began."
        } else {
            "Net chips are averages with earlier bets and later strategy included."
        };
        let y = 164. + moves.len() as f32 * step;
        heading(ui, at(y + 13.), &message, 15., TEXT);
        label(ui, at(y + 37.), basis, 14., MUTED);
        readout(
            ui,
            r.with_min_y(at(y).y).with_max_y(at(y + 48.).y),
            "comparison",
            || format!("{message} {basis}"),
        );
    }
}
