//! A cash flop before anyone acts. Only public preflop payments and the
//! three dealt cards cross into Study. No preflop strategy is required.
use crate::history::{Action, Hand, Outcome, Player, Record, Street, ohh, replay};
use chop_solver::{cards::parse_board, range::parse_range};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use wsolver::{
    Spot,
    navigation::Tree,
    postflop::{CompactEstimate, Preflight, sharing::Mode, update::Schedule},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seat {
    pub seat: u8,
    pub stack: i64,
    pub paid: i64,
    pub folded: bool,
}

impl Seat {
    pub fn behind(self) -> i64 {
        self.stack - self.paid
    }
}

/// All amounts are USD cents except the two Study fields ending in `_bb`.
#[derive(Debug, PartialEq)]
pub struct Receipt {
    pub button: u8,
    pub small_blind: i64,
    pub big_blind: i64,
    /// Dealt seats clockwise after the button, including preflop folds.
    pub seats: Vec<Seat>,
    /// In order, including both blinds. Raise targets are street totals.
    pub actions: Vec<Action>,
    pub board: [String; 3],
    pub oop: Seat,
    pub ip: Seat,
    pub pot: i64,
    pub pot_bb: f32,
    /// Effective chips behind at the start of the flop.
    pub stack_bb: f32,
}

/// A checked receipt that can be quoted repeatedly with different range assumptions.
#[derive(Debug)]
pub struct Start {
    receipt: Receipt,
    template: Spot,
    hero: Option<(u8, [String; 2])>,
    fees: i64,
}

impl Record {
    /// Pass the original import, including earlier rows. Reconcile it under
    /// current cash rules and check the selected row before using its prefix.
    /// This replays the bounded import once. Keep the result while editing ranges.
    pub fn flop_start(&self, input: &str) -> Result<Start, String> {
        let stale = "The selected hand or its flop start differs from the import.";
        let selected = self.replayed()?;
        let rows = if self.ohh.is_some() {
            ohh::heads_up_finish_records(input)
        } else {
            replay(input)
        };
        let row = rows
            .into_iter()
            .find(|r| r.line == self.line)
            .ok_or(stale)?;
        let fresh = row.replayed()?;
        if row.identity() != self.identity() || !same_start(selected, fresh) {
            return Err(stale.into());
        }
        Start::checked(fresh)
    }

    fn replayed(&self) -> Result<&Hand, &'static str> {
        match &self.outcome {
            Outcome::Replayed { hand } if self.review.is_some() => Ok(hand),
            Outcome::Replayed { .. } => Err("Choose a reconciled hand."),
            Outcome::Error { message, .. } => Err(message),
        }
    }
}

fn dealt_hero(hand: &Hand) -> Option<(u8, [String; 2])> {
    let seat = hand.hero?;
    let player = hand.players.iter().find(|p| p.seat == seat)?;
    Some((seat, player.cards.clone()?))
}

fn same_start(a: &Hand, b: &Hand) -> bool {
    fn flop(h: &Hand) -> Option<(Street, &[String], i64)> {
        let f = h.streets.get(1)?;
        Some((f.street, &f.board, f.pot_start))
    }
    let seats = |p: &Player| (p.seat, p.stack, p.folded_on == Some(Street::Preflop));
    a.currency == b.currency
        && dealt_hero(a) == dealt_hero(b)
        && a.rake == b.rake
        && a.jackpot_fee == b.jackpot_fee
        && a.button == b.button
        && a.small_blind == b.small_blind
        && a.big_blind == b.big_blind
        && a.players.iter().map(seats).eq(b.players.iter().map(seats))
        && a.streets.first() == b.streets.first()
        && flop(a) == flop(b)
}

impl Start {
    pub fn receipt(&self) -> &Receipt {
        &self.receipt
    }

    // Context for checking assumptions only. Neither changes the Study inputs.
    pub(crate) fn dealt_hero(&self) -> Option<&(u8, [String; 2])> {
        self.hero.as_ref()
    }

    pub(crate) fn recorded_fees(&self) -> i64 {
        self.fees
    }

    // Only called on a fresh, reconciled replay. The ledger bounds each
    // starting stack by u32 cents and the table by ten seats.
    fn checked(hand: &Hand) -> Result<Self, String> {
        let [pre, flop, ..] = &hand.streets[..] else {
            return Err("This hand ended before the flop.".into());
        };
        let board = flop
            .board
            .clone()
            .try_into()
            .map_err(|_| "Expected three flop cards.")?;
        let seats: Vec<_> = super::street_order(hand)
            .into_iter()
            .map(|(p, stack)| Seat {
                seat: p.seat,
                stack,
                paid: pre.paid(p.seat),
                folded: p.folded_on == Some(Street::Preflop),
            })
            .collect();
        let mut live = seats.iter().filter(|p| !p.folded);
        let (Some(&oop), Some(&ip), None) = (live.next(), live.next(), live.next()) else {
            return Err("Exactly two players must reach the flop.".into());
        };
        let stack = oop.behind().min(ip.behind());
        if stack <= 0 {
            return Err("Both players need chips left to bet on the flop.".into());
        }
        let pot = seats.iter().map(|p| p.paid).sum::<i64>();
        if oop.paid != ip.paid || pot != pre.pot_end || pot != flop.pot_start {
            return Err("The preflop payments do not reconcile with the flop pot.".into());
        }
        let receipt = Receipt {
            button: hand.button,
            small_blind: hand.small_blind,
            big_blind: hand.big_blind,
            seats,
            actions: pre.actions.clone(),
            board,
            oop,
            ip,
            pot,
            pot_bb: super::model_bb(pot, hand.big_blind)?,
            stack_bb: super::model_bb(stack, hand.big_blind)?,
        };
        // The betting tree treats a stack this small as a forced runout.
        if receipt.stack_bb <= 0.001 {
            return Err("The effective stack is too small for flop betting in Study.".into());
        }
        let template: Spot = serde_json::from_value(json!({
            "board": receipt.board.join(" "), "pot": receipt.pot_bb, "stack": receipt.stack_bb,
            "oop_range": "", "ip_range": "",
            "flop": {"bet": [50], "allin": false},
            "turn": {"bet": [], "allin": false}, "river": {"bet": [], "allin": false},
            "raise_cap": 0, "allin_threshold": 0.95, "isomorphism": false,
            "threads": 1, "max_seconds": 10, "max_iterations": 500, "target_exploitability": 0.1,
        }))
        .map_err(|e| e.to_string())?;
        template.validate()?;
        Ok(Self {
            receipt,
            template,
            hero: dealt_hero(hand),
            fees: hand.rake + hand.jackpot_fee,
        })
    }
}

/// Editable Study inputs are in `tree.spot()`. Requote after any edit.
#[derive(Debug)]
pub struct Draft {
    pub tree: Tree,
    pub quote: CompactEstimate,
    /// Positive combinations excluded by the flop, in OOP, IP order.
    pub blocked: [usize; 2],
    /// Positive, disjoint OOP/IP pairs after board removal.
    pub compatible_pairs: usize,
}

impl Start {
    /// Supply both players' assumed ranges on arrival at this flop. Study
    /// multiplies the two factors on compatible deals. It neither conditions
    /// on folded hands nor estimates the chance of reaching this line.
    ///
    /// Quote physical Compact Stock with one worker, half-pot bets on the
    /// flop (95% stack threshold), no raises, later checks and no rake.
    /// The local memory limit includes reports. Run off the UI thread.
    /// This does not solve or grade the hand.
    pub fn study(
        &self,
        oop: &str,
        ip: &str,
        memory_mib: usize,
        cancel: &AtomicBool,
    ) -> Result<Draft, String> {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        if !(1..=wsolver::MAX_SOLVE_MIB).contains(&memory_mib) {
            return Err(format!(
                "Choose a local Study budget from 1 to {} MiB.",
                wsolver::MAX_SOLVE_MIB
            ));
        }
        if oop.len() + ip.len() + self.template.board.len() > wsolver::MAX_INPUT_BYTES {
            return Err("The flop and ranges exceed 1 MiB.".into());
        }
        let board = parse_board(&self.template.board)?;
        let hands = |role: &str, text: &str| {
            let mut range = parse_range(text, &[]).map_err(|e| format!("{role} range: {e}"))?;
            let count = range.len();
            if count == 0 {
                return Err(format!(
                    "Enter at least one {role} hand with positive weight."
                ));
            }
            range.retain(|hand| !board.iter().any(|&c| hand.holds(c)));
            if range.is_empty() {
                return Err(format!("The flop blocks every hand in the {role} range."));
            }
            Ok((count - range.len(), range))
        };
        let (oop_blocked, left) = hands("OOP", oop)?;
        let (ip_blocked, right) = hands("IP", ip)?;
        let compatible_pairs = left
            .iter()
            .map(|x| right.iter().filter(|y| !x.overlaps(y)).count())
            .sum();
        if compatible_pairs == 0 {
            return Err("No OOP and IP hands can be dealt together on this flop.".into());
        }
        let tree = Tree::new(Spot {
            oop_range: oop.to_owned(),
            ip_range: ip.to_owned(),
            max_memory_mb: memory_mib,
            ..self.template.clone()
        })?;
        let quote = Preflight::new(tree.spot().clone(), Mode::Physical, cancel)?
            .estimate(Schedule::Stock)?;
        if !quote.fits_with_reports() {
            return Err(format!(
                "Compact Study needs {} MiB including reports. The budget is {memory_mib} MiB.",
                quote.with_reports_bytes.div_ceil(1 << 20)
            ));
        }
        Ok(Draft {
            tree,
            quote,
            blocked: [oop_blocked, ip_blocked],
            compatible_pairs,
        })
    }
}
