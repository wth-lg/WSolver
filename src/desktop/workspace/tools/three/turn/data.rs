//! Project only public information from one trained average, one requested step at a time.
use super::{Draft, Settings};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use wsolver::{postflop::update::Schedule, three::*};

pub(super) struct Run {
    pub trained: Trained,
    pub line: Vec<Step>,
    // One small public summary per prefix. Back never needs another solve or read.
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
        draft: Draft,
        settings: Settings,
        stop: &AtomicBool,
        progress: &AtomicU32,
    ) -> Result<Self, String> {
        let (mut spot, _) = draft.setup()?;
        spot.threads = 1;
        let game = Game::new(&spot, stop)?;
        let n = settings.rounds;
        game.training_quote(n)?;
        let schedule = if settings.plus {
            Schedule::DcfrPlus
        } else {
            Schedule::Stock
        };
        let trained = game.train(n, schedule, stop, |done| {
            progress.store(done, Ordering::Relaxed)
        })?;
        let root = Page::read(&trained.profile, &[], stop)?;
        Ok(Self {
            trained,
            line: Vec::new(),
            pages: vec![root],
        })
    }
    pub fn follow(mut self, step: Step, stop: &AtomicBool) -> Result<Self, String> {
        self.line.push(step);
        self.pages
            .push(Page::read(&self.trained.profile, &self.line, stop)?);
        Ok(self)
    }
    pub fn page(&self) -> &Page {
        self.pages.last().unwrap()
    }
    pub fn back(&mut self, len: usize) {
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
        })
    }
}
