//! One inspector belongs to one published measurement. Changing a key drops
//! its private receiver, so an old reply cannot populate a new selection.
mod view;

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
        if let Load::Done(Ok(Position {
            next: Next::Decision(d),
            board,
            ..
        })) = &self.position
        {
            let i = *self.selected.get_or_insert_with(|| {
                d.hands()
                    .position(|(h, _)| h.joint_probability > 0.)
                    .unwrap_or(0)
            });
            if let Some(prices) = &mut self.prices
                && let Some((hand, _)) = d.hands().nth(i)
            {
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
        // Highlighting a column never changes the selection or issues a read.
        if !matches!(next, Move::Highlight(_)) {
            self.prices = None;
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
        }
        ui.ctx().request_discard("Changed live inspection");
        None
    }
}
