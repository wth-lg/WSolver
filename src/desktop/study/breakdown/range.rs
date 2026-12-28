use super::*;
use chop_solver::cards::{rank, suit};

#[derive(Clone, Copy, Default, PartialEq)]
enum Filter {
    #[default]
    All,
    Suited,
    Offsuit,
    Pairs,
}

impl Filter {
    fn label(self) -> &'static str {
        match self {
            Self::All => "All hands",
            Self::Suited => "Suited",
            Self::Offsuit => "Offsuit",
            Self::Pairs => "Pocket pairs",
        }
    }

    fn includes(self, [a, b]: [Card; 2]) -> bool {
        match self {
            Self::All => true,
            Self::Suited => suit(a) == suit(b),
            Self::Offsuit => suit(a) != suit(b) && rank(a) != rank(b),
            Self::Pairs => rank(a) == rank(b),
        }
    }
}

#[derive(Default)]
pub(super) struct ActionRange {
    pub column: usize,
    filter: Filter,
    pub groups: Vec<Group>,
    total: f64,
    deals: f64,
}

impl ActionRange {
    pub fn title(&self, name: &str) -> String {
        if self.filter == Filter::All {
            name.into()
        } else {
            format!("{name} · {}", self.filter.label())
        }
    }

    pub fn rebuild(&mut self, node: &Decision, section: &Section) {
        let column = self.column;
        let mass = |hand: &Hand| hand.deal_share * f64::from(hand.frequency[column]);
        self.total = action_total(node, column);
        self.deals = node.hands.iter().map(|h| h.deal_share).sum();
        self.groups = section
            .groups
            .iter()
            .filter_map(|group| {
                let mut indices: Vec<_> = group
                    .indices
                    .iter()
                    .copied()
                    .filter(|&i| self.filter.includes(node.hands[i].cards))
                    .collect();
                if indices.is_empty() {
                    return None;
                }
                indices.sort_by(|&a, &b| mass(&node.hands[b]).total_cmp(&mass(&node.hands[a])));
                Some(Group::new(&group.name, indices, node))
            })
            .collect();
        let contribution = |g: &Group| g.share * g.mix[column];
        self.groups
            .sort_by(|a, b| contribution(b).total_cmp(&contribution(a)));
    }

    pub fn share(&self, deals: f64, frequency: f64) -> Option<f64> {
        (self.total > 0.).then(|| deals * frequency / self.total)
    }

    pub fn controls(&mut self, ui: &Ui, p: Pos2, node: &Decision) -> bool {
        let mut changed = false;
        let width = (926. / node.actions.len() as f32).min(184.);
        for (i, a) in node.actions.iter().enumerate() {
            let (name, color) = action(a, i);
            let slot = rect(p.x + width * i as f32, p.y + 116., width - 8., 34.);
            if button(ui, slot, &name, (i == self.column).then_some(color)) && i != self.column {
                self.column = i;
                changed = true;
            }
        }
        for (i, filter) in [Filter::All, Filter::Suited, Filter::Offsuit, Filter::Pairs]
            .into_iter()
            .enumerate()
        {
            let title = filter.label();
            let slot = rect(p.x + 534. + 98. * i as f32, p.y + 164., 90., 32.);
            if button(ui, slot, title, (filter == self.filter).then_some(MINT))
                && filter != self.filter
            {
                self.filter = filter;
                changed = true;
            }
        }
        changed
    }

    pub fn overall(&self, ui: &Ui, p: Pos2, node: &Decision) {
        let (name, color) = action(&node.actions[self.column], self.column);
        let frequency = if self.total == 0. {
            "0% (never played)".to_owned()
        } else {
            view::percent(self.total / self.deals)
        };
        let text = format!("{name}   ·   {frequency} across live hands with EVs");
        ui.painter().text(
            p + vec2(0., 180.),
            Align2::LEFT_CENTER,
            &text,
            fit(ui, &text, 16., 518.),
            color,
        );
    }
}
