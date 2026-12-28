//! Keep public decisions and the acting seat’s hand prices with their exact prefixes.
use super::{Settings, workers::Plan};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use wsolver::{postflop::update::Schedule, three::*};

pub(super) struct Run {
    pub trained: Arc<Trained>,
    pub workers: usize,
    pub selected: Option<usize>,
    pub line: Vec<Step>,
    // The path bounds the cache. Leaving a branch drops its prices.
    pages: Vec<Page>,
}

pub(super) struct Page {
    pub board: [Card; 4],
    pub river: Option<Card>,
    pub pot: f32,
    pub paid: [f32; 3],
    pub remaining: [f32; 3],
    pub folded: [bool; 3],
    pub probability: f64,
    pub layers: Vec<Layer>,
    pub refund: Option<(usize, f32)>,
    pub next: Play,
    pub hands: Vec<Holding>,
}

pub(super) struct Holding {
    pub cards: [Card; 2],
    pub share: f64,
    pub prices: Option<Prices>,
}

pub(super) enum Play {
    Seat(usize, Vec<Choice>),
    River(Option<Box<[f64; 52]>>),
    End,
}

pub(super) struct Choice {
    pub action: Action,
    pub cost: f32,
    pub frequency: Option<f64>,
    pub short: bool,
}

impl Run {
    pub fn train(
        plan: Plan,
        settings: Settings,
        stop: &AtomicBool,
        progress: &AtomicU32,
    ) -> Result<Self, String> {
        let n = settings.rounds;
        let workers = plan.workers;
        let schedule = if settings.plus {
            Schedule::DcfrPlus
        } else {
            Schedule::Stock
        };
        let trained = plan
            .game
            .train_with_workers(n, schedule, workers, stop, |done| {
                progress.store(done, Ordering::Relaxed)
            })?;
        let root = Page::read(&trained.profile, &[], stop)?;
        Ok(Self {
            trained: Arc::new(trained),
            workers,
            selected: None,
            line: Vec::new(),
            pages: vec![root],
        })
    }
    pub fn follow(mut self, step: Step, stop: &AtomicBool) -> Result<Self, String> {
        self.selected = None;
        self.line.push(step);
        self.pages
            .push(Page::read(&self.trained.profile, &self.line, stop)?);
        Ok(self)
    }
    pub fn page(&self) -> &Page {
        self.pages.last().unwrap()
    }
    pub fn save_prices(&mut self, prices: Prices) {
        let i = self.selected.expect("one hand selected while pricing");
        self.pages.last_mut().unwrap().hands[i].prices = Some(prices);
    }
    pub fn back(&mut self, len: usize) {
        self.selected = None;
        self.line.truncate(len);
        self.pages.truncate(len + 1);
    }
    pub fn river_chance(&self) -> Option<f64> {
        let (i, c) = self.line.iter().enumerate().find_map(|(i, s)| match s {
            Step::River(c) => Some((i, *c)),
            _ => None,
        })?;
        let Play::River(Some(deck)) = &self.pages[i].next else {
            return None;
        };
        Some(deck[c as usize])
    }
}

impl Page {
    fn read(profile: &Profile, line: &[Step], stop: &AtomicBool) -> Result<Self, String> {
        let state = profile.inspect(line, stop)?;
        let mut holdings = Vec::new();
        let next = match &state.next {
            Next::Decision {
                seat,
                actions,
                hands,
            } => {
                let facing = state.street.into_iter().fold(0., f32::max);
                let mut choices = Vec::new();
                for (col, &action) in actions.iter().enumerate() {
                    let cost = state.cost(col).ok_or("Missing action cost")?;
                    let frequency = (state.mass > 0.).then(|| {
                        hands
                            .iter()
                            .map(|h| h.mass / state.mass * h.policy[col])
                            .sum()
                    });
                    choices.push(Choice {
                        action,
                        cost,
                        frequency,
                        short: action.kind == Kind::Call && action.amount < facing,
                    });
                }
                holdings.extend(hands.iter().map(|h| Holding {
                    cards: h.cards,
                    share: if h.mass > 0. { h.mass / state.mass } else { 0. },
                    prices: None,
                }));
                holdings.sort_by(|a, b| b.share.total_cmp(&a.share));
                Play::Seat(*seat, choices)
            }
            Next::River => Play::River(state.rivers.map(Box::new)),
            Next::End => Play::End,
        };
        let refund = state.uncalled();
        let mut layers = state.layers;
        // The top layer includes the unmatched contribution, even on a win by folds.
        if let Some((_, amount)) = refund {
            let last = layers.last_mut().ok_or("Missing pot")?;
            last.amount -= amount;
            if last.amount == 0. {
                layers.pop();
            }
        }
        Ok(Self {
            board: state.board,
            river: state.river,
            pot: state.pot,
            paid: state.paid,
            remaining: state.remaining,
            folded: state.folded,
            probability: state.probability,
            layers,
            refund,
            next,
            hands: holdings,
        })
    }
}
