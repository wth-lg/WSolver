use super::solve::Round;
use super::{AtomicBool, Deal, Key, MAX_HANDS, MAX_SIZES, Node, Plan, Relaxed, Row, Seat, Street};
use crate::table::{
    Action,
    deals::marked::{FINAL_SETS, HISTORIES, TAILS},
    train::streets::Sum,
};

// One public history and one own holding. Slots are compatible opponent
// holdings. Their masses include chance and opponent actions only.
type Mass = [f64; MAX_HANDS];

#[derive(Default, Clone, Copy)]
struct Value {
    profile: Sum,
    response: Sum,
}

impl Value {
    fn add(&mut self, other: Self) {
        self.profile.add(other.profile.total);
        self.response.add(other.response.total);
    }
}

fn product(a: f64, b: f64) -> Result<f64, String> {
    let p = a * b;
    if a != 0. && b != 0. && !p.is_normal() {
        return Err("A positive policy path exceeds f64 precision.".into());
    }
    Ok(p)
}

struct Sweep<'a> {
    seat: usize,
    pairs: &'a [&'a Deal],
    payouts: &'a [[[i64; 2]; 3]],
    rows: &'a mut [Row],
    gain: &'a mut Sum,
    round: Option<&'a mut Round>,
    cancel: &'a AtomicBool,
}

impl Plan<'_> {
    pub(super) fn sweep(
        &self,
        seat: usize,
        rows: &mut [Row],
        mut round: Option<&mut Round>,
        cancel: &AtomicBool,
    ) -> Result<Seat, String> {
        let mut root = Value::default();
        let mut gain = Sum::default();
        for key in &self.keys[seat][0] {
            let mut pairs = [&self.deals[0]; MAX_HANDS];
            let mut mass = [0.; MAX_HANDS];
            let mut count = 0;
            for d in self.deals.iter().filter(|d| d.combos[seat] == key.combo) {
                pairs[count] = d;
                mass[count] = d.probability;
                count += 1;
            }
            let mut sweep = Sweep {
                seat,
                pairs: &pairs[..count],
                round: round.as_deref_mut(),
                payouts: &self.payouts,
                rows,
                gain: &mut gain,
                cancel,
            };
            root.add(sweep.visit(self.tree.root(), None, mass, 1.)?);
        }
        Ok(Seat {
            ev: root.profile.total,
            best_response_ev: root.response.total,
            gain: gain.total,
        })
    }
}

impl Sweep<'_> {
    fn index(&self, node: Node<'_>, deal: &Deal, mark: Option<usize>) -> usize {
        let key = Key {
            combo: deal.combos[node.actor().unwrap()],
            flop: mark.map(|i| deal.marked[i].flop),
        };
        self.rows
            .binary_search_by_key(&(node.index(), key), |r| (r.node, r.key))
            .expect("supported visible key")
    }

    fn visit(
        &mut self,
        node: Node<'_>,
        mark: Option<usize>,
        mass: Mass,
        own: f64,
    ) -> Result<Value, String> {
        if self.cancel.load(Relaxed) {
            return Err("Cancelled.".into());
        }
        if mark.is_none() && node.street() == Street::Flop {
            return self.exit(node, mass, own);
        }
        let Some(actor) = node.actor() else {
            return self.terminal(node, mark, &mass, own);
        };
        if actor != self.seat {
            let mut value = Value::default();
            for (a, (_, child)) in node.choices().enumerate() {
                let mut next = mass;
                for (p, d) in next.iter_mut().zip(self.pairs) {
                    if *p > 0. {
                        let row = self.index(node, d, mark);
                        *p = product(*p, self.rows[row].strategy[a])?;
                    }
                }
                value.add(self.visit(child, mark, next, own)?);
            }
            return Ok(value);
        }

        // Each child has already summed all hidden hands and future chance.
        // Choose one response for this information set, even off policy.
        let i = self.index(node, self.pairs[0], mark);
        let mut children = [Value::default(); MAX_SIZES + 3];
        let mut best = 0;
        let mut profile = Sum::default();
        for (a, (_, child)) in node.choices().enumerate() {
            let p = self.rows[i].strategy[a];
            children[a] = self.visit(child, mark, mass, product(own, p)?)?;
            profile.add(product(p, children[a].profile.total)?);
            if children[a].response.total > children[best].response.total {
                best = a;
            }
        }
        let response = children[best].response;
        let row = &mut self.rows[i];
        if let Some(round) = &mut self.round {
            // Child values include chance and opponent reach, even if own is zero.
            round.update(
                i,
                own,
                &row.strategy,
                profile.total,
                children.iter().map(|v| v.profile.total),
            );
            return Ok(Value { profile, response });
        }
        row.own_reach = own;
        row.counterfactual_reach = mass.iter().sum();
        if row.counterfactual_reach > 0. {
            row.best_response = Some(node.choices().nth(best).unwrap().0);
            let mut values = Vec::with_capacity(row.strategy.len());
            for (&p, v) in row.strategy.iter().zip(children) {
                values.push(v.profile.total / row.counterfactual_reach);
                // Local gains telescope without subtracting two close root EVs.
                self.gain
                    .add(product(own * p, response.total - v.response.total)?);
            }
            row.action_ev = Some(values);
        }
        Ok(Value { profile, response })
    }

    fn exit(&mut self, node: Node<'_>, mass: Mass, own: f64) -> Result<Value, String> {
        // Settle the off-list mass at this exit's unchanged commitments.
        // No policy callback or best response can override these checks.
        let mut end = node;
        while let Some(actor) = end.actor() {
            end = end.play(actor, Action::Check)?;
        }
        let mut value = self.terminal(end, None, &mass, own)?;
        for i in 0..self.pairs[0].marked.len() {
            let mut next = [0.; MAX_HANDS];
            let mut supported = false;
            for (j, d) in self.pairs.iter().enumerate() {
                if d.marked[i].counts.total() > 0 {
                    supported = true;
                    next[j] = product(mass[j], f64::from(TAILS) / f64::from(HISTORIES))?;
                }
            }
            if supported {
                value.add(self.visit(node, Some(i), next, own)?);
            }
        }
        Ok(value)
    }

    fn terminal(
        &self,
        node: Node<'_>,
        mark: Option<usize>,
        mass: &Mass,
        own: f64,
    ) -> Result<Value, String> {
        let [win, tie, loss] = self.payouts[node.index()].map(|net| net[self.seat]);
        let mut profile = Sum::default();
        for (&p, d) in mass.iter().zip(self.pairs) {
            product(own, p)?;
            let net = if node.live_mask().count_ones() == 1 {
                win as f64
            } else {
                let (c, denominator) = match mark {
                    Some(i) => (d.marked[i].counts, TAILS),
                    None if node.street() == Street::Preflop => (d.all, FINAL_SETS),
                    None => (d.residual, HISTORIES),
                };
                // At most u32::MAX ticks times HISTORIES, well within i64.
                let ticks =
                    win * i64::from(c.wins) + tie * i64::from(c.ties) + loss * i64::from(c.losses);
                ticks as f64 / f64::from(denominator)
            };
            profile.add(product(p, net)?);
        }
        Ok(Value {
            profile,
            response: profile,
        })
    }
}
