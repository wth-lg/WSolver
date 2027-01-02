use super::*;

#[derive(Clone, Copy)]
pub(super) struct Deal {
    pub depth: usize,
    pub index: usize,
    pub card: Option<Card>,
}

impl Preview {
    pub(super) fn on_first(&self) -> bool {
        self.streets
            .last()
            .is_some_and(|d| d.depth == self.past.len())
    }

    pub(super) fn reveal(&mut self, ui: &Ui, head: Rect, area: Rect) {
        let Page::Deal(deal) = &mut self.page else {
            return;
        };
        let previous = self.past.last().unwrap();
        let board = previous.fit.policy().board();
        let node = board.tree().node(deal.index).unwrap();
        let cards = board.cards();
        let turn = cards.len() == 3;
        let heading_text = if turn {
            "Choose the turn"
        } else {
            "Choose the river"
        };
        heading(ui, head.left_center(), heading_text, 20., TEXT);
        if button(
            ui,
            head.with_min_x(head.right() - 155.),
            "Back to line",
            None,
        ) || key(ui, Key::Escape)
        {
            self.page = Page::End(deal.index);
            ui.ctx().request_discard("Keep previous actions");
            return;
        }
        panel(ui, area);
        let b = area.shrink(21.);
        let h = (b.height() * 0.28).clamp(124., 162.);
        let top = b.with_max_y(b.top() + h);
        ui.painter().rect_filled(top, 11, rgb(16, 51, 52));
        let w = ((h - 36.) * 0.72).min((top.width() - 522.) / 5.);
        let at = |i: usize| {
            rect(
                top.left() + 17. + (w + 8.) * i as f32,
                top.top() + 18.,
                w,
                h - 36.,
            )
        };
        for (i, &card_id) in cards.iter().enumerate() {
            card(ui, at(i), card_id);
        }
        let next = at(cards.len());
        outline(ui, next.expand(4.), 11, MINT);
        if let Some(chosen) = deal.card {
            card(ui, next, chosen);
        } else {
            ui.painter()
                .text(next.center(), Align2::CENTER_CENTER, "?", bold(26.), MINT);
        }
        let what = deal
            .card
            .map_or_else(|| "Select a card below".to_string(), |c| card_names(&[c]));
        let pos = pos2(at(5).left() + 25., top.top() + 26.);
        let pot = format!("{} bb in play", amount(node.pots().unwrap().total()));
        heading(ui, pos, &pot, 18., TEXT);
        label(ui, pos + vec2(0., 34.), &what, 16., MINT);
        let live = node.live_mask().count_ones() as usize;
        let rule = self.budget.describe(live, cards.len() + 1);
        let note = format!("{rule}    ·    New bets on this street only");
        label(ui, pos + vec2(0., 69.), &note, 14., MUTED);
        readout(ui, top, "reveal", || {
            format!(
                "{heading_text}. Board {}. {what}. {pot}. {note}",
                card_names(cards)
            )
        });
        if turn
            && live == 2
            && board.line().game().stacks.len() <= 6
            && let Some(c) = deal.card
            && (button(
                ui,
                rect(top.right() - 181., top.top() + 15., 165., 42.),
                "Turn + river",
                None,
            ) || key(ui, Key::T))
        {
            let next = previous
                .fit
                .advance(deal.index, c, self.budget.sizes.levels(2), 20000);
            let next = next.map(|board| {
                use wsolver::table::external::board::{BoardStudy, RoundSetup};
                let turn = RoundSetup {
                    levels: self.budget.sizes.levels(2),
                    config: self.budget.settings(&board).0,
                    moves: vec![],
                };
                let source = BoardStudy::capture_turn(
                    self.source.clone(),
                    &previous.fit,
                    deal.index,
                    self.hand,
                    c,
                    turn,
                );
                (board, source)
            });
            self.joint = Some(Box::new(joint::Session::new(
                ui.ctx(),
                next,
                self.budget,
                self.hand,
            )));
            ui.ctx().request_discard("Preview both streets");
            return;
        }
        let grid = b.with_min_y(top.bottom() + 16.);
        let mut used = cards.to_vec();
        used.extend(deal.card);
        if let Some(c) = picker::select(ui, grid, &used, &self.hand) {
            deal.card = Some(c);
            ui.ctx().request_discard("Select the next public card");
        }
        let go = rect(head.right() - 324., head.top(), 159., head.height());
        let label = if turn { "Solve turn" } else { "Solve river" };
        let train = if turn {
            "Practice turn"
        } else {
            "Practice river"
        };
        let practice = deal.card.is_some()
            && (button(
                ui,
                rect(head.right() - 673., head.top(), 159., head.height()),
                train,
                None,
            ) || key(ui, Key::P));
        if let Some(c) = deal.card
            && (button(ui, go, label, Some(MINT)) || key(ui, Key::S) || practice)
        {
            let study = previous
                .fit
                .advance(deal.index, c, self.budget.sizes.levels(live), 20000);
            self.streets.push(*deal);
            self.page = match study {
                Ok(b) => Page::run(b, self.budget, practice),
                Err(e) => Page::Error(e.into()),
            };
            ui.ctx().request_discard("Open the next street");
        }
    }
}
