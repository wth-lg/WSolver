//! Price the player at this decision. A different seat may hold the
//! example combo on another line, but no other seat's hand is pinned.
use super::super::{Prices, ResultView, Screen, range};
use super::{FULL, Study, bb, contributions, key, name};
use crate::desktop::paint::*;
use chop_solver::equity::combo_index;
use eframe::egui::*;
use std::sync::Arc;

pub(super) struct Review {
    node: usize,
    grid: range::Panel,
    pricing: Screen<([u8; 2], [Prices; 2])>,
}

impl Drop for Review {
    fn drop(&mut self) {
        self.pricing.stop();
    }
}

impl Review {
    pub(super) fn new(study: &Arc<Study>, node: usize, anchor: [u8; 2]) -> Self {
        let mut grid = range::Panel::default();
        grid.open(study, anchor, node, "Back to line");
        Self {
            node,
            grid,
            pricing: Screen::First,
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &Ui,
        row: Rect,
        left: Rect,
        side: Rect,
        board: [u8; 3],
        study: &Arc<Study>,
    ) -> bool {
        if self.pricing.running(
            ui,
            row,
            left.union(side),
            "Comparing moves…",
            "Trying both actions on two samples with this player’s hand fixed",
        ) {
            return false;
        }
        let f = study.plan().start();
        let node = self.node;
        if let Screen::Ready(result) = &self.pricing {
            let (hand, prices) = result.as_ref();
            let n = study.plan().tree().node(node).unwrap();
            let method = if self.grid.targeted {
                "   ·   Line"
            } else {
                ""
            };
            let title = format!(
                "{}   ·   {:?}   ·   {}   ·   {} bb pot{method}",
                FULL[prices[0].actor],
                n.street(),
                name(study.rule()),
                bb(n.committed().iter().sum())
            );
            heading(ui, row.left_center(), &title, 17., TEXT);
            readout(ui, row.with_max_x(row.right() - 321.), "line price", || {
                title.clone()
            });
            if button(ui, row.with_min_x(row.right() - 145.), "Back to line", None) {
                return true;
            }
            if button(
                ui,
                rect(row.right() - 305., row.top(), 152., row.height()),
                "Back to range",
                Some(BLUE),
            ) || key(ui, Key::Escape)
            {
                self.pricing = Screen::First;
                ui.ctx().request_discard("Return to suits");
                return false;
            }
            contributions(ui, left, f, board, n.committed(), n.live_mask());
            ResultView::comparison(ui, side, study, *hand, prices);
            return false;
        }
        if let Screen::Error(e) = std::mem::take(&mut self.pricing) {
            self.grid.failure = Some(e);
        }
        let cards = [&board[..], &f.community()[3..]].concat();
        if !self.grid.show(ui, row, left, side, &cards, study) {
            return true;
        }
        if let Some(pair) = self.grid.take_request() {
            let fit = study.clone();
            let focused = self.grid.targeted;
            self.pricing = Screen::launch(move |stop| {
                let id = combo_index(pair[0], pair[1]) as u16;
                let pair_prices = if focused {
                    fit.line_price_twice(node, id, stop)?
                } else {
                    fit.price_twice(node, id, stop)?
                };
                let values = pair_prices.ok_or("Pricing stopped.")?;
                Ok((pair, values))
            });
            ui.ctx().request_discard("Price a specific hand");
        }
        false
    }
}
