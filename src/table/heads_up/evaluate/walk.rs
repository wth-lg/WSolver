use super::*;

impl Branch {
    pub(super) fn split<'a>(&self, frames: &'a mut [Frame]) -> (&'a mut Frame, &'a mut [Frame]) {
        let (before, after) = frames.split_at_mut(self.first);
        (&mut before[self.node], &mut after[..self.width])
    }

    pub(super) fn forward(&self, frames: &mut [Frame], policy: &Policy<'_>) {
        let (parent, children) = self.split(frames);
        let a = self.actor;
        for child in children.iter_mut() {
            child.reach[1 - a] = parent.reach[1 - a];
        }
        for (i, row) in self.rows(policy).enumerate() {
            for (child, &p) in children.iter_mut().zip(row) {
                child.reach[a][i] = parent.reach[a][i] * p;
            }
        }
    }

    fn backward(&self, frames: &mut [Frame], policy: &Policy<'_>) -> f64 {
        let (parent, children) = self.split(frames);
        let a = self.actor;
        let b = 1 - a;
        let mut gain = 0.;
        for (i, row) in self.rows(policy).enumerate() {
            let mut best = f64::NEG_INFINITY;
            let mut ev = 0.;
            let mut other_ev = 0.;
            let mut other_best = 0.;
            for (child, &p) in children.iter().zip(row) {
                ev += p * child.ev[a][i];
                best = best.max(child.best[a][i]);
                // The actor's probabilities are already in the other seat's
                // terminal weights. Here i denotes that other seat's own class.
                other_ev += child.ev[b][i];
                other_best += child.best[b][i];
            }
            parent.ev[a][i] = ev;
            parent.best[a][i] = best;
            parent.ev[b][i] = other_ev;
            parent.best[b][i] = other_best;
            // Local losses telescope to best response minus profile value.
            // This avoids subtracting two nearly equal root totals.
            for child in children.iter() {
                gain += child.reach[a][i] * (best - child.best[a][i]);
            }
        }
        gain
    }
}

impl Frame {
    fn settle(&mut self, chance: &Chance, payoff: Payoff, hero: usize) {
        let (rows, scale) = match payoff {
            Payoff::Fold(net) => (&chance.pairs, if hero == 0 { net } else { -net }),
            Payoff::Showdown(stake) => (&chance.margin, stake),
        };
        let opponent = &self.reach[1 - hero];
        for (value, row) in self.ev[hero].iter_mut().zip(rows) {
            *value = scale * row.iter().zip(opponent).map(|(m, p)| m * p).sum::<f64>();
        }
    }
}

impl Prepared<'_> {
    // Training needs only the updating seat's continuation values.
    pub(super) fn propagate(
        &mut self,
        policy: &Policy<'_>,
        updating: Option<usize>,
        cancel: &AtomicBool,
    ) -> Option<()> {
        for b in &self.branches {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            b.forward(&mut self.frames, policy);
        }
        if cancel.load(Ordering::Relaxed) {
            return None;
        }
        // Only independent nodes run in parallel. Every dot product and
        // reduction follows a fixed order, regardless of worker count.
        self.pool.install(|| {
            self.frames.par_iter_mut().try_for_each(|frame| {
                if cancel.load(Ordering::Relaxed) {
                    return None;
                }
                if let Some(payoff) = frame.terminal {
                    if let Some(hero) = updating {
                        frame.settle(&self.chance, payoff, hero);
                    } else {
                        for hero in 0..2 {
                            frame.settle(&self.chance, payoff, hero);
                        }
                        frame.best = frame.ev;
                    }
                }
                Some(())
            })
        })
    }

    pub(super) fn measure(
        &mut self,
        policy: &Policy<'_>,
        cancel: &AtomicBool,
    ) -> Option<Evaluation> {
        self.propagate(policy, None, cancel)?;
        let mut gains = [0.; 2];
        for b in self.branches.iter().rev() {
            if cancel.load(Ordering::Relaxed) {
                return None;
            }
            gains[b.actor] += b.backward(&mut self.frames, policy);
        }
        let root = &self.frames[0];
        let seats = std::array::from_fn(|i| Seat {
            ev: root.ev[i].iter().sum::<f64>() / self.chance.deals,
            best_response_ev: root.best[i].iter().sum::<f64>() / self.chance.deals,
            gain: gains[i] / self.chance.deals,
        });
        (!cancel.load(Ordering::Relaxed)).then_some(Evaluation {
            seats,
            mean_gain: (seats[0].gain + seats[1].gain) / 2.,
        })
    }
}
