//! One round uses one fixed public decision and its two fixed samples.
use super::{Hand, Node, Outcome, class, label_for};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::hash::{BuildHasher, RandomState};

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Page {
    Ask,
    Answer,
    Summary,
    Review(usize),
}

impl Hand {
    fn length(&self) -> usize {
        self.drill.eligible().len().min(5)
    }

    // A display draw only. Solver and price samples keep their fixed seeds.
    fn advance(&mut self) {
        let u = (RandomState::new().hash_one(()) >> 11) as f64 / (1_u64 << 53) as f64;
        let seen: Vec<_> = self.history.iter().map(|p| p.0).collect();
        if let Some(next) = self.drill.draw(u, &seen) {
            self.hand = next;
            self.page = Page::Ask;
        } else {
            self.page = Page::Summary;
        }
    }

    fn progress(&self, ui: &Ui, row: Rect) {
        let n = self.length();
        let i = match self.page {
            Page::Ask => self.history.len() + 1,
            Page::Answer => self.history.len(),
            Page::Review(index) => index + 1,
            Page::Summary => return,
        };
        let label = if matches!(self.page, Page::Review(_)) {
            "Review"
        } else {
            "Hand"
        };
        let text = format!("{label} {i} of {n}");
        let place = row
            .with_min_x(row.left() + 218.)
            .with_max_x(row.left() + 346.);
        heading(ui, place.left_center(), &text, 15., MUTED);
        readout(ui, place, "hand number", || text.clone());
        for j in 0..n {
            let track = rect(
                place.right() + j as f32 * 41.,
                place.center().y - 3.,
                35.,
                6.,
            );
            let fill = if j + 1 == i {
                MINT
            } else if j < i {
                BLUE
            } else {
                LINE
            };
            ui.painter().rect_filled(track, 3, fill);
        }
    }

    /// Return the selected hand only for an explicit return to the study.
    pub(super) fn round(
        &mut self,
        ui: &Ui,
        row: Rect,
        r: Rect,
        node: Node<'_>,
        selected: usize,
    ) -> Option<usize> {
        if self.page == Page::Summary {
            self.summary(ui, r, node);
            return None;
        }
        self.progress(ui, row);
        self.show(ui, r, node, selected);
        if matches!(self.page, Page::Ask | Page::Summary) {
            return None;
        }
        let foot = r.with_min_y(r.bottom() - 40.);
        if button(
            ui,
            foot.with_max_x(foot.center().x - 5.),
            "Study this hand",
            None,
        ) {
            return Some(self.hand);
        }
        let done = self.history.len() >= self.length();
        let name = if self.page != Page::Answer {
            "Back to results"
        } else if done {
            "See results"
        } else {
            "Next hand"
        };
        if button(ui, foot.with_min_x(foot.center().x + 5.), name, Some(MINT)) {
            if done {
                self.page = Page::Summary;
            } else {
                self.advance();
            }
            ui.ctx().request_discard("Next practice step");
        }
        None
    }

    fn summary(&mut self, ui: &Ui, b: Rect, node: Node<'_>) {
        let at = |y| b.min + vec2(0., y);
        heading(ui, at(12.), "Your round", 23., TEXT);
        let count = |o| self.history.iter().filter(|(_, g)| g.outcome == o).count();
        let result = format!(
            "{} ahead   ·   {} to revisit   ·   {} too close",
            count(Outcome::Ahead),
            count(Outcome::Behind),
            count(Outcome::Unresolved)
        );
        heading(ui, at(47.), &result, 17., MINT);
        let help = "Open any hand to see both estimates. Close choices are ungraded.";
        paragraph(ui, b.with_min_y(at(71.).y), help, MUTED);
        readout(ui, b.with_max_y(at(110.).y), "summary", || {
            format!("Your round. {result}. {help}")
        });
        for (i, &(h, g)) in self.history.iter().enumerate() {
            let (tag, ink) = match g.outcome {
                Outcome::Ahead => ("Ahead", MINT),
                Outcome::Behind => ("Revisit", GOLD),
                Outcome::Unresolved => ("Too close", BLUE),
            };
            let line = rect(b.left(), at(118. + 48. * i as f32).y, b.width(), 42.);
            let a = label_for(node, g.chosen);
            let click = hit(ui, line, ("review grade", i));
            ui.painter()
                .rect_filled(line, 8, if click.hovered() { LINE } else { WELL });
            if click.has_focus() {
                outline(ui, line, 8, TEXT);
            }
            heading(ui, line.left_center() + vec2(12., 0.), class(h), 16., TEXT);
            label(ui, line.left_center() + vec2(78., 0.), &a, 15., TEXT);
            right(
                ui,
                line.right_center() - vec2(14., 0.),
                format!("{tag}   ›"),
                15.,
                ink,
            );
            click.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    true,
                    format!("Review hand {}. {}. {a}. {tag}.", i + 1, class(h)),
                )
            });
            if click.clicked() {
                self.hand = h;
                self.page = Page::Review(i);
                ui.ctx().request_discard("Review the saved answer");
                return;
            }
        }
        let next = b.with_min_y(b.bottom() - 40.);
        label(
            ui,
            next.left_center(),
            "Same spot and price samples",
            14.,
            MUTED,
        );
        if button(
            ui,
            next.with_min_x(next.right() - 164.),
            "New round",
            Some(MINT),
        ) {
            self.history.clear();
            self.advance();
            ui.ctx().request_discard("Start another round");
        }
    }
}
