//! The practice entry never draws the report or exposes its action values.
use super::super::practice::{cards, repeating};
use super::{Comparison, Status, deal, session};
use crate::desktop::paint::*;
use eframe::egui::*;

impl Comparison {
    pub(super) fn playable_flops(&self) -> impl Iterator<Item = [u8; 3]> + '_ {
        self.practice.batch().reports[self.paths[self.active]]
            .rows
            .iter()
            .filter(|row| {
                self.filters.current.matches(&row.flop) && matches!(row.status, Status::Complete(_))
            })
            .map(|row| row.flop.cards)
    }
    pub(super) fn setup(&mut self, ui: &Ui, r: Rect) -> Option<[u8; 3]> {
        let at = |x, y| r.min + vec2(x, y);
        let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
        let info = self.filters.label();
        self.filters.control(ui, area(737., 119., 153., 38.));
        let bounds = area(0., 119., 722., 38.);
        deal::fit(ui, bounds, &info, 16., TEXT);
        readout(ui, bounds, "practice filters", || info.clone());

        let Ok(source) = session::pool(self) else {
            let title = if self.filters.scope.chance == 0. {
                "No possible flops match these filters."
            } else {
                "No saved hands match this selection."
            };
            let hint = if self.filters.exact() {
                "You can study these cards separately or clear the filters to practice saved hands."
            } else {
                "Try different cards or clear the filters to see the saved flops."
            };
            heading(ui, at(0., 265.), title, 23., TEXT);
            label(ui, at(0., 304.), hint, 16., MUTED);
            readout(ui, area(0., 230., 720., 95.), "empty practice", || {
                format!("{title} {hint}")
            });
            if button(ui, area(0., 353., 185., 46.), "Clear filters", Some(MINT)) && !repeating(ui)
            {
                self.filters.clear(ui);
            }
            return self.filters.preview(ui, area(0., 440., 890., 94.));
        };
        let support = source.support();
        let first = self.first();
        let bet = self.pot / 2.;
        let (who, what) = match self.active {
            0 => ("Button", format!("{first} bets {bet} bb. Call or fold?")),
            1 => (first, format!("You act first. Check or bet {bet} bb?")),
            2 => ("Button", format!("{first} checks. Check or bet {bet} bb?")),
            _ => (
                first,
                format!("You check. Button bets {bet} bb. Call or fold?"),
            ),
        };
        let faced = matches!(self.active, 0 | 3);
        let pot = self.pot + if faced { bet } else { 0. };
        let decision = if faced {
            format!(
                "Pot {pot} bb    ·    {bet} bb to call    ·    {} bb after calling",
                pot + bet
            )
        } else {
            format!("Pot {pot} bb    ·    You can check for free")
        };
        let playing = format!("Your seat    ·    {who}");
        let intro = area(0., 173., 890., 134.);
        ui.painter().rect_filled(intro, 14, rgb(18, 48, 52));
        outline(ui, intro, 14, rgb(36, 78, 81));
        heading(ui, at(23., 200.), &playing, 16., MINT);
        heading(ui, at(23., 239.), &what, 24., TEXT);
        label(ui, at(23., 277.), &decision, 17., TEXT);
        readout(ui, intro, "cash question", || {
            format!("{playing}. {what} {decision}")
        });

        let total = support.boards;
        let cards_title = format!(
            "{} saved flop{}    ·    {} board–hand pairs",
            total,
            if total == 1 { "" } else { "s" },
            super::super::flop::count(support.hands)
        );
        heading(ui, at(0., 343.), &cards_title, 19., TEXT);
        let coverage = self
            .data
            .report(self.paths[self.active], |f| self.filters.current.matches(f))
            .expect("checked decision")
            .covered_mass;
        let reach = format!(
            "{:.5}% of matching flop deals",
            100. * coverage / self.filters.scope.chance
        );
        right(ui, at(890., 343.), &reach, 15., MUTED);
        readout(ui, area(0., 322., 890., 40.), "practice boards", || {
            format!("{cards_title}. {reach}.")
        });
        for (i, cards_key) in self.playable_flops().enumerate() {
            let board = self.board(cards_key);
            let x = i as f32 * 166.;
            let tile = area(x, 370., 154., 83.);
            ui.painter().rect_filled(tile, 10, WELL);
            cards(ui, at(x + 12., 381.), &board.cards, 40.);
            readout(ui, tile, ("practice board", i), || card_names(&board.cards));
        }
        if total > 1 {
            for (i, mode) in ["By reach", "Rotate flops"].into_iter().enumerate() {
                let selected = self.rotate == (i == 1);
                let btn = keyed_button(
                    ui,
                    area(685., 370. + i as f32 * 45., 205., 38.),
                    mode,
                    selected.then_some(BLUE),
                    ("cash draw", i),
                );
                btn.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, mode));
                if !selected && btn.clicked() && !repeating(ui) {
                    self.rotate = i == 1;
                    ui.ctx().request_discard("Change practice draw order");
                    return None;
                }
            }
        }
        let chance = if total == 1 {
            "Only this saved flop matches. Your hand is drawn from this seat’s range at the decision."
        } else if self.rotate {
            "Play each flop once before it repeats. For each hand, both ranges and the previous moves still matter."
        } else {
            "Each flop’s weight depends on its chance of being dealt and how often play reaches this decision."
        };
        let how = "Choose a move or press 1 or 2. You’ll see the answer right away.";
        let scope = "These flops only. Hands can repeat. No rake, raises or saved scores.";
        label(ui, at(0., 486.), chance, 16., TEXT);
        label(ui, at(0., 539.), how, 16., TEXT);
        label(ui, at(0., 570.), scope, 15., MUTED);
        readout(ui, area(0., 463., 666., 133.), "how to practice", || {
            format!("{chance} {how} {scope}")
        });
        self.offer(ui, area(685., 522., 205., 61.));
        None
    }
}
