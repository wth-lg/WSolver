use super::Mix;
use crate::{
    table::Action,
    three::physical::{Card, Cards, Columns, Game, Layout, Storage, check, layout::Map, range},
};
use chop_solver::{
    cards::{card_name, parse_board},
    equity::combo_index,
};
use serde::{Deserialize, Serialize};
use std::sync::atomic::AtomicBool;

/// A portable public path. A price is the total street commitment in big
/// blinds, e.g. "3bb". The other moves are "check", "call" and "fold".
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub board: String,
    pub line: Vec<String>,
    /// One-based seat, checked against the public path.
    pub seat: usize,
    /// A set of exact hands or classes. Weights must be zero or one.
    pub hands: String,
    /// Include every legal choice, in the order shown for this decision.
    pub actions: Vec<Share>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Share {
    pub action: String,
    /// Hundredths of one percent. Leave open to let the solver choose.
    pub fixed_bp: Option<u16>,
}

fn name(a: Action) -> String {
    match a {
        Action::Check => "check".into(),
        Action::Call => "call".into(),
        Action::Fold => "fold".into(),
        Action::RaiseTo(n) => format!("{}bb", f64::from(n) / 100.),
    }
}

impl Rule {
    /// Describe a decision from this solve without retaining a node index.
    pub fn at<T: Storage>(
        game: &Game<T>,
        id: usize,
        board: &[Card],
        hands: String,
        shares: &[Option<u16>],
    ) -> Result<Self, String> {
        Self::at_map(&game.map, game.cards(), id, board, hands, shares)
    }

    pub(in crate::three::physical) fn at_map(
        map: &Map,
        cards: &Cards,
        id: usize,
        board: &[Card],
        hands: String,
        shares: &[Option<u16>],
    ) -> Result<Self, String> {
        let cols = map
            .columns(cards, id, board)
            .ok_or("choose a decision on this board")?;
        if cols.actions != shares.len() {
            return Err("give a share for every legal action".into());
        }
        Mix::new(shares)?;
        let tree = &map.tree;
        let mut line = vec![];
        let mut current = id;
        while current != 0 {
            let parent = map.blocks[current].parent;
            let (action, _) = tree
                .node(parent)
                .unwrap()
                .choices()
                .find(|(_, child)| child.index() == current)
                .unwrap();
            line.push(name(action));
            current = parent;
        }
        line.reverse();
        let actions = tree
            .node(id)
            .unwrap()
            .choices()
            .zip(shares)
            .map(|((a, _), &fixed_bp)| Share {
                action: name(a),
                fixed_bp,
            })
            .collect();
        Ok(Self {
            board: board
                .iter()
                .copied()
                .map(card_name)
                .collect::<Vec<_>>()
                .join(" "),
            line,
            seat: cols.seat + 1,
            hands,
            actions,
        })
    }

    /// Validate the public line, including the full ordered board and
    /// prices. A changed menu must not apply an old percentage to a new bet.
    pub(in crate::three::physical) fn resolve(
        &self,
        layout: &Layout,
    ) -> Result<(usize, Columns, Vec<Card>, Mix), String> {
        if self.board.len() > 64 {
            return Err("board exceeds 64 bytes".into());
        }
        let board = parse_board(&self.board)?;
        let mut node = layout.tree().root();
        for (i, m) in self.line.iter().enumerate() {
            node = node
                .choices()
                .find(|(a, _)| name(*a) == *m)
                .ok_or_else(|| format!("move {} is unavailable in this game", i + 1))?
                .1;
        }
        let cols = layout
            .columns(node.index(), &board)
            .ok_or("the line and board must end at a visible decision")?;
        if cols.seat + 1 != self.seat {
            return Err(format!("seat {} acts here", cols.seat + 1));
        }
        if node
            .choices()
            .map(|(a, _)| name(a))
            .ne(self.actions.iter().map(|s| s.action.as_str()))
        {
            return Err("the legal actions or prices have changed".into());
        }
        let shares = self.actions.iter().map(|a| a.fixed_bp).collect::<Vec<_>>();
        Ok((node.index(), cols, board, Mix::new(&shares)?))
    }
}

#[derive(Debug, Clone, Copy)]
pub(in crate::three::physical) struct Entry {
    pub first: usize,
    pub stride: u16,
    pub mix: Mix,
}

/// Sorted by each hand's first action cell. No entries for free rows.
#[derive(Debug, Default)]
pub struct Bindings {
    pub(in crate::three::physical) rows: Box<[Entry]>,
}

impl Bindings {
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }
    pub fn bytes(&self) -> usize {
        size_of_val(&*self.rows)
    }

    pub fn get(&self, cols: Columns, hand: usize) -> Option<Mix> {
        let cell = cols.cell(hand, 0)?;
        self.rows
            .binary_search_by_key(&cell, |e| e.first)
            .ok()
            .map(|i| self.rows[i].mix)
    }
}

impl Layout {
    /// Intersect each selection with the acting player's private hands.
    /// The byte limit covers the retained entries, separate from the tree.
    pub fn bind(
        &self,
        rules: &[Rule],
        bytes: usize,
        cancel: &AtomicBool,
    ) -> Result<Bindings, String> {
        check(cancel)?;
        if rules.len() > 128 {
            return Err("use at most 128 strategy locks".into());
        }
        let mut entries = vec![];
        for (i, r) in rules.iter().enumerate() {
            check(cancel)?;
            let msg = |e: String| format!("lock {}: {e}", i + 1);
            let (_, cols, board, mix) = r.resolve(self).map_err(msg)?;
            let selected = range::read(&r.hands).map_err(msg)?;
            if selected.iter().any(|&w| w != 0. && w != 1.) {
                return Err(msg("select hands without fractional weights".into()));
            }
            let matching = self.cards().hands()[cols.seat]
                .iter()
                .enumerate()
                .filter(|(_, h)| {
                    let [a, b] = h.cards;
                    selected[combo_index(a, b)] > 0. && !board.contains(&a) && !board.contains(&b)
                });
            let count = matching.clone().count();
            if count == 0 {
                return Err(msg("no selected hand is available at this decision".into()));
            }
            if entries.len() + count > bytes / size_of::<Entry>() {
                return Err(msg("strategy locks exceed the storage budget".into()));
            }
            entries
                .try_reserve_exact(count)
                .map_err(|_| msg("unable to allocate strategy locks".into()))?;
            for (j, _) in matching {
                entries.push(Entry {
                    first: cols.cell(j, 0).unwrap(),
                    stride: cols.hands as u16,
                    mix,
                });
            }
        }
        entries.sort_unstable_by_key(|e| e.first);
        if entries.windows(2).any(|p| p[0].first == p[1].first) {
            return Err("more than one lock covers the same hand at this decision".into());
        }
        Ok(Bindings {
            rows: entries.into_boxed_slice(),
        })
    }
}

impl Layout {
    /// Apply constraints before selecting storage and worker counts.
    /// The budget here is a byte ceiling for the entries alone. The solve
    /// estimate includes these entries in retained geometry as well.
    pub fn with_locks(
        mut self,
        rules: &[Rule],
        bytes: usize,
        cancel: &AtomicBool,
    ) -> Result<Self, String> {
        let bound = self.bind(rules, bytes, cancel)?;
        self.map.stats.geometry_bytes =
            self.map.stats.geometry_bytes - self.map.locks.bytes() + bound.bytes();
        self.map.locks = bound;
        Ok(self)
    }

    pub fn locks(&self) -> &Bindings {
        &self.map.locks
    }
}

impl<T: Storage> Game<T> {
    pub fn locks(&self) -> &Bindings {
        &self.map.locks
    }
}
