//! One inspector belongs to one published measurement. Changing a key drops
//! its private receiver, so an old reply cannot populate a new selection.
mod pair;
mod report;
mod view;

use pair::Comparison;

use super::{Action, Revision, Session, Worker, worker::Read};
use eframe::egui::*;
use std::time::Duration;
use wsolver::postflop::inspect::{Next, Position, RiverAction, Step};

enum Load<T> {
    Waiting(Option<Read<T>>),
    Done(Result<T, &'static str>),
}

impl<T> Load<T> {
    fn poll(&mut self, ui: &Ui, issue: impl FnOnce() -> Option<Read<T>>) {
        if let Self::Waiting(ticket) = self {
            if ticket.is_none() {
                *ticket = issue();
            }
            if let Some(answer) = ticket.as_ref().and_then(Read::poll) {
                *self = Self::Done(answer);
            } else {
                ui.ctx().request_repaint_after(Duration::from_millis(16));
            }
        }
    }
}

pub(super) struct Inspector {
    revision: Revision,
    provisional: bool,
    gap: f64,
    line: Vec<Step>,
    // Keep only the selected index when undoing a move, never a range report.
    prior: Vec<Option<usize>>,
    selected: Option<usize>,
    reveal_hand: bool,
    position: Load<Position>,
    prices: Option<Load<Vec<RiverAction>>>,
    basis: Basis,
    comparison: Option<Comparison>,
    unlocked: bool,
    report: Option<view::Report>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Basis {
    Measured,
    Improved,
}

enum Move {
    Highlight(Basis),
    Leave,
    Undo,
    Follow(Step),
    Select(usize),
    Cycle(usize),
    Retry,
    Price,
    ClearPrice,
    Compare(Option<u8>),
    Report(u8),
    Return,
}

impl Inspector {
    pub fn new(session: &Session, revision: Revision) -> Self {
        let tree = session.study.solved.tree();
        let keys = session.line();
        let line: Vec<_> = keys
            .iter()
            .enumerate()
            .map(|(i, key)| {
                // These keys are the decision's own line in this exact tree.
                let node = tree.decision(&keys[..i]).expect("Study prefix");
                Step::Act {
                    player: node.player,
                    action: node.choice(key).expect("Study action").action,
                }
            })
            .collect();
        Self {
            revision,
            provisional: session.study.stopped != wsolver::Stop::Target,
            gap: session.study.gap,
            prior: vec![None; line.len()],
            line,
            selected: None,
            reveal_hand: true,
            position: Load::Waiting(None),
            prices: None,
            basis: Basis::Measured,
            comparison: None,
            unlocked: tree.spot().locks.is_empty(),
            report: None,
        }
    }

    fn poll(&mut self, ui: &Ui, worker: &mut Worker) {
        self.position.poll(ui, || {
            let revision = self.revision.clone();
            let line = self.line.clone();
            worker.read(move |live, cancel| {
                live.inspect(&revision, &line, Default::default(), cancel)
            })
        });
        if let Load::Done(Ok(
            p @ Position {
                next: Next::Decision(d),
                board,
                ..
            },
        )) = &self.position
        {
            let i = *self.selected.get_or_insert_with(|| {
                d.hands()
                    .position(|(h, _)| h.joint_probability > 0.)
                    .unwrap_or(0)
            });
            let Some((hand, _)) = d.hands().nth(i) else {
                return;
            };
            if let Some(report) = &mut self.report {
                if let Some(load) = &mut report.load {
                    load.poll(ui, || {
                        let revision = self.revision.clone();
                        let line = self.line.clone();
                        let cards = report.cards.clone();
                        let key = report::Key::new(p, d);
                        let hand = hand.cards;
                        worker.read(move |live, cancel| {
                            report::read(live, &revision, line, &cards, hand, key, cancel)
                        })
                    });
                }
            } else if let Some(Comparison::Read(second, request)) = &mut self.comparison {
                request.poll(ui, || {
                    let revision = self.revision.clone();
                    let line = self.line.clone();
                    let (player, cards, other) = (d.player, hand.cards, *second);
                    worker.read(move |live, cancel| {
                        pair::read(live, &revision, line, player, cards, other, cancel)
                    })
                });
            } else if let Some(prices) = &mut self.prices {
                prices.poll(ui, || {
                    let revision = self.revision.clone();
                    let line = self.line.clone();
                    let player = d.player;
                    let cards = hand.cards;
                    let street = board.len();
                    worker.read(move |live, cancel| match street {
                        4 => live
                            .price_turn(&revision, &line, player, cards, Default::default(), cancel)
                            .map(|v| v.actions),
                        5 => live
                            .price_river(
                                &revision,
                                &line,
                                player,
                                cards,
                                Default::default(),
                                cancel,
                            )
                            .map(|v| v.actions),
                        _ => Err("Select a turn or river decision"),
                    })
                });
            }
        }
    }

    pub fn draw(&mut self, ui: &mut Ui, worker: &mut Worker) -> Option<Action> {
        self.poll(ui, worker);
        let next = self.show(ui);
        if matches!(self.position, Load::Done(_)) {
            self.reveal_hand = false;
        }
        let next = next?;
        self.reveal_hand = matches!(next, Move::Undo | Move::Follow(_) | Move::Cycle(_));
        // Keep the source selection and any displayed EVs intact during comparison.
        if !matches!(
            next,
            Move::Highlight(_) | Move::Compare(_) | Move::Report(_) | Move::Return
        ) {
            self.prices = None;
            self.comparison = None;
        }
        match next {
            Move::Highlight(basis) => self.basis = basis,
            Move::Leave => return Some(Action::Back),
            Move::Undo => {
                self.line.pop();
                self.selected = self.prior.pop().flatten();
                self.position = Load::Waiting(None);
            }
            Move::Follow(step) => {
                self.prior.push(self.selected.take());
                self.line.push(step);
                self.position = Load::Waiting(None);
            }
            Move::Select(i) | Move::Cycle(i) => self.selected = Some(i),
            Move::Retry => self.position = Load::Waiting(None),
            Move::Price => self.prices = Some(Load::Waiting(None)),
            Move::ClearPrice => {}
            Move::Compare(card) => {
                let focus = if card.is_some() {
                    "change river"
                } else {
                    "Back to line"
                };
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(focus)));
                self.comparison = Some(match card {
                    None => Comparison::Choose,
                    Some(c) => Comparison::Read(c, Load::Waiting(None)),
                });
            }
            Move::Report(card) => {
                self.report = Some(view::Report::new(card));
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Back to line")));
            }
            Move::Return => {
                let focus = if self.report.take().is_some() {
                    view::REPORT
                } else {
                    view::COMPARE
                };
                self.comparison = None;
                self.reveal_hand = true;
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(focus)));
            }
        }
        ui.ctx().request_discard("Changed live inspection");
        None
    }
}
