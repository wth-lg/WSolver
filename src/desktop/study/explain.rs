//! Inspect live holdings against the opponent's range on this line.
mod check;
mod comparison;
mod odds;
mod response;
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
    primary: EquityJob,
    comparison: Option<comparison::View>,
    check: Option<check::View>,
    response: Option<response::View>,
}

type EquityJob = Job<Odds>;

struct Job<T> {
    cancel: Arc<AtomicBool>,
    rx: Receiver<Result<T, String>>,
    answer: Option<Result<T, String>>,
}

impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl EquityJob {
    fn start(ctx: &Context, study: &Study, index: usize, selected: usize) -> Self {
        let solved = study.solved.clone();
        let board = study.board.clone();
        let cards = study.decisions[index].hands[selected].cards;
        Self::launch(ctx, move |stop| {
            odds::calculate(&solved, index, &board, cards, || {
                stop.load(Ordering::Relaxed)
            })
        })
    }
}

impl<T: Send + 'static> Job<T> {
    fn launch(
        ctx: &Context,
        run: impl FnOnce(&AtomicBool) -> Result<T, String> + Send + 'static,
    ) -> Self {
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let ctx = ctx.clone();
        let (tx, rx) = mpsc::sync_channel(1);
        // Dropping the sender also reports thread startup failure to the view.
        let _ = thread::Builder::new().spawn(move || {
            let answer = run(&stop);
            if tx.send(answer).is_ok() {
                ctx.request_repaint();
            }
        });
        Self {
            cancel,
            rx,
            answer: None,
        }
    }

    fn poll(&mut self, ctx: &Context) {
        if self.answer.is_none() {
            self.answer = match self.rx.try_recv() {
                Ok(v) => Some(v),
                Err(TryRecvError::Disconnected) => {
                    Some(Err("Calculation unavailable. Close and try again.".into()))
                }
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
            self.explanation = Some(Explanation {
                selection: (self.node, self.selected),
                primary: EquityJob::start(ui.ctx(), &self.study, self.node, self.selected),
                comparison: None,
                check: None,
                response: None,
            });
        }
        let Some(view) = &mut self.explanation else {
            return;
        };
        if view.selection != (self.node, self.selected) {
            self.explanation = None;
            return;
        }
        view.primary.poll(ui.ctx());
        let node = &self.study.decisions[self.node];
        let hand = &node.hands[self.selected];
        let modal = Modal::new(Id::unique("explain hand"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(18))
            .backdrop_color(Color32::from_black_alpha(190))
            .show(ui.ctx(), |ui| {
                let (_, r) = ui.allocate_space(vec2(846., 578.));
                if let Some(response) = &mut view.response {
                    return response.show(ui, r, &self.study, hand);
                }
                if let Some(check) = &mut view.check {
                    return check.show(
                        ui,
                        r,
                        &self.study,
                        view.selection,
                        view.primary.answer.is_some(),
                    );
                }
                let bar = r.min;
                let comparing = view.comparison.is_some();
                if button(
                    ui,
                    rect(bar.x, bar.y, 126., 36.),
                    "Explanation",
                    (!comparing).then_some(MINT),
                ) {
                    view.comparison = None;
                }
                if node.hands.len() > 1 {
                    if button(
                        ui,
                        rect(bar.x + 134., bar.y, 146., 36.),
                        "Compare hands",
                        comparing.then_some(MINT),
                    ) && !comparing
                    {
                        view.comparison =
                            Some(comparison::View::new(ui.ctx(), &self.study, view.selection));
                    }
                } else {
                    label(
                        ui,
                        bar + vec2(144., 18.),
                        "One live hand with EVs",
                        14.,
                        MUTED,
                    );
                }
                if button(ui, rect(r.right() - 90., bar.y, 90., 36.), "Close", None) {
                    return true;
                }
                if comparing != view.comparison.is_some() {
                    ui.ctx().request_discard("Switch hand explanation");
                }
                let p = bar + vec2(0., 52.);
                if let Some(other) = &mut view.comparison {
                    other.show(ui, p, &self.study, view.selection, &view.primary);
                    return false;
                }
                let reach = line_reach(node.line_probability);
                ui.painter().text(
                    pos2(r.right() - 108., bar.y + 18.),
                    Align2::RIGHT_CENTER,
                    &reach,
                    fit(ui, &reach, 14., 378.),
                    TEXT,
                );
                for (i, c) in hand.cards.iter().enumerate() {
                    card(ui, rect(p.x + 53. * i as f32, p.y, 46., 66.), *c);
                }
                let street = ["flop", "turn", "river"][self.study.board.len() - 3];
                let title = format!("{} on the {street}", class(hand.cell()));
                heading(ui, p + vec2(120., 17.), title, 25., TEXT);
                let last = node.path.last().map_or("First to act", |(_, s)| s.as_str());
                let line = format!("{}   ·   {last}", node.position);
                label(ui, p + vec2(120., 49.), line, 15., MUTED);
                for (i, c) in self.study.board.iter().enumerate() {
                    card(ui, rect(p.x + 458. + 53. * i as f32, p.y, 46., 66.), *c);
                }
                let river = self.study.board.len() == 5;
                let tools = p.x + 728.;
                if river
                    && check::control(
                        ui,
                        rect(tools, p.y - 1., 118., 31.),
                        "Best response",
                        Some(MINT),
                    )
                {
                    view.response = Some(response::View::start(
                        ui.ctx(),
                        &self.study,
                        self.node,
                        hand.cards,
                    ));
                    ui.ctx().request_discard("Open river response");
                }
                if check::control(
                    ui,
                    if river {
                        rect(tools, p.y + 36., 118., 31.)
                    } else {
                        rect(tools, p.y + 14., 118., 38.)
                    },
                    "Check method",
                    Some(GOLD),
                ) {
                    view.check = Some(check::View::new(&self.study));
                    ui.ctx().request_discard("Compare methods");
                }
                price(ui, rect(p.x, p.y + 88., 410., 182.), &self.study, self.node);
                equity(
                    ui,
                    rect(p.x, p.y + 282., 410., 244.),
                    view.primary.answer.as_ref(),
                );
                choices(
                    ui,
                    rect(p.x + 424., p.y + 88., 422., 438.),
                    &self.study,
                    node,
                    hand,
                );
                false
            });
        if modal.inner || modal.should_close() {
            if let Some(response) = &mut view.response {
                if !response.close_preview() {
                    view.response = None;
                }
            } else if let Some(check) = &view.check {
                if check.cancel() {
                    return;
                }
                view.check = None;
            } else {
                self.explanation = None;
            }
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

pub(super) struct CallPrice {
    pub(super) cost: f32,
    pub(super) share: f64,
    pub(super) ends_betting: bool,
}

pub(super) fn call_price(study: &Study, index: usize) -> Option<CallPrice> {
    let node = &study.decisions[index];
    let column = node.actions.iter().position(|a| a.kind == Kind::Call)?;
    let cost = node.actions[column].amount;
    Some(CallPrice {
        cost,
        share: f64::from(cost) / f64::from(node.pot + cost),
        ends_betting: study.solved.tree().decisions()[index].choices[column].next == Next::Showdown,
    })
}

fn price(ui: &Ui, r: Rect, study: &Study, index: usize) {
    ui.painter().rect_filled(r, 12, WELL);
    let node = &study.decisions[index];
    let native = &study.solved.tree().decisions()[index];
    let p = r.min + vec2(18., 25.);
    amount(ui, p, "Pot now", node.pot);
    let (title, note) = if let Some(call) = call_price(study, index) {
        let cost = call.cost;
        let pot = node.pot + cost;
        amount(ui, p + vec2(130., 0.), "Extra to call", cost);
        amount(ui, p + vec2(260., 0.), "Pot if called", pot);
        let share = percent(call.share);
        if call.ends_betting {
            (
                format!("Break-even share   {share}"),
                format!(
                    "Calling ends betting. You risk {} bb to win {} bb compared with folding. Divide the extra cost by the final pot to get the share you need.",
                    display_chips(cost),
                    display_chips(node.pot)
                ),
            )
        } else {
            (
                format!("Break-even if betting ended   {share}"),
                "Divide the extra cost by the pot after calling. Any later bets change the payoff, so use the model’s EVs to account for future play.".into(),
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
                "Your opponent acts after you check. The model accounts for their possible replies when it estimates the value of checking."
            }
            _ => {
                "Checking deals the next card. Future bets can change your payoff, even if the next card improves your hand."
            }
        };
        ("Checking costs nothing".into(), tip.into())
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
                Some(Err(e)) => e.as_str(),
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
        "Equity counts every win and half of each tie.",
        15.,
        TEXT,
    );
    let range = if odds.hands == 1 {
        "1 possible hand".into()
    } else {
        format!("{} possible hands", odds.hands)
    };
    let text = format!(
        "Your cards leave the opponent {range}. We use their starting weights and play so far, then count every legal showdown with no more bets."
    );
    paragraph(ui, r.shrink(18.).with_min_y(p.y + 122.), text, MUTED);
}

fn delta(x: impl Into<f64>) -> String {
    let x = x.into();
    if x == 0. {
        "0".into()
    } else if x.abs() < 0.00001 || x.abs() >= 1e5 {
        format!("{x:+.3e}")
    } else {
        format!("{x:+.5}")
    }
}

fn target_met(study: &Study) -> bool {
    study.stopped == Stop::Target
        && study.gap <= study.solved.tree().spot().target_exploitability.into()
}

fn choices(ui: &Ui, r: Rect, study: &Study, node: &Decision, hand: &Hand) {
    ui.painter().rect_filled(r, 12, WELL);
    let inner = r.shrink(20.);
    let p = inner.min + vec2(0., 9.);
    heading(ui, p, "How the model plays", 19., TEXT);
    right(ui, pos2(inner.right(), p.y), "No rake", 14., MUTED);
    let met = target_met(study);
    let status = if met {
        "Frequency is this hand’s mix here. EV is net from street start."
    } else {
        "Provisional · Target missed. Practice won’t grade this hand."
    };
    let tip = format!(
        "{status} {}",
        gap_note(!study.solved.tree().spot().locks.is_empty())
    );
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
        |f, ev| (percent(f.into()), delta(ev)),
    );
    let area = inner.with_min_y(p.y + 275.);
    let mut order: Vec<_> = (0..hand.ev.len()).collect();
    order.sort_by(|&a, &b| hand.ev[b].total_cmp(&hand.ev[a]));
    let [best, second, ..] = order[..] else {
        paragraph(ui, area, "Checking is the only action in this model.", TEXT);
        return;
    };
    let name = |i: usize| action(&node.actions[i], i).0;
    let close = order.iter().filter(|&&i| hand.loss(i) <= 0.01).count();
    let title = if close > 1 {
        format!("{close} choices within 0.01 bb of the top EV")
    } else {
        format!("{} has the highest EV", name(best))
    };
    heading(
        ui,
        area.min + vec2(0., 12.),
        title,
        17.,
        if met { MINT } else { GOLD },
    );
    let mut note = if close > 1 {
        "Treat these plays as close. More solving can change their order.".to_string()
    } else {
        "The EV difference estimates how much the lower-paying choice costs on average.".to_string()
    };
    let index = |kind| node.actions.iter().position(|a| a.kind == kind);
    let comparison = if let (Some(i), Some(fold)) = (index(Kind::Call), index(Kind::Fold)) {
        // Folding returns no chips, so its net EV is the negative street contribution.
        if hand.ev[fold] < 0. {
            let paid = display_chips(-hand.ev[fold]);
            note = format!(
                "Both EVs include the {paid} bb you already paid this street. Folding costs nothing more. The difference measures the value of calling from here."
            );
        }
        format!("Call vs fold   {} bb", delta(hand.ev[i] - hand.ev[fold]))
    } else {
        format!(
            "{} vs {}   {} bb",
            name(best),
            name(second),
            delta(hand.loss(second))
        )
    };
    label(ui, area.min + vec2(0., 42.), comparison, 16., TEXT);
    paragraph(ui, area.with_min_y(area.top() + 61.), note, MUTED);
}
