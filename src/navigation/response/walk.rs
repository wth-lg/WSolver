use super::*;

type Rows = [Vec<Values>; 2];

struct Frame {
    child: Rows,
    scaled: Vec<f64>,
}

pub(super) struct Selected<'a> {
    pub decision: &'a Decision,
    pub locked: Vec<bool>,
    pub prices: Vec<Values>,
}

pub(super) struct Walk<'a> {
    pub tree: &'a Tree,
    pub reports: &'a [NodeReport],
    pub prizes: Option<&'a prizes::Profile<'a>>,
    pub overlay: Option<&'a preview::Overlay<'a>>,
    pub board: &'a [Card],
    pub plan: &'a Plan,
    pub cancel: &'a AtomicBool,
    pub masses: &'a mut [Mass],
}

impl Walk<'_> {
    pub(super) fn evaluate(
        &mut self,
        paid: [f64; 2],
        reach: [&[f64]; 2],
        result: &mut Selected<'_>,
    ) -> Result<Rows, String> {
        let rows = || reach.map(|r| vec![Values::default(); r.len()]);
        let depth = self
            .tree
            .decisions()
            .iter()
            .map(|d| d.line.len())
            .max()
            .unwrap();
        let mut frames: Vec<_> = (result.decision.line.len()..=depth)
            .map(|_| Frame {
                child: rows(),
                scaled: vec![0.; self.masses.len()],
            })
            .collect();
        let mut values = rows();
        self.visit(
            result.decision,
            paid,
            reach,
            &mut values,
            &mut frames,
            result,
        )?;
        Ok(values)
    }

    // Each row includes only opponent reach. At the actor's own node, weight
    // the profile on the way back up and maximize only after summing hidden
    // hands. For the other seat the branch probability is already included.
    fn visit(
        &mut self,
        d: &Decision,
        mut paid: [f64; 2],
        reach: [&[f64]; 2],
        out: &mut Rows,
        frames: &mut [Frame],
        result: &mut Selected<'_>,
    ) -> Result<(), String> {
        check(self.cancel)?;
        let (frame, rest) = frames.split_first_mut().ok_or("invalid river depth")?;
        let actor = d.player;
        let report = &self.reports[d.index];
        let hands = self.plan.combos()[actor];
        // Prize profiles checked the entire immutable report at binding time.
        if self.prizes.is_none() {
            validate(d, report, hands)?;
        }
        // The report already carries the final mix for overlapping rules.
        // Coverage alone decides whether a deviation is permitted.
        let mut fixed = [false; COMBOS];
        for rule in self.tree.spot().locks.iter().filter(|l| l.line == d.line) {
            let Some(text) = &rule.hands else {
                fixed.fill(true);
                break;
            };
            for h in parse_range(text, self.board)? {
                let [a, b] = h.cards;
                fixed[combo_index(a, b)] = true;
            }
        }
        let selected = d.index == result.decision.index;
        // Use the same policy for opponent reach and the actor's profile EV.
        let edit = self.overlay.filter(|edit| edit.index == d.index);
        let strategy = |i: usize| {
            edit.and_then(|e| e.rows[i])
                .unwrap_or(&report.combos[i].strategy)
        };
        for seat in &mut *out {
            seat.fill(Values::default());
        }
        for choice in &d.choices {
            check(self.cancel)?;
            let k = choice.column;
            let scaled = &mut frame.scaled[..hands.len()];
            for (i, (dst, &w)) in scaled.iter_mut().zip(reach[actor]).enumerate() {
                *dst = extend(w, strategy(i)[k])?;
            }
            let mut branch = reach;
            branch[actor] = scaled;
            paid[actor] = f64::from(choice.action.amount);
            match choice.next {
                Next::Decision(next) => self.visit(
                    &self.tree.decisions()[next],
                    paid,
                    branch,
                    &mut frame.child,
                    rest,
                    result,
                )?,
                Next::Deal { .. } => return Err("incomplete river strategy".into()),
                end => self.terminal(
                    paid,
                    branch,
                    (end == Next::Fold).then_some(actor),
                    self.prizes.map(|p| p.payoffs(d.index, k)).transpose()?,
                    &mut frame.child,
                )?,
            }
            let other = 1 - actor;
            for (sum, value) in out[other].iter_mut().zip(&frame.child[other]) {
                sum.profile += value.profile;
                sum.best_response += value.best_response;
            }
            for (i, sum) in out[actor].iter_mut().enumerate() {
                let [a, b] = hands[i].cards;
                let locked = fixed[combo_index(a, b)];
                let value = frame.child[actor][i];
                if selected {
                    result.locked[i] = locked;
                    result.prices[i * d.choices.len() + k] = value;
                }
                let p = f64::from(strategy(i)[k]);
                let weight = |v| {
                    if self.prizes.is_some() {
                        prizes::product(p, v)
                    } else {
                        Ok(p * v)
                    }
                };
                sum.profile += weight(value.profile)?;
                if locked {
                    sum.best_response += weight(value.best_response)?;
                } else if k == 0 || value.best_response > sum.best_response {
                    sum.best_response = value.best_response;
                }
            }
        }
        Ok(())
    }

    fn terminal(
        &mut self,
        paid: [f64; 2],
        reach: [&[f64]; 2],
        folder: Option<usize>,
        prizes: Option<[prizes::Pay; 2]>,
        out: &mut Rows,
    ) -> Result<(), String> {
        let pot = f64::from(self.tree.spot().pot);
        for seat in 0..2 {
            let own = paid[seat];
            let other = paid[1 - seat];
            let masses = &mut self.masses[..out[seat].len()];
            self.plan.profile_masses(seat, reach[1 - seat], masses);
            for (row, m) in out[seat].iter_mut().zip(masses) {
                let payoff = if let Some(pay) = prizes {
                    pay[seat].value(m)?
                } else {
                    match folder {
                        Some(i) if i == seat => -own * live(m),
                        Some(_) => (pot + other) * live(m),
                        None => {
                            m.win * (pot + other) + m.tie * ((pot + (other - own)) / 2.)
                                - m.loss * own
                        }
                    }
                };
                *row = Values {
                    profile: payoff,
                    best_response: payoff,
                };
            }
        }
        Ok(())
    }
}
