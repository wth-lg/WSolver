//! Count public ranks and suits at one point in the replay.
use super::*;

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
}

impl Board {
    pub(super) fn empty(&self) -> bool {
        self.ranks.is_none() && self.suits.is_none()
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
        for name in cards {
            let Ok(c) = parse_card(name) else {
                return false;
            };
            ranks[rank(c) as usize] += 1;
            suits[suit(c) as usize] += 1;
        }
        self.ranks.is_none_or(|r| {
            r == match ranks.into_iter().max().unwrap() {
                1 => Ranks::Distinct,
                2 => Ranks::Pairs,
                _ => Ranks::Trips,
            }
        }) && self.suits.is_none_or(|s| {
            s == match suits.into_iter().max().unwrap() {
                1 => Suits::Distinct,
                2 => Suits::Two,
                3 => Suits::Three,
                _ => Suits::FourPlus,
            }
        })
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
        editing: &mut bool,
    ) -> Option<bool> {
        use controls::options;
        let (_, r) = ui.allocate_space(vec2(500., 412.));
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
        let bottom = r.bottom() - 36.;
        if button(ui, rect(x, bottom, 124., 36.), "Clear board", None) {
            *self = Self::default();
        }
        if button(
            ui,
            rect(r.right() - 245., bottom, 120., 36.),
            "All filters",
            None,
        ) {
            *editing = false;
        }
        button(
            ui,
            rect(r.right() - 113., bottom, 113., 36.),
            "Apply",
            Some(MINT),
        )
        .then_some(true)
    }
}
