//! Conditional fits along a public line. Each selected action freezes
//! that seat's likelihoods before any subsequent fit takes place.
//! Changing previous policies changes the game at the chosen decision.

use super::{
    Action, Dealing, Decision, Game, Options, Plan, Position, Profile, Progress, Reach, Rule, Step,
    run,
};
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Refit {
    /// Use only the opening fit to estimate all prior actions.
    Never,
    /// Revisit a step if more than 0.5% used fallback or more than
    /// a quarter of the action weight came from fewer than eight updates.
    Thin,
    /// Fit at each decision before fixing its action.
    Always,
}

impl Refit {
    fn refresh(self, s: Step) -> bool {
        match self {
            Self::Never => false,
            Self::Thin => s.fallback > 0.005 || s.thin > 0.25,
            Self::Always => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schedule {
    pub opening: Options,
    pub refit: Refit,
    pub reply_rule: Rule,
    pub reply_batches: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Stage {
    /// Number of earlier actions held fixed during this fit.
    pub at: usize,
    /// Coverage of this action before the optional fresh fit.
    pub before: Option<Step>,
    pub options: Options,
    pub rows: usize,
    pub accepted: u64,
    pub effective: f64,
}

pub struct Route {
    /// Final conditional fit, starting at the selected public decision.
    pub reply: Profile,
    /// Average strategies that supplied the earlier public moves.
    pub earlier: Vec<Decision>,
    pub stages: Vec<Stage>,
}

impl Schedule {
    /// Train the start and the selected reply, optionally refreshing
    /// intervening decisions. An empty line trains just the reply.
    /// The callback receives the fixed prefix length and batch progress.
    pub fn solve(
        self,
        game: &Game,
        line: &[Action],
        stop: &AtomicBool,
        mut progress: impl FnMut(usize, Progress),
    ) -> Result<Option<Route>, String> {
        let mut pos = Position::new(game)?;
        for &action in line {
            pos = pos.play(pos.actor().ok_or("The hand has ended.")?, action)?;
        }
        if pos.actor().is_none() {
            return Err("Choose a decision before betting ends.".into());
        }
        let mut o = self.opening;
        let last = Options {
            batches: self.reply_batches,
            rule: self.reply_rule,
            ..o
        };
        Plan::new(game, last)?;
        let mut earlier = Vec::with_capacity(line.len());
        let mut stages = Vec::new();
        let mut fixed = Reach::empty(game.stacks.len());
        let mut before = None;
        loop {
            let at = earlier.len();
            let end = at == line.len();
            if end {
                o = Options {
                    start: o.start,
                    ..last
                };
            }
            let Some(p) = run(game, fixed.clone(), o, Dealing::Sequential, stop, |step| {
                progress(at, step)
            })?
            else {
                return Ok(None);
            };
            stages.push(Stage {
                at,
                before: before.take(),
                options: o,
                rows: p.rows(),
                accepted: p.accepted(),
                effective: p.effective(),
            });
            if end {
                return Ok(Some(Route {
                    reply: p,
                    earlier,
                    stages,
                }));
            }
            for i in at..line.len() {
                if stop.load(Ordering::Relaxed) {
                    return Ok(None);
                }
                let d = p.decision(&line[at..i])?;
                let mut candidate = fixed.clone();
                let step = candidate.push(&d, line[i])?;
                if i != at && self.refit.refresh(step) {
                    before = Some(step);
                    break;
                }
                fixed = candidate;
                earlier.push(d);
            }
            o.start = p.next();
            // p drops here. Only the line and its decisions survive.
        }
    }
}
