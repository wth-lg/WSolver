//! A priced heads-up river decision, detached from its solver and history.
//! Give the blind renderer only [Question]. Keep the record and its
//! encoded bytes private. All chip amounts and net EVs are in big blinds.
mod codec;
pub mod drill;
pub use drill::Drill;
mod validate;

use super::Grade;
use crate::{
    Stop,
    navigation::{Action, Kind},
};
use chop_solver::cards::Card;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Seat {
    Oop,
    Ip,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub actor: Seat,
    #[serde(with = "codec::Move")]
    pub action: Action,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
/// Practice solver. Every variant except Native names a Compact schedule.
pub enum Method {
    Native,
    Stock,
    Hs15,
    Hs30,
    CfrPlus,
    DcfrPlus,
    Dcfr,
    PcfrPlus,
    PdcfrPlus,
    Half,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Price {
    /// Street total, except for the display call passed to [Retry::practice].
    #[serde(with = "codec::Move")]
    pub action: Action,
    pub ev: f32,
    pub frequency: f32,
}

/// Project one complete graded row in model order. Use the actual stop
/// reason and measurements. A missing grade or column cannot be substituted.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    pub actor: Seat,
    pub hand: [Card; 2],
    pub board: [Card; 5],
    pub prices: Vec<Price>,
    pub original: usize,
    #[serde(with = "codec::exact")]
    pub gap_pct: f64,
    #[serde(with = "codec::exact")]
    pub target_pct: f64,
    #[serde(with = "codec::Reason")]
    pub stopped: Stop,
    pub locked: bool,
    pub rake_bb: f64,
}

/// Review's cash amounts before conversion to solver precision.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Observed {
    pub actor: Seat,
    #[serde(with = "codec::Verb")]
    pub kind: Kind,
    #[serde(with = "codec::exact")]
    pub to_bb: f64,
    #[serde(with = "codec::exact")]
    pub amount_bb: f64,
    #[serde(with = "codec::exact")]
    pub to_call_bb: f64,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Review {
    pub blind_cents: i64,
    #[serde(with = "codec::exact")]
    pub start_pot: f64,
    #[serde(with = "codec::exact")]
    pub stack: f64,
    #[serde(with = "codec::exact")]
    pub pot_before: f64,
    pub line: Vec<Observed>,
    pub observed: Observed,
    pub hero_reach: f32,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
enum Source {
    Practice {
        start_pot: f32,
        stack: f32,
        line: Vec<Step>,
        method: Method,
        #[serde(with = "codec::exact")]
        line_probability: f64,
    },
    Review(Review),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    decision: Decision,
    source: Source,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Deal {
    actor: Seat,
    hand: [Card; 2],
    board: [Card; 5],
    start_pot: f32,
    stack: f32,
    line: Vec<Step>,
}

/// Only public action history and the acting hand. Seat order is OOP, IP.
#[derive(Debug, PartialEq)]
pub struct Question {
    pub actor: Seat,
    pub hand: [Card; 2],
    pub board: [Card; 5],
    pub line: Vec<Step>,
    pub start_pot: f32,
    pub stack: f32,
    pub pot: f32,
    pub behind: [f32; 2],
    pub paid: [f32; 2],
    /// Additional amount to call.
    pub price: f32,
    /// Canonical street totals, including a call. Use [Self::cost] for new chips.
    pub choices: Vec<Action>,
}

impl Question {
    pub fn cost(&self, column: usize) -> Option<f32> {
        self.choices
            .get(column)
            .map(|a| a.amount - self.paid[self.actor as usize])
    }
}

#[derive(Debug, PartialEq)]
pub enum Comparison {
    Different,
    Duplicate,
    /// Same prompt with a different menu, order, frequency or EV.
    /// [Drill::compare] also checks the retained model and quality.
    ChangedPrices,
}

#[derive(Debug, PartialEq)]
pub enum Origin {
    Practice {
        method: Method,
        line_probability: f64,
    },
    /// Review uses Native. Hero reach includes the starting hand weight.
    Review { hero_reach: f32 },
}

pub struct Feedback<'a> {
    pub original_column: usize,
    pub original: Grade,
    pub selected: Grade,
    pub prices: &'a [Price],
    pub gap_pct: f64,
    pub target_pct: f64,
    pub origin: Origin,
}

pub struct Retry {
    record: Record,
    question: Question,
}

impl Retry {
    /// Practice history stores a call as new chips and every other move
    /// as a street total. Use the original answer, including its hand mix.
    /// Line probability is the public reach, including both players' actions.
    pub fn practice(
        mut decision: Decision,
        start_pot: f32,
        stack: f32,
        line: Vec<Step>,
        method: Method,
        line_probability: f64,
    ) -> Result<Self, &'static str> {
        // Recover the total from the opposing bet. Adding the delta back
        // can round to a different f32. Decode sees only canonical totals.
        if let Some(price) = decision.prices.get_mut(1)
            && price.action.kind == Kind::Call
        {
            let [prior @ .., last] = line.as_slice() else {
                return Err("A call needs an opposing wager.");
            };
            let own = prior.last().map_or(0., |s| s.action.amount);
            if price.action.amount != last.action.amount - own {
                return Err("The saved call cost does not match the bet.");
            }
            price.action.amount = last.action.amount;
        }
        Self::admit(Record {
            decision,
            source: Source::Practice {
                start_pot,
                stack,
                line,
                method,
                line_probability,
            },
        })
    }

    /// Match Review's recorded payment against its exact priced column.
    pub fn review(decision: Decision, review: Review) -> Result<Self, &'static str> {
        Self::admit(Record {
            decision,
            source: Source::Review(review),
        })
    }

    pub fn question(&self) -> &Question {
        &self.question
    }

    /// An alternative answer never overwrites the first saved miss.
    pub fn score(&self, column: usize) -> Result<Feedback<'_>, &'static str> {
        let d = &self.record.decision;
        let selected = grade(&d.prices, column)?;
        let origin = match &self.record.source {
            Source::Practice {
                method,
                line_probability,
                ..
            } => Origin::Practice {
                method: *method,
                line_probability: *line_probability,
            },
            Source::Review(r) => Origin::Review {
                hero_reach: r.hero_reach,
            },
        };
        Ok(Feedback {
            original_column: d.original,
            original: grade(&d.prices, d.original)?,
            selected,
            prices: &d.prices,
            gap_pct: d.gap_pct,
            target_pct: d.target_pct,
            origin,
        })
    }

    /// Compare the spot independently of the answer or source. Board order
    /// matters. Either ordering of the same two private cards is equivalent.
    pub fn compare(&self, other: &Self) -> Comparison {
        if !self.question.same_spot(&other.question) {
            Comparison::Different
        } else if self.record.decision.prices == other.record.decision.prices {
            Comparison::Duplicate
        } else {
            Comparison::ChangedPrices
        }
    }
}

impl Question {
    fn same_spot(&self, other: &Self) -> bool {
        self.actor == other.actor
            && self.board == other.board
            && self.line == other.line
            && self.start_pot == other.start_pot
            && self.stack == other.stack
            && (self.hand == other.hand || self.hand == [other.hand[1], other.hand[0]])
    }
}

fn grade(prices: &[Price], column: usize) -> Result<Grade, &'static str> {
    let chosen_ev = prices.get(column).ok_or("Choose a displayed action.")?.ev;
    let best_ev = prices.iter().map(|p| p.ev).fold(chosen_ev, f32::max);
    Ok(Grade {
        chosen_ev,
        best_ev,
        loss: best_ev - chosen_ev,
    })
}
