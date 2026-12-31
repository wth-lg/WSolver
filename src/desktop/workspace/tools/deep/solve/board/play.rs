use super::*;

impl Preview {
    pub(super) fn undo(&mut self) -> Page {
        if self.on_first() {
            return Page::Deal(self.streets.pop().unwrap());
        }
        self.past
            .pop()
            .map_or(Page::Pick, |s| Page::Review(Box::new(s)))
    }
    pub(super) fn follow(&mut self, index: usize) {
        let Page::Review(s) = std::mem::replace(&mut self.page, Page::Pick) else {
            unreachable!()
        };
        let fit = s.fit.clone();
        let count = s.prices.draws;
        let ended = fit
            .policy()
            .board()
            .tree()
            .node(index)
            .unwrap()
            .actor()
            .is_none();
        self.past.push(*s);
        self.page = if ended {
            Page::End(index)
        } else {
            Page::calculate(move |stop, report| {
                report("Pricing the next player’s choices".into());
                Study::price(fit, index, count, stop)
            })
        };
    }
}

impl Study {
    pub(super) fn end(&self, ui: &Ui, head: Rect, area: Rect, index: usize) -> bool {
        let policy = self.fit.policy();
        let board = policy.board();
        let n = board.line().game().stacks.len();
        let node = board.tree().node(index).unwrap();
        let pots = node.pots().unwrap();
        let live = node.live_mask();
        let ended = live.count_ones() == 1;
        let summary = if ended {
            format!("{} wins", seat(n, live.trailing_zeros() as usize))
        } else {
            "Betting complete".into()
        };
        heading(ui, head.left_center(), &summary, 20., TEXT);
        let mid = area.left() + area.width() * 0.47;
        let left = area.with_max_x(mid - 6.);
        let right = area.with_min_x(mid + 6.);
        panel(ui, left);
        panel(ui, right);
        let b = left.shrink(26.);
        let at = |y| b.min + vec2(0., y);
        let title = format!("{} bb in the pot", amount(pots.total()));
        heading(ui, at(22.), &title, 25., MINT);
        let w = (b.width() / 5. - 8.).min(76.);
        for (j, &c) in board.cards().iter().enumerate() {
            card(
                ui,
                rect(b.left() + j as f32 * (w + 8.), b.top() + 68., w, w * 1.4),
                c,
            );
        }
        let y = 68. + w * 1.4;
        let river = board.cards().len() == 5;
        let note = if let Some((owner, excess)) = pots.uncalled {
            format!(
                "{} gets {} bb back. This amount was never called.",
                seat(n, owner),
                amount(excess)
            )
        } else if ended {
            "No one else can win the hand.".into()
        } else if river {
            "Betting is over. The winning hand depends on the private cards at showdown.".into()
        } else {
            format!(
                "{} players still in. This street’s prices assume the remaining cards come without more bets.",
                live.count_ones()
            )
        };
        paragraph(ui, b.with_min_y(b.top() + y + 34.), &note, TEXT);
        readout(ui, b, "board end", || {
            format!(
                "{summary}. {title}. Board {}. {note}",
                card_names(board.cards())
            )
        });
        let r = right.shrink(26.);
        heading(ui, r.min + vec2(0., 12.), "How you got here", 18., TEXT);
        let actions = policy.actions(index).unwrap();
        let mut p = board.tree().root();
        let mut lines = Vec::new();
        for &(actor, action) in &actions {
            lines.push(format!(
                "{}    ·    {}",
                seat(n, actor),
                prices::name(p, action)
            ));
            p = p.play(actor, action).unwrap();
        }
        let height = ((r.height() - 108.) / lines.len() as f32).clamp(22., 52.);
        for (i, line) in lines
            .iter()
            .rev()
            .take(((r.height() - 95.) / height) as usize)
            .rev()
            .enumerate()
        {
            label(
                ui,
                r.min + vec2(0., 64. + height * i as f32),
                line,
                15.,
                TEXT,
            );
        }
        readout(ui, r, "recent betting", || {
            format!("How you got here. {}.", lines.join(". "))
        });
        let stacks = &board.line().game().stacks;
        let can_act = stacks
            .iter()
            .enumerate()
            .filter(|&(s, &stack)| live & (1 << s) != 0 && node.committed()[s] < stack)
            .count();
        if ended || river || can_act < 2 {
            return false;
        }
        let go = if board.cards().len() == 3 {
            "Choose turn"
        } else {
            "Choose river"
        };
        button(ui, r.with_min_y(r.bottom() - 43.), go, Some(MINT)) || key(ui, Key::N)
    }
}
