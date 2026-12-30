//! Price the whole range once. Changing the selection just reads a row.
mod hands;
use super::super::super::{Grid, Screen, rate};
use super::{FULL, Moves, Prices, Study, grouped};
use crate::desktop::{
    model::{class, class_index},
    paint::*,
};
use eframe::egui::*;
use std::sync::Arc;
use wsolver::table::sampled::chart::Row;

#[derive(Default)]
pub(super) struct Panel {
    prices: Screen<Prices>,
    other: Screen<Prices>,
    node: usize,
    pub(super) targeted: bool,
    selected: usize,
    back: &'static str,
    visible: bool,
    focus: bool,
    specific: bool,
    request: Option<[u8; 2]>,
    pub(super) failure: Option<String>,
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.prices.stop();
        self.other.stop();
    }
}

impl Panel {
    pub(super) fn close(&mut self) {
        self.visible = false;
    }
    pub(super) fn take_request(&mut self) -> Option<[u8; 2]> {
        self.request.take()
    }
    pub(super) fn open(
        &mut self,
        study: &Arc<Study>,
        hand: [u8; 2],
        node: usize,
        back: &'static str,
    ) {
        self.back = back;
        if node != self.node {
            self.other = Screen::First;
            self.targeted = false;
            self.node = node;
        }
        self.selected = class_index(hand);
        self.visible = true;
        self.focus = true;
        self.specific = false;
        self.failure = None;
        if !matches!(&self.prices, Screen::Ready(p) if p.node==node) {
            let study = study.clone();
            self.prices = Screen::launch(move |stop| {
                study
                    .prices(node, None, study.budgets().range, stop)?
                    .ok_or("Pricing stopped.".into())
            });
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &Ui,
        row: Rect,
        left: Rect,
        side: Rect,
        board: &[u8],
        study: &Arc<Study>,
    ) -> bool {
        if !self.visible {
            return false;
        }
        let area = left.union(side);
        if self.prices.running(
            ui,
            row,
            area,
            "Pricing all hands…",
            "Checking the same bets over the acting player’s range",
        ) {
            return true;
        }
        if button(ui, row.with_min_x(row.right() - 142.), self.back, None) {
            self.visible = false;
            ui.ctx().request_discard("Return to the hand");
            return true;
        }
        if self.node != 0 {
            let alternate = if self.targeted {
                "Use street sample"
            } else {
                "Use line sample"
            };
            if button(
                ui,
                rect(row.right() - 478., row.top(), 172., row.height()),
                alternate,
                Some(MINT),
            ) {
                self.targeted = !self.targeted;
                self.failure = None;
                std::mem::swap(&mut self.prices, &mut self.other);
                if !matches!(self.prices, Screen::Ready(_)) {
                    let study = study.clone();
                    let node = self.node;
                    let focused = self.targeted;
                    self.prices = Screen::launch(move |stop| {
                        let result = if focused {
                            study.line_prices(node, None, study.line_budgets().0, stop)?
                        } else {
                            study.prices(node, None, study.budgets().range, stop)?
                        };
                        result.ok_or("Sampling stopped.".into())
                    });
                }
                ui.ctx().request_discard("Change how deals are sampled");
                return true;
            }
        }
        let Screen::Ready(prices) = &self.prices else {
            if let Screen::Error(message) = &self.prices {
                panel(ui, area);
                paragraph(ui, area.shrink(22.), message, CORAL);
                readout(ui, area, "range error", || message.clone());
            }
            return true;
        };
        if button(
            ui,
            rect(row.right() - 298., row.top(), 148., row.height()),
            if self.specific {
                "See averages"
            } else {
                "Choose suits"
            },
            Some(BLUE),
        ) {
            self.specific = !self.specific;
            self.focus = true;
            self.failure = None;
            ui.ctx().request_discard("Change hand detail");
        }
        let sampling = if self.node == 0 {
            ""
        } else if self.targeted {
            "   ·   Line"
        } else {
            "   ·   Street"
        };
        let title = format!(
            "{} range   ·   {} fresh deals{sampling}",
            FULL[prices.actor],
            grouped(u64::from(prices.interval.accepted))
        );
        heading(ui, row.left_center(), &title, 18., TEXT);
        readout(ui, row.with_max_x(row.left() + 434.), "range count", || {
            title.clone()
        });
        panel(ui, left);
        let b = left.shrink(17.);
        let m = Moves::new(prices);
        let wager = m.wager(study, prices);
        heading(ui, b.min + vec2(0., 11.), m.left, 16., m.first);
        right(ui, b.right_top() + vec2(0., 11.), &wager, 16., m.second);
        let grid = Grid {
            actions: &prices.actions,
            focus: std::mem::take(&mut self.focus),
            pool: None,
        };
        let previous = self.selected;
        grid.draw(
            ui,
            b.with_min_y(b.top() + 36.).with_max_y(b.bottom() - 49.),
            &mut self.selected,
            |i| prices.classes[i].conditional.as_ref()?.mix.as_deref(),
        );
        let tip = "Use the arrow keys to explore. A blank bar means no supported mix here.";
        paragraph(ui, b.with_min_y(b.bottom() - 38.), tip, MUTED);
        readout(ui, b.with_min_y(b.bottom() - 43.), "explore range", || {
            format!("{}, {wager}. {tip}", m.left)
        });
        panel(ui, side);
        let b = side.shrink(20.);
        for (i, c) in board.iter().copied().enumerate() {
            card(ui, rect(b.left() + i as f32 * 44., b.top(), 39., 55.), c);
        }
        let hand = class(self.selected);
        let kind = match (self.selected / 13).cmp(&(self.selected % 13)) {
            std::cmp::Ordering::Equal => "Pocket pair",
            std::cmp::Ordering::Less => "Same suit",
            std::cmp::Ordering::Greater => "Different suits",
        };
        heading(
            ui,
            b.min + vec2(17. + 44. * board.len() as f32, 14.),
            &hand,
            22.,
            TEXT,
        );
        label(
            ui,
            b.min + vec2(17. + 44. * board.len() as f32, 41.),
            kind,
            14.,
            MUTED,
        );
        readout(ui, b.with_max_y(b.top() + 58.), "range board", || {
            format!(
                "{:?} {}. {hand}. {kind}.",
                study.plan().start().street(),
                card_names(board)
            )
        });
        if self.specific {
            if self.selected != previous {
                self.failure = None;
            }
            self.request = hands::choose(
                ui,
                b.with_min_y(b.top() + 72.),
                prices,
                study,
                self.selected,
                self.failure.as_deref(),
            );
            return true;
        }
        let h = ((b.height() - 123.) * 0.5).clamp(150., 207.);
        summary(
            ui,
            rect(b.left(), b.top() + 70., b.width(), h - 10.),
            &hand,
            &prices.classes[self.selected],
            m,
        );
        summary(
            ui,
            rect(b.left(), b.top() + 70. + h, b.width(), h - 10.),
            "All hands",
            &prices.total,
            m,
        );
        let note = if self.node == 0 {
            "Net bb includes preflop. Each hand counts in proportion to how often it reaches this decision."
        } else if self.targeted {
            "The line sample favors hands that took these moves. It keeps the original strategy. Net includes earlier bets."
        } else {
            "The street sample weights deals by earlier moves. Try the line sample if few effective deals remain."
        };
        let below = b.with_min_y(b.top() + 72. + h * 2.);
        paragraph(ui, below, note, MUTED);
        readout(ui, below, "range weighting", || note.into());
        true
    }
}

fn summary(ui: &Ui, r: Rect, title: &str, row: &Row, m: Moves) {
    ui.painter().rect_filled(r, 10, WELL);
    let b = r.shrink2(vec2(14., 9.));
    let at = |y| b.min + vec2(0., y);
    let end = |y| b.right_top() + vec2(0., y);
    let seen = format!("{} of {} combos trained", row.trained, row.combos);
    heading(ui, at(11.), title, 17., TEXT);
    right(ui, end(11.), &seen, 14., MUTED);
    let Some(c) = &row.conditional else {
        let note = if row.combos == 0 {
            "No legal combinations in this starting range."
        } else {
            "No fresh deals reached this choice with these cards."
        };
        paragraph(ui, b.with_min_y(at(39.).y), note, GOLD);
        readout(ui, r, ("summary", title), || {
            format!("{title}. {seen}. {note}")
        });
        return;
    };
    let action = |i: usize| c.mix.as_ref().map_or("—".into(), |m| rate(m[i]));
    let check = format!(
        "{}   {}   {:+.3}",
        m.left,
        action(0),
        c.values[0].ticks / 2.
    );
    let wager = format!(
        "{}   {}   {:+.3}",
        m.right,
        action(1),
        c.values[1].ticks / 2.
    );
    heading(ui, at(42.), &check, 15., m.first);
    right(ui, end(42.), &wager, 15., m.second);
    let gap = c.difference(1, 0).unwrap();
    let error = gap
        .standard_error
        .map_or("—".into(), |e| format!("{:.3}", e / 2.));
    let diff = format!("{}   {:+.3} bb    ·    SE {error}", m.gap, gap.ticks / 2.);
    label(ui, at(71.), &diff, 14., TEXT);
    let limited = c.prefix_fallback + c.actor_fallback + c.suffix_fallback > 0
        || c.effective_samples < 200.
        || gap.standard_error.is_none();
    let fallback = c.prefix_fallback + c.actor_fallback + c.suffix_fallback > 0;
    let coverage = if fallback {
        "Limited support · fallback"
    } else if limited {
        "Limited support"
    } else {
        "Full support"
    };
    let note = format!(
        "{} of range   ·   {:.0} effective   ·   {coverage}",
        rate(c.share),
        c.effective_samples
    );
    label(
        ui,
        at(b.height() - 12.),
        &note,
        if fallback { 12. } else { 14. },
        if limited { GOLD } else { MUTED },
    );
    readout(ui, r, ("summary", title), || {
        format!("{title}. {seen}. {check}. {wager}. {diff}. {note}.")
    });
}
