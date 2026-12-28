use super::*;

// Desktop menus allow two raises and collapse sizes closer than 0.001 bb.
const SAME: f32 = 0.001;

impl Retry {
    pub(super) fn admit(record: Record) -> Result<Self, &'static str> {
        let d = &record.decision;
        if d.locked {
            return Err("Practice requires a strategy without locks.");
        }
        if d.rake_bb != 0. {
            return Err("Practice requires an unraked game.");
        }
        if d.stopped != Stop::Target {
            return Err("The solve must meet its measured accuracy target.");
        }
        if d.original >= d.prices.len() {
            return Err("Keep two to five priced actions and the original column.");
        }
        let (start_pot, stack, line) = match &record.source {
            Source::Practice {
                start_pot,
                stack,
                line,
                line_probability,
                ..
            } => {
                practice_line(line, *line_probability)?;
                (*start_pot, *stack, line.clone())
            }
            Source::Review(review) => review.project(d)?,
        };
        let deal = Deal {
            actor: d.actor,
            hand: d.hand,
            board: d.board,
            start_pot,
            stack,
            line,
        };
        let question = deal.question(&d.prices, d.gap_pct, d.target_pct)?;
        if grade(&d.prices, d.original)?.loss <= 0.01 {
            return Err("The original choice is within 0.01 bb of the best EV.");
        }
        Ok(Self { record, question })
    }
}

pub(super) fn practice_line(line: &[Step], probability: f64) -> Result<(), &'static str> {
    if !(probability > 0. && probability <= 1.) || line.is_empty() && probability != 1. {
        return Err("Invalid or unreached Practice line.");
    }
    if line.len() > 4 {
        return Err("The saved line exceeds two raises.");
    }
    Ok(())
}

impl Deal {
    pub(super) fn question(
        &self,
        prices: &[Price],
        gap_pct: f64,
        target_pct: f64,
    ) -> Result<Question, &'static str> {
        // Review checks the requested f64 threshold as well as Native's f32 target.
        let target = target_pct as f32;
        if !target.is_finite() || !(0.0..=target_pct.min(f64::from(target))).contains(&gap_pct) {
            return Err("The solve must meet its measured accuracy target.");
        }
        if !(2..=5).contains(&prices.len()) {
            return Err("Keep two to five priced actions.");
        }
        let mut seen = [false; 52];
        for c in self.board.into_iter().chain(self.hand) {
            if c >= 52 || std::mem::replace(&mut seen[c as usize], true) {
                return Err("Use seven distinct cards from one deck.");
            }
        }
        let (start_pot, stack) = (self.start_pot, self.stack);
        if !(start_pot > 0. && start_pot <= 1e7 && stack > SAME && stack <= 1e7) {
            return Err("Invalid starting pot or effective stack.");
        }
        if gap_pct > 100. * (1. + 2. * f64::from(stack) / f64::from(start_pot)) * (1. + 1e-5) {
            return Err("The measured gap exceeds the game's payoff range.");
        }
        let mut paid = [0.; 2];
        let mut raises = 0;
        for (i, step) in self.line.iter().enumerate() {
            let p = i % 2;
            if step.actor as usize != p {
                return Err("The public actions must alternate from OOP.");
            }
            if step.action.kind == Kind::Check {
                if i != 0 || step.action.amount != 0. {
                    return Err("Only the initial check can precede a river decision.");
                }
            } else {
                wager(step.action, paid[p], paid[1 - p], stack, raises)?;
                raises += usize::from(paid[1 - p] > paid[p]);
            }
            paid[p] = step.action.amount;
        }
        let p = self.actor as usize;
        if p != self.line.len() % 2 {
            return Err("The wrong seat is acting.");
        }
        let choices = self.menu(prices, paid, raises)?;
        Ok(Question {
            actor: self.actor,
            hand: self.hand,
            board: self.board,
            start_pot,
            stack,
            line: self.line.clone(),
            pot: start_pot + paid[0] + paid[1],
            behind: paid.map(|v| stack - v),
            paid,
            price: paid[1 - p] - paid[p],
            choices,
        })
    }

    fn menu(
        &self,
        prices: &[Price],
        paid: [f32; 2],
        raises: usize,
    ) -> Result<Vec<Action>, &'static str> {
        let (start_pot, stack) = (self.start_pot, self.stack);
        let p = self.actor as usize;
        let own = paid[p];
        let other = paid[1 - p];
        let price = other - own;
        if own + price != other {
            return Err("The model cannot reproduce the exact call total.");
        }
        let mut sum = 0.;
        let mut choices: Vec<Action> = Vec::with_capacity(prices.len());
        for (i, c) in prices.iter().enumerate() {
            let a = c.action;
            match (price > 0., i) {
                (false, 0) if a.kind == Kind::Check && a.amount == 0. => (),
                (true, 0) if a.kind == Kind::Fold && a.amount == own => (),
                (true, 1) if a.kind == Kind::Call && a.amount == other => (),
                (_, 0) | (true, 1) => {
                    return Err("Expected Check or Fold and Call at the exact price.");
                }
                _ => {
                    wager(a, own, other, stack, raises)?;
                    if choices.iter().any(|b| (b.amount - a.amount).abs() < SAME) {
                        return Err("Two choices have indistinguishable amounts.");
                    }
                }
            }
            let limit = match a.kind {
                Kind::Fold => own,
                Kind::Call => other,
                Kind::Check if p == 1 => 0.,
                _ => stack,
            };
            let slack = 1e-5 * (start_pot + limit);
            if !(-limit - slack..=start_pot + limit + slack).contains(&c.ev)
                || a.kind == Kind::Fold && (c.ev + own).abs() > 1e-5 * own
            {
                return Err("An action EV is missing or outside its payoff range.");
            }
            if !(0.0..=1.).contains(&c.frequency) {
                return Err("Invalid hand frequency.");
            }
            sum += c.frequency;
            choices.push(a);
        }
        if (sum - 1.).abs() > 2. * choices.len() as f32 * f32::EPSILON {
            return Err("The hand mix must cover the complete menu.");
        }
        Ok(choices)
    }
}

fn wager(a: Action, own: f32, other: f32, stack: f32, raises: usize) -> Result<(), &'static str> {
    let facing = other - own;
    if !(a.amount > other && a.amount - own > SAME && a.amount <= stack)
        || facing > 0. && (raises >= 2 || stack - other <= SAME || stack - own <= facing + SAME)
    {
        return Err("Wager exceeds the stack or raise limits.");
    }
    match a.kind {
        Kind::AllIn if a.amount == stack => Ok(()),
        Kind::Bet if facing == 0. && a.amount < stack - SAME => Ok(()),
        Kind::Raise if facing > 0. && a.amount >= other + facing && a.amount < stack - SAME => {
            Ok(())
        }
        _ => Err("Invalid bet, raise or all-in for this line."),
    }
}

impl Review {
    // Keep the raw cash observations for the same checks after reload.
    fn project(&self, d: &Decision) -> Result<(f32, f32, Vec<Step>), &'static str> {
        if self.line.len() > 4 {
            return Err("The recorded line exceeds two raises.");
        }
        if !(1..1 << 53).contains(&self.blind_cents) || d.target_pct <= 0. {
            return Err("Review needs a valid cash blind and positive target.");
        }
        if !(self.hero_reach > 0. && self.hero_reach <= 1.) {
            return Err("The recorded hand has no valid reach.");
        }
        let blind = self.blind_cents as f64;
        // Subtract the original cents before rounding the product. Comparing
        // in big blinds first can move a half-cent tie inside the bound.
        let fits =
            |cents: i64, model: f32| f64::from(model).mul_add(blind, -(cents as f64)).abs() < 0.5;
        let cents = |bb: f64| {
            let value = (bb * blind).round() as i64;
            if (0..1 << 53).contains(&value) && value as f64 / blind == bb && fits(value, bb as f32)
            {
                Ok(value)
            } else {
                Err("A cash amount loses precision in the model.")
            }
        };
        let pot = cents(self.start_pot)?;
        let stack = cents(self.stack)?;
        let mut paid = [0; 2];
        let mut line = Vec::with_capacity(self.line.len());
        for (i, s) in self.line.iter().chain([&self.observed]).enumerate() {
            let p = s.actor as usize;
            let to = cents(s.to_bb)?;
            let amount = to - paid[p];
            let call = paid[1 - p] - paid[p];
            if to > stack
                || cents(s.amount_bb)? != amount
                || cents(s.to_call_bb)? != call
                || s.kind == Kind::Raise && to - paid[1 - p] < call
            {
                return Err("The recorded payment or call price disagrees with the line.");
            }
            let model = paid.map(|v| (v as f64 / blind) as f32);
            let own = model[p];
            // Subtracting independently rounded totals can move a whole
            // cent even when each total passes the precision check.
            if !fits(amount, s.to_bb as f32 - own) || !fits(call, model[1 - p] - own) {
                return Err("The modeled payment loses cash precision.");
            }
            let action = Action {
                kind: s.kind,
                amount: s.to_bb as f32,
            };
            if i == self.line.len() {
                let before = cents(self.pot_before)?;
                if !fits(before, self.start_pot as f32 + model[0] + model[1])
                    || (0..2).any(|j| !fits(stack - paid[j], self.stack as f32 - model[j]))
                {
                    return Err("The modeled pot or stack loses cash precision.");
                }
                if s.actor != d.actor
                    || d.prices[d.original].action != action
                    || before != pot + paid[0] + paid[1]
                {
                    return Err(
                        "The recorded choice, seat or pot does not match the priced decision.",
                    );
                }
            } else {
                line.push(Step {
                    actor: s.actor,
                    action,
                });
            }
            paid[p] = to;
        }
        Ok((self.start_pot as f32, self.stack as f32, line))
    }
}
