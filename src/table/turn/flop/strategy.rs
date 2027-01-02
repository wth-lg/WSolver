use super::{Game, distribution::Branch, game::Next};

impl Game {
    /// One flat vector for a profile in the budgeted layout. Use
    /// Game::cell to edit entries, then synchronize before evaluation.
    pub fn uniform(&self) -> Result<Vec<f64>, &'static str> {
        let mut v = Vec::new();
        v.try_reserve_exact(self.layout.cells)
            .map_err(|_| "Cannot reserve the flop strategy.")?;
        v.resize(self.layout.cells, 0.);
        for row in self.rows.iter().flatten() {
            v[row.cells.clone()].fill(1. / row.children.len() as f64);
        }
        for b in &self.turns.branches {
            b.data.plan.fill_uniform(&mut v[b.data.span.clone()]);
        }
        Ok(v)
    }

    /// Refresh temporary opening rows. Later actions keep their own
    /// probabilities. Never let a per-turn copy choose a flop action.
    pub fn synchronize(&self, profile: &mut [f64]) -> Result<(), &'static str> {
        if profile.len() != self.layout.cells {
            return Err("Use a profile for the current flop and bet sizes.");
        }
        self.send_opening(profile);
        for b in &self.turns.branches {
            b.data.plan.validate(&profile[b.data.span.clone()])?;
        }
        Ok(())
    }

    pub(super) fn send_opening(&self, profile: &mut [f64]) {
        let (root, tail) = profile.split_at_mut(self.layout.opening);
        for b in &self.turns.branches {
            let offset = b.data.span.start - root.len();
            self.send_to(b, root, &mut tail[offset..offset + b.data.span.len()]);
        }
    }

    pub(super) fn send_to(&self, b: &Branch<Next>, root: &[f64], branch: &mut [f64]) {
        for (i, r) in self.rows.iter().enumerate() {
            let Some(r) = r else { continue };
            let dest = b.data.plan.rows[i].as_ref().unwrap();
            let links = &b.links[r.side];
            let src = root[r.cells.clone()].chunks_exact(self.layout.hands[r.side]);
            let dst = branch[dest.cells.clone()].chunks_exact_mut(links.len());
            for (from, to) in src.zip(dst) {
                for (link, t) in links.iter().zip(to) {
                    *t = from[link.parent];
                }
            }
        }
    }
}
