use super::{table::CLASSES, *};
use wsolver::equity::omaha::postflop::navigation::breakdown::{Draw, Row, Strength};

#[derive(Default, PartialEq, Eq, Copy, Clone, Debug)]
pub(super) enum Tab {
    #[default]
    Made,
    Draws,
    Inclusive,
    Blockers,
}

#[derive(PartialEq, Eq, Copy, Clone, Debug)]
pub(super) enum Kind {
    Made(MadeHand),
    Draw(Draw),
    Removal(Strength),
}

impl Kind {
    pub fn matches(self, r: &Row) -> bool {
        match self {
            Self::Made(m) => r.made_hand() == m,
            Self::Draw(d) => r.has_draw(d),
            Self::Removal(s) => r.strength() == s,
        }
    }
}

impl Mix {
    pub(super) fn tabs(&mut self, ui: &Ui, r: Rect) {
        let width = ((r.width() + 6.) / 5.).min(149.);
        let open = button_response(
            ui,
            rect(r.right() - width + 6., r.top(), width - 6., 34.),
            "Select cards",
            None,
        );
        open.widget_info(|| WidgetInfo::labeled(Role::Button, open.enabled(), "Select cards"));
        if open.clicked() || shortcut(ui, Key::C) {
            self.picker = Some(self.filters.cards().to_vec());
            ui.ctx().request_discard("Choose exact cards");
        }
        open.on_hover_text("C · Keep hands that contain specific cards.");
        for (i, (tab, title)) in [
            (Tab::Made, "Made hands"),
            (Tab::Blockers, "Blockers"),
            (Tab::Draws, "Draws"),
            (Tab::Inclusive, "Draw filters"),
        ]
        .into_iter()
        .enumerate()
        {
            if self.board.len() == 5 && i >= 2 {
                break;
            }
            let active = self.tab == tab;
            let b = keyed_button(
                ui,
                rect(r.left() + i as f32 * width, r.top(), width - 6., 34.),
                title,
                active.then_some(BLUE),
                ("range group", tab as u8),
            );
            b.widget_info(|| WidgetInfo::selected(Role::Tab, b.enabled(), active, title));
            if b.clicked() && !active {
                self.tab = tab;
                self.chosen = None;
                self.hand = None;
                ui.ctx().request_discard("Choose a range grouping");
            }
        }
    }

    pub(super) fn groups(&self) -> Vec<(Option<Kind>, &'static str, Group)> {
        let title = if self.filters.active() {
            "Kept hands"
        } else {
            "All hands"
        };
        let mut result = vec![(None, title, self.book.group(|r| self.filters.accepts(r)))];
        let mut add = |key: Kind, title| {
            let group = self
                .book
                .group(|r| self.filters.accepts(r) && key.matches(r));
            if !group.members.is_empty() {
                result.push((Some(key), title, group));
            }
        };
        match self.tab {
            Tab::Made => {
                for (k, name) in CLASSES {
                    add(Kind::Made(k), name)
                }
            }
            Tab::Blockers => {
                for (s, name) in [
                    (Strength::BoardBest, "Board best"),
                    (Strength::Protected, "Best left"),
                    (Strength::BlocksAll, "Blocks all"),
                    (Strength::BlocksSome, "Blocks some"),
                    (Strength::BlocksNone, "Blocks none"),
                ] {
                    add(Kind::Removal(s), name)
                }
            }
            Tab::Draws => {
                for (d, name) in [
                    (Draw::Both, "Both draws"),
                    (Draw::StraightOnly, "Straight only"),
                    (Draw::FlushOnly, "Flush only"),
                    (Draw::Neither, "Neither draw"),
                ] {
                    add(Kind::Draw(d), name)
                }
            }
            Tab::Inclusive => {
                for (d, name) in [
                    (Draw::Straight, "Any straight"),
                    (Draw::Flush, "Any flush"),
                    (Draw::NineOrMoreStraight, "9+ straight cards"),
                    (Draw::ToBoardBest, "To board best"),
                ] {
                    add(Kind::Draw(d), name)
                }
            }
        }
        result
    }

    pub(super) fn hint(&self) -> &'static str {
        use Kind::{Made, Removal};
        match self.chosen {
            Some(Made(MadeHand::Set)) => "Three of a kind made with a pair in your hand.",
            Some(Made(MadeHand::Trips)) => {
                "Three of a kind using at least two of that rank on the board."
            }
            Some(Removal(Strength::BoardBest)) => {
                "These hands make the best five possible on this board."
            }
            Some(Removal(Strength::Protected)) => {
                "Your cards rule out every hand that would beat you now. A tie may still be possible."
            }
            Some(Removal(Strength::BlocksAll)) => {
                "You rule out every way to make the board best. Other hands can still beat you."
            }
            Some(Removal(Strength::BlocksSome)) => {
                "You rule out some ways to make the best hand. At least one remains."
            }
            Some(Removal(Strength::BlocksNone)) => {
                "All ways to make the best hand are still possible."
            }
            Some(Kind::Draw(Draw::Neither)) => {
                "Neither type can improve these hands on the next card. Redraws to the same type are excluded."
            }
            Some(Kind::Draw(Draw::Both)) => {
                "A straight and a flush are both possible on the next card, sometimes on different cards."
            }
            Some(Kind::Draw(Draw::ToBoardBest)) => {
                "One more card can make a straight or flush that matches the new board's best hand."
            }
            Some(Kind::Draw(Draw::NineOrMoreStraight)) => {
                "At least nine different next cards can make a straight. They may not all win."
            }
            _ => match self.tab {
                Tab::Blockers => {
                    "Count ways to make the best five using two private cards. Ignore the opponent’s range."
                }
                Tab::Draws | Tab::Inclusive => {
                    "Draws count new straights or flushes one card away. A completion can still lose."
                }
                Tab::Made => "Hands count by how often they reach this decision.",
            },
        }
    }
}
