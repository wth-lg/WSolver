//! Count public ranks and suits at one point in the replay.
mod query;
use super::*;
use query::Query;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Ranks {
    Distinct,
    Pairs,
    Trips,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Suits {
    Distinct,
    Two,
    Three,
    FourPlus,
}

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Board {
    ranks: Option<Ranks>,
    suits: Option<Suits>,
    #[serde(default, skip_serializing_if = "Query::empty")]
    query: Query,
}

impl Board {
    pub(super) fn empty(&self) -> bool {
        self.ranks.is_none() && self.suits.is_none() && self.query.empty()
    }

    pub(super) fn matches(&self, cards: &[String]) -> bool {
        if self.empty() {
            return true;
        }
        if cards.is_empty() {
            return false;
        }
        let mut ranks = [0u8; 13];
        let mut suits = [0u8; 4];
        let mut present = 0;
        for name in cards {
            let Ok(c) = parse_card(name) else {
                return false;
            };
            present |= 1u64 << c;
            ranks[rank(c) as usize] += 1;
            suits[suit(c) as usize] += 1;
        }
        self.query.matches(&ranks, present)
            && self.ranks.is_none_or(|r| {
                r == match ranks.into_iter().max().unwrap() {
                    1 => Ranks::Distinct,
                    2 => Ranks::Pairs,
                    _ => Ranks::Trips,
                }
            })
            && self.suits.is_none_or(|s| {
                s == match suits.into_iter().max().unwrap() {
                    1 => Suits::Distinct,
                    2 => Suits::Two,
                    3 => Suits::Three,
                    _ => Suits::FourPlus,
                }
            })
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
        if self.query.empty() {
            format!("Board · {}", self.label())
        } else if self.ranks.is_some() || self.suits.is_some() {
            format!("Board · {} + texture", self.query.text)
        } else {
            self.cards_label()
        }
    }

    pub(super) fn label(&self) -> String {
        let ranks = self.ranks.map(|r| match r {
            Ranks::Distinct => "Unpaired",
            Ranks::Pairs => "One or two pairs",
            Ranks::Trips => "Trips or more",
        });
        let suits = self.suits.map(|s| match s {
            Suits::Distinct => "All suits different",
            Suits::Two => "2 of a suit",
            Suits::Three => "3 of a suit",
            Suits::FourPlus => "4+ of a suit",
        });
        [ranks, suits]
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
            row(88.),
            street,
            [
                (None, "Any street"),
                (Some(Street::Flop), "Flop"),
                (Some(Street::Turn), "Turn"),
                (Some(Street::River), "River"),
            ],
        );
        heading(ui, pos2(x, y + 150.), "Repeated ranks", 15., TEXT);
        options(
            ui,
            row(169.),
            &mut self.ranks,
            [
                (None, "Any ranks"),
                (Some(Ranks::Distinct), "Unpaired"),
                (Some(Ranks::Pairs), "1 or 2 pairs"),
                (Some(Ranks::Trips), "Trips or more"),
            ],
        );
        heading(ui, pos2(x, y + 232.), "Most cards in one suit", 15., TEXT);
        options(
            ui,
            row(252.),
            &mut self.suits,
            [
                (None, "Any suits"),
                (Some(Suits::Distinct), "All different"),
                (Some(Suits::Two), "Two"),
                (Some(Suits::Three), "Three"),
                (Some(Suits::FourPlus), "Four or five"),
            ],
        );
        paragraph(
            ui,
            row(303.),
            "Two hearts and two clubs count as two. Trips or more includes a full house and four of a kind.",
            MUTED,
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
