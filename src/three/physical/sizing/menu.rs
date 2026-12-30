//! Restrict the actual bets or raises at one board and action path.
//! All private hands see the same sizes. Only this decision is changed.
use crate::{
    table::Action,
    three::physical::{
        Card, Cards, Columns, Game, Layout, Storage,
        layout::Map,
        lock::{Bindings, Rule},
        study::Study,
    },
};
use std::sync::atomic::AtomicBool;

#[derive(Clone, Debug)]
pub struct Menu {
    // The template fixes every aggressive action to zero. Restoring a size
    // makes it free. Keeping all sizes needs no additional rule.
    template: Rule,
    board: Vec<Card>,
    sizes: Vec<u32>,
}

fn require_open(locks: &Bindings, cols: Columns) -> Result<(), String> {
    if !locks.is_empty() && (0..cols.hands).any(|h| locks.get(cols, h).is_some()) {
        return Err("remove locks at this decision before comparing sizes".into());
    }
    Ok(())
}

impl Menu {
    /// Capture an exact, unlocked public decision without ranking any deals.
    pub fn at(layout: &Layout, id: usize, board: &[Card]) -> Result<Self, String> {
        Self::new(&layout.map, layout.cards(), id, board)
    }

    pub fn from_game<T: Storage>(
        game: &Game<T>,
        id: usize,
        board: &[Card],
    ) -> Result<Self, String> {
        Self::new(&game.map, game.cards(), id, board)
    }

    fn new(map: &Map, cards: &Cards, id: usize, board: &[Card]) -> Result<Self, String> {
        let cols = map
            .columns(cards, id, board)
            .ok_or("choose an available decision and its exact board")?;
        require_open(&map.locks, cols)?;
        let mut sizes = Vec::new();
        let shares = map
            .tree
            .node(id)
            .unwrap()
            .choices()
            .map(|(a, _)| {
                if let Action::RaiseTo(amount) = a {
                    sizes.push(amount);
                    Some(0)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        if sizes.is_empty() {
            return Err("this decision has no bet or raise sizes".into());
        }
        let template = Rule::at_map(map, cards, id, board, "all".into(), &shares)?;
        Ok(Self {
            template,
            sizes,
            board: board.to_vec(),
        })
    }

    pub fn board(&self) -> &[Card] {
        &self.board
    }

    /// Seat index, starting at zero.
    pub fn seat(&self) -> usize {
        self.template.seat - 1
    }

    /// Distinct legal totals for the street in solver ticks.
    pub fn sizes(&self) -> &[u32] {
        &self.sizes
    }

    /// Locate the same path after an unrelated edit shifts node numbers.
    /// Reject a different board, player, action or price at the destination.
    pub fn locate(&self, layout: &Layout) -> Result<usize, String> {
        self.resolve(layout, true)
    }

    pub(super) fn resolve(&self, layout: &Layout, require_free: bool) -> Result<usize, String> {
        let (id, cols, _, _) = self.template.resolve(layout)?;
        if require_free {
            require_open(layout.locks(), cols)?;
        }
        Ok(id)
    }

    /// Produce an ordinary portable strategy lock. Passive moves stay free
    /// even when the selected subset is empty. No change returns None.
    pub fn restriction(&self, keep: &[u32]) -> Result<Option<Rule>, String> {
        if keep.windows(2).any(|w| w[0] >= w[1]) || keep.iter().any(|x| !self.sizes.contains(x)) {
            return Err("select distinct available sizes in ascending order".into());
        }
        if keep.len() == self.sizes.len() {
            return Ok(None);
        }
        let mut rule = self.template.clone();
        for (a, amount) in rule
            .actions
            .iter_mut()
            .filter(|a| a.fixed_bp.is_some())
            .zip(&self.sizes)
        {
            if keep.contains(amount) {
                a.fixed_bp = None;
            }
        }
        Ok(Some(rule))
    }

    /// Copy the setup and validate the resulting study. The original menu
    /// and all other restrictions remain in the file. The new lock only
    /// forbids omitted amounts here, so removing it restores all choices.
    pub fn apply(
        &self,
        source: &Study,
        keep: &[u32],
        cancel: &AtomicBool,
    ) -> Result<Study, String> {
        let change = self.restriction(keep)?;
        let mut study = source.clone();
        if let Some(rule) = change {
            study.locks.push(rule);
            study.prepare_auto(cancel)?;
        } else {
            self.locate(&study.prepare_auto(cancel)?.layout)?;
        }
        Ok(study)
    }
}
