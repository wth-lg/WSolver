//! A single selected holding against the opponent's range on this line.
mod odds;
use super::*;
use odds::Odds;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
};
use wsolver::{
    Stop,
    navigation::{Kind, Next},
};

pub(super) struct Explanation {
    selection: (usize, usize),
    cancel: Arc<AtomicBool>,
    rx: Receiver<Result<Odds, String>>,
    answer: Option<Result<Odds, String>>,
}

impl Drop for Explanation {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Explanation {
    fn start(ctx: &Context, study: &Study, index: usize, selected: usize) -> Self {
        let solved = study.solved.clone();
        let board = study.board.clone();
        let cards = study.decisions[index].hands[selected].cards;
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let ctx = ctx.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        // Dropping the sender also reports thread startup failure to the view.
        let _ = thread::Builder::new().spawn(move || {
            let answer = odds::calculate(&solved, index, &board, cards, || {
                stop.load(Ordering::Relaxed)
            });
            if tx.send(answer).is_ok() {
                ctx.request_repaint();
            }
        });
        Self {
            selection: (index, selected),
            cancel,
            rx,
            answer: None,
        }
    }

    fn poll(&mut self, ctx: &Context) {
        if self.answer.is_none() {
            self.answer = match self.rx.try_recv() {
                Ok(v) => Some(v),
                Err(TryRecvError::Disconnected) => Some(Err(
                    "Could not calculate equity. Close and try again.".into(),
                )),
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(std::time::Duration::from_millis(100));
                    None
                }
            };
        }
    }
}

impl Session {
    pub(super) fn explain(&mut self, ui: &Ui, note: Rect) {
        let open = rect(note.right() - 116., note.top() + 6., 108., 28.);
        if button(ui, open, "Explain hand", None) {
            self.explanation = Some(Explanation::start(
                ui.ctx(),
                &self.study,
                self.node,
                self.selected,
            ));
        }
        let Some(view) = &mut self.explanation else {
            return;
        };
        if view.selection != (self.node, self.selected) {
            self.explanation = None;
            return;
        }
        view.poll(ui.ctx());
        let node = &self.study.decisions[self.node];
        let hand = &node.hands[self.selected];
        let modal = Modal::new(Id::unique("explain hand"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(18))
            .backdrop_color(Color32::from_black_alpha(190))
            .show(ui.ctx(), |ui| {
                let (_, r) = ui.allocate_space(vec2(846., 526.));
                let p = r.min;
                for (i, c) in hand.cards.iter().enumerate() {
                    card(ui, rect(p.x + 53. * i as f32, p.y, 46., 66.), *c);
                }
                let street = ["Flop", "Turn", "River"][self.study.board.len() - 3];
                heading(ui, p + vec2(120., 17.), "Your decision", 25., TEXT);
                label(
                    ui,
                    p + vec2(120., 49.),
                    format!("{street}   ·   {}", node.position),
                    16.,
                    MUTED,
                );
                for (i, c) in self.study.board.iter().enumerate() {
                    card(ui, rect(p.x + 458. + 53. * i as f32, p.y, 46., 66.), *c);
                }
                price(ui, rect(p.x, p.y + 88., 410., 182.), &self.study, self.node);
                equity(ui, rect(p.x, p.y + 282., 410., 244.), view.answer.as_ref());
                choices(
                    ui,
                    rect(p.x + 424., p.y + 88., 422., 438.),
                    &self.study,
                    node,
                    hand,
                );
                button(
                    ui,
                    rect(r.right() - 90., p.y + 12., 90., 40.),
                    "Close",
                    None,
                )
            });
        if modal.inner || modal.should_close() {
            self.explanation = None;
            ui.ctx().request_discard("Closed explanation");
        }
    }
}

fn percent(f: f64) -> String {
    if f > 0. && f < 0.00001 {
        "<0.001%".into()
    } else if f < 1. && f > 0.99999 {
        ">99.999%".into()
    } else {
        format!("{:.3}%", f * 100.)
    }
}

fn amount(ui: &Ui, p: Pos2, name: &str, amount: f32) {
    label(ui, p, name, 14., MUTED);
    let text = format!("{} bb", display_chips(amount));
    ui.painter().text(
        p + vec2(0., 30.),
        Align2::LEFT_CENTER,
        &text,
        fit(ui, &text, 21., 117.),
        TEXT,
    );
}

fn price(ui: &Ui, r: Rect, study: &Study, index: usize) {
    ui.painter().rect_filled(r, 12, WELL);
    let node = &study.decisions[index];
    let native = &study.solved.tree().decisions()[index];
    let p = r.min + vec2(18., 25.);
    amount(ui, p, "Pot now", node.pot);
    let (title, note) = if let Some(i) = node.actions.iter().position(|a| a.kind == Kind::Call) {
        let cost = node.actions[i].amount;
        let pot = node.pot + cost;
        amount(ui, p + vec2(130., 0.), "Extra to call", cost);
        amount(ui, p + vec2(260., 0.), "If called", pot);
        let share = percent(f64::from(cost) / f64::from(pot));
        if native.choices[i].next == Next::Showdown {
            (
                format!("Break-even share   {share}"),
                "Calling ends betting. With no rake, divide the extra cost by the final pot. You can lose often and still cover that price.",
            )
        } else {
            (
                format!("If betting ended here   {share}"),
                "That’s the call price divided by the pot after calling. More bets can follow, so showdown equity alone can’t price this call.",
            )
        }
    } else {
        amount(ui, p + vec2(130., 0.), "To check", 0.);
        amount(ui, p + vec2(260., 0.), "Behind", node.behind);
        let check = native
            .choices
            .iter()
            .find(|c| c.action.kind == Kind::Check)
            .unwrap();
        let tip = match check.next {
            Next::Showdown => {
                "Checking ends betting. With no rake, your showdown share of this pot gives the value of checking."
            }
            Next::Decision(_) => {
                "Your opponent can still bet after a check. The model weighs those replies when it estimates the value of checking."
            }
            _ => {
                "Checking deals the next card. Future bets can change your payoff, even if the next card improves your hand."
            }
        };
        ("Checking costs nothing".into(), tip)
    };
    heading(ui, p + vec2(0., 70.), title, 19., MINT);
    paragraph(ui, r.shrink(18.).with_min_y(p.y + 90.), note, TEXT);
}

fn equity(ui: &Ui, r: Rect, answer: Option<&Result<Odds, String>>) {
    ui.painter().rect_filled(r, 12, WELL);
    let p = r.min + vec2(18., 28.);
    heading(ui, p, "Showdown equity", 19., TEXT);
    let odds = match answer {
        Some(Ok(value)) => value,
        other => {
            let msg = match other {
                Some(Err(message)) => message.as_str(),
                _ => "Counting legal outcomes…",
            };
            paragraph(ui, r.shrink(18.).with_min_y(p.y + 28.), msg, MUTED);
            return;
        }
    };
    let o = odds.outcome;
    let share = percent(o.equity());
    ui.painter().text(
        pos2(r.right() - 18., p.y),
        Align2::RIGHT_CENTER,
        share,
        bold(23.),
        MINT,
    );
    let bar = rect(p.x, p.y + 30., r.width() - 36., 12.);
    let mut x = bar.left();
    for (i, (name, f, color)) in [
        ("Win", o.win, MINT),
        ("Tie", o.tie, GOLD),
        ("Lose", o.loss, CORAL),
    ]
    .into_iter()
    .enumerate()
    {
        let end = x + f as f32 * bar.width();
        ui.painter()
            .rect_filled(bar.with_min_x(x).with_max_x(end), 2, color);
        x = end;
        heading(
            ui,
            p + vec2(126. * i as f32, 65.),
            format!("{name}  {}", percent(f)),
            14.,
            color,
        );
    }
    label(
        ui,
        p + vec2(0., 99.),
        "A win earns the pot. A tie earns half.",
        15.,
        TEXT,
    );
    let range = if odds.hands == 1 {
        "1 possible hand".into()
    } else {
        format!("{} possible hands", odds.hands)
    };
    let text = format!(
        "With no more bets, we count every legal runout. Your cards leave the opponent {range}, weighted by the starting range and actions so far."
    );
    paragraph(ui, r.shrink(18.).with_min_y(p.y + 122.), text, MUTED);
}

fn delta(x: f32) -> String {
    if x == 0. {
        "0".into()
    } else if x.abs() < 0.00001 || x.abs() >= 1e5 {
        format!("{x:+.3e}")
    } else {
        format!("{x:+.5}")
    }
}

fn choices(ui: &Ui, r: Rect, study: &Study, node: &Decision, hand: &Hand) {
    ui.painter().rect_filled(r, 12, WELL);
    let inner = r.shrink(20.);
    let p = inner.min + vec2(0., 9.);
    heading(ui, p, "How the model plays", 19., TEXT);
    let met = study.stopped == Stop::Target
        && study.gap <= study.solved.tree().spot().target_exploitability.into();
    let tip = if met {
        "Frequency shows how often the model takes each action with your cards. EV is the average net payoff from the start of this street."
    } else {
        "Provisional · Target missed. Practice won’t grade this decision. Frequencies and net EVs from street start can change with more solving."
    };
    paragraph(
        ui,
        inner.with_min_y(p.y + 21.),
        tip,
        if met { MUTED } else { GOLD },
    );
    action_table(
        ui,
        inner.with_min_y(p.y + 86.).with_max_y(p.y + 266.),
        node,
        hand,
    );
    let best = hand.ev.iter().position(|&v| v == hand.best_ev()).unwrap();
    let close = hand
        .ev
        .iter()
        .filter(|&&v| hand.best_ev() - v <= 0.01)
        .count();
    let name = action(&node.actions[best], best).0;
    let (title, detail) = if node.actions.len() == 1 {
        (
            "Only one action".into(),
            "There’s no other play to compare in this model.",
        )
    } else if close > 1 {
        (
            format!("{close} choices within 0.01 bb of the top EV"),
            "Treat those plays as close. Tiny differences can change with more solving.",
        )
    } else {
        (
            format!("{name} has the highest EV"),
            "Compare the payoffs to see what giving up the higher EV costs on average.",
        )
    };
    let area = inner.with_min_y(p.y + 275.);
    heading(ui, area.min + vec2(0., 12.), title, 17., MINT);
    if let Some(i) = node.actions.iter().position(|a| a.kind == Kind::Call) {
        let fold = node
            .actions
            .iter()
            .position(|a| a.kind == Kind::Fold)
            .unwrap();
        let change = delta(hand.ev[i] - hand.ev[fold]);
        label(
            ui,
            area.min + vec2(0., 42.),
            format!("Call vs fold   {change} bb"),
            16.,
            TEXT,
        );
        let paid = display_chips(-hand.ev[fold]);
        let text = if hand.ev[fold] < 0. {
            format!(
                "You already put in {paid} bb this street. Folding gives up those chips. {detail}"
            )
        } else {
            detail.to_string()
        };
        paragraph(ui, area.with_min_y(area.top() + 61.), text, MUTED);
    } else {
        paragraph(ui, area.with_min_y(area.top() + 35.), detail, MUTED);
    }
}
