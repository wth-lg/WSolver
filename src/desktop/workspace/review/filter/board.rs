//! Count public ranks and suits at one point in the replay.
mod query;
use super::*;
use query::Query;

use history::board::{Board as Visible, High, Ranks, Suits};

impl Ranks {
    pub(in crate::desktop) fn label(self) -> &'static str {
        match self {
            Self::Distinct => "Unpaired",
            Self::Pairs => "One or two pairs",
            Self::Trips => "Trips or more",
        }
    }
}

impl Suits {
    pub(in crate::desktop) fn label(self) -> &'static str {
        match self {
            Self::Distinct => "All suits different",
            Self::Two => "2 of a suit",
            Self::Three => "3 of a suit",
            Self::FourPlus => "4+ of a suit",
        }
    }
}

impl High {
    pub(in crate::desktop) fn label(self) -> &'static str {
        match self {
            Self::Ace => "Ace high",
            Self::King => "King high",
            Self::Queen => "Queen high",
            Self::Jack => "Jack high",
            Self::Ten => "Ten high",
            Self::NineOrLower => "9 high or lower",
        }
    }
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Board {
    ranks: Option<Ranks>,
    suits: Option<Suits>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    high: Option<High>,
    #[serde(default, skip_serializing_if = "Query::empty")]
    query: Query,
}

impl Board {
    pub(super) fn empty(&self) -> bool {
        self.ranks.is_none() && self.suits.is_none() && self.high.is_none() && self.query.empty()
    }

    pub(super) fn matches(&self, cards: &[String]) -> bool {
        if self.empty() {
            return true;
        }
        let Some(board) = Visible::read(cards) else {
            return false;
        };
        self.query.matches(&board.counts, board.present)
            && self.ranks.is_none_or(|r| r == board.ranks)
            && self.suits.is_none_or(|s| s == board.suits)
            && self.high.is_none_or(|h| h == board.high)
    }

    pub(super) fn high_label(&self) -> String {
        self.high.map_or_else(String::new, |h| h.label().to_owned())
    }

    pub(super) fn cards(&self) -> String {
        self.query.text.clone()
    }

    pub(super) fn cards_label(&self) -> String {
        if self.query.empty() {
            String::new()
        } else {
            format!("Board · {}", self.query.text)
        }
    }

    pub(super) fn title(&self) -> String {
        if let Some(high) = self.high {
            let more = self.ranks.is_some() || self.suits.is_some() || !self.query.empty();
            format!(
                "Board · {}{}",
                high.label(),
                if more { " + more" } else { "" }
            )
        } else if self.query.empty() {
            format!("Board · {}", self.label())
        } else if self.ranks.is_some() || self.suits.is_some() {
            format!("Board · {} + texture", self.query.text)
        } else {
            self.cards_label()
        }
    }

    pub(super) fn label(&self) -> String {
        [self.ranks.map(Ranks::label), self.suits.map(Suits::label)]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        street: &mut Option<Street>,
        editing: &mut Option<String>,
        preview: controls::Preview,
    ) -> Option<bool> {
        use controls::options;
        let (_, r) = ui.allocate_space(vec2(500., 492.));
        let x = r.left();
        let y = r.top();
        let row = |offset| rect(x, y + offset, r.width(), 34.);
        heading(ui, pos2(x, y + 13.), "Board at the decision", 22., TEXT);
        paragraph(
            ui,
            row(40.),
            "Use only the cards visible on the street you choose. Any street opens the first match, even if more cards came later.",
            MUTED,
        );
        options(
            ui,
            row(82.),
            street,
            [
                (None, "Any street"),
                (Some(Street::Flop), "Flop"),
                (Some(Street::Turn), "Turn"),
                (Some(Street::River), "River"),
            ],
        );
        heading(ui, pos2(x, y + 138.), "Repeated ranks", 15., TEXT);
        options(
            ui,
            row(155.),
            &mut self.ranks,
            [
                (None, "Any ranks"),
                (Some(Ranks::Distinct), "Unpaired"),
                (Some(Ranks::Pairs), "1 or 2 pairs"),
                (Some(Ranks::Trips), "Trips or more"),
            ],
        );
        heading(ui, pos2(x, y + 210.), "Most cards in one suit", 15., TEXT);
        options(
            ui,
            row(227.),
            &mut self.suits,
            [
                (None, "Any suits"),
                (Some(Suits::Distinct), "All different"),
                (Some(Suits::Two), "Two"),
                (Some(Suits::Three), "Three"),
                (Some(Suits::FourPlus), "Four or five"),
            ],
        );
        heading(ui, pos2(x, y + 282.), "Highest card", 15., TEXT);
        options(
            ui,
            row(299.),
            &mut self.high,
            [
                (None, "Any"),
                (Some(High::Ace), "Ace"),
                (Some(High::King), "King"),
                (Some(High::Queen), "Queen"),
                (Some(High::Jack), "Jack"),
                (Some(High::Ten), "Ten"),
                (Some(High::NineOrLower), "9 or less"),
            ],
        );
        let input = editing.as_mut()?;
        let id = Id::unique("public board search");
        let typed = Filter::query_field(
            ui,
            row(353.),
            id,
            input,
            "Any board, or type Ac 7h 2, QQ or 10s",
        );
        ui.ctx()
            .accesskit_node_builder(typed.id, |n| n.set_label("Cards on the board"));
        let query = Query::try_from(input.clone());
        let message = match &query {
            Ok(q) if q.empty() => {
                "Two hearts and two clubs count as two. Trips or more includes a full house and four of a kind."
            }
            Ok(_) => {
                "Find these cards in any order. A means any ace. Ac A needs the ace of clubs and another ace."
            }
            Err(error) => error,
        };
        let color = if query.is_err() { CORAL } else { MUTED };
        paragraph(ui, row(398.), message, color);
        let bottom = r.bottom() - 36.;
        if button(ui, rect(x, bottom, 124., 36.), "Clear board", None) {
            *self = Self::default();
            input.clear();
            TextEdit::store_state(ui.ctx(), id, Default::default());
            return None;
        }
        if button(ui, rect(x + 134., bottom, 94., 36.), "Cancel", None) {
            ui.close();
            return None;
        }
        if let Ok(query) = query {
            preview.draw(ui, r);
            self.query = query;
            if button(
                ui,
                rect(r.right() - 245., bottom, 120., 36.),
                "All filters",
                None,
            ) {
                *editing = None;
            }
            if button(
                ui,
                rect(r.right() - 113., bottom, 113., 36.),
                "Apply",
                Some(MINT),
            ) {
                return Some(true);
            }
        }
        None
    }
}
