//! Compare keeping fewer bets at the prices of the displayed strategy.
mod changes;
mod detail;
mod retrain;
use super::*;
use crate::desktop::deal;
use wsolver::three::physical::sizing::{Menu, Review, Row};

pub(super) fn available(a: &Analysis) -> bool {
    a.decision.rates.is_some()
        && a.actions.iter().any(|m| matches!(m, Action::RaiseTo(_)))
        && a.decision.hands.iter().all(|h| h.lock.is_none())
}

pub(super) enum Exit {
    Stay,
    Back,
    Review(wsolver::three::physical::lock::Rule),
}

pub(super) struct Page {
    review: Review,
    selected: usize,
    hands: Option<changes::Table>,
    study: Study,
    menu: Menu,
    run: Option<retrain::Run>,
    comparing: bool,
}

fn amounts(row: &Row) -> String {
    list(&row.sizes)
}
fn list(sizes: &[u32]) -> String {
    if sizes.is_empty() {
        return "None".into();
    }
    sizes
        .iter()
        .copied()
        .map(bb)
        .collect::<Vec<_>>()
        .join("  ·  ")
}

fn value(ticks: f64) -> String {
    if ticks != 0. && ticks.abs() < 0.01 {
        return if ticks > 0. {
            "<0.0001".into()
        } else {
            "≈ 0".into()
        };
    }
    deal::bb(ticks / 100.)
}

impl Page {
    pub(super) fn new(
        ui: &Ui,
        review: Review,
        menu: Menu,
        source: &Study,
        solution: &Solution,
    ) -> Self {
        // The displayed profile and the current action prices stay alive while
        // comparing. Its traversal buffers were released after reading the row.
        let p = &solution.profile;
        let held = p.game().profile_bytes() + (p.analysis_bytes() - p.evaluation_bytes());
        let mut study = source.clone();
        study.memory_mib = source.memory_mib.saturating_sub(held.div_ceil(1 << 20));
        let keep = usize::from(review.rows.len() > 2);
        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(format!("Keep {keep}"))));
        let mut p = Self {
            review,
            selected: 0,
            hands: None,
            study,
            menu,
            run: None,
            comparing: false,
        };
        p.choose(keep);
        p
    }
    fn choose(&mut self, k: usize) {
        if self.review.rows[self.selected].sizes.len() != k {
            self.run = None;
        }
        self.selected = self
            .review
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.sizes.len() == k)
            .min_by(|(_, a), (_, b)| a.loss.total_cmp(&b.loss))
            .unwrap()
            .0;
    }
    pub(super) fn show(
        &mut self,
        ui: &Ui,
        r: Rect,
        gap: f32,
        step: &Step,
        node: Node<'_>,
        a: &Analysis,
    ) -> Exit {
        if self.comparing
            && let Some(run) = &mut self.run
        {
            match run.show(ui, r, step, node, self.study.memory_mib, &self.menu) {
                Exit::Back => {
                    self.comparing = false;
                    if !run.finished() {
                        self.run = None;
                    }
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Re-solve")));
                    ui.ctx().request_discard("Return to the local prices");
                }
                next => return next,
            }
            return Exit::Stay;
        }
        if let Some(t) = &mut self.hands {
            if t.show(ui, r, step, node, &self.review.rows[self.selected]) {
                self.hands = None;
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Affected hands")));
                ui.ctx().request_discard("Return to the selected bets");
            }
            return Exit::Stay;
        }
        let main = r.with_max_x(r.left() + r.width() * 0.58);
        let side = r.with_min_x(main.right() + gap);
        panel(ui, main);
        panel(ui, side);
        let l = main.shrink(18.);
        let r = side.shrink(18.);
        let (x, y) = (l.left(), l.top());
        let bets = node.bets().iter().all(|&b| b == 0);
        let title = if bets {
            "Which bets matter?"
        } else {
            "Which raises matter?"
        };
        heading(ui, pos2(x, y + 18.), title, 23., TEXT);
        for (i, &c) in step.board.iter().rev().enumerate() {
            card(ui, rect(l.right() - 32. - i as f32 * 38., y, 32., 45.), c);
        }
        let context = if step.id == 0 {
            format!("Seat {} to act   ·   {}", self.review.seat + 1, step.label)
        } else {
            format!("Seat {} after {}", self.review.seat + 1, step.label)
        };
        deal::fit(
            ui,
            rect(x, y + 40., l.width() - 194., 24.),
            &context,
            15.,
            BLUE,
        );
        readout(ui, l.with_max_y(y + 64.), "sizes title", || {
            format!("{title} {context}. Board {}", card_names(&step.board))
        });
        let max = self.review.rows.last().unwrap().sizes.len();
        let w = ((l.width() + 7.) / (max + 1) as f32).min(122.);
        for n in 0..=max {
            let active = self.review.rows[self.selected].sizes.len() == n;
            if button(
                ui,
                rect(x + w * n as f32, y + 78., w - 7., 36.),
                &format!("Keep {n}"),
                active.then_some(MINT),
            ) {
                self.choose(n);
                ui.ctx().request_discard("Change size count");
            }
        }
        let keep = if bets {
            "Checking stays available."
        } else {
            "Folding and calling stay available."
        };
        label(ui, pos2(x, y + 138.), keep, 14., MUTED);
        let chance = format!("Here on {} of deals", frequency(self.review.probability));
        right(ui, pos2(l.right(), y + 138.), &chance, 14., MUTED);
        readout(
            ui,
            rect(x, y + 122., l.width(), 31.),
            "kept actions",
            || format!("{keep} {chance}"),
        );
        let header = if bets { "Bets (bb)" } else { "Raise to (bb)" };
        heading(ui, pos2(x + 12., y + 176.), header, 14., MUTED);
        right(
            ui,
            pos2(x + l.width() * 0.728, y + 176.),
            "Avg loss (bb)",
            14.,
            MUTED,
        );
        right(ui, pos2(l.right() - 12., y + 176.), "Affected", 14., MUTED);
        self.rows(ui, l.with_min_y(y + 195.));
        if button(
            ui,
            rect(r.right() - 130., r.top(), 130., 36.),
            "Back to play",
            None,
        ) || (ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
        {
            return Exit::Back;
        }
        self.detail(ui, r, node);
        let row = &self.review.rows[self.selected];
        if row.largest.is_some()
            && button(
                ui,
                rect(r.left(), r.bottom() - 40., 148., 40.),
                "Affected hands",
                Some(BLUE),
            )
            && let Ok(hands) = a.size_changes(&row.sizes)
        {
            self.hands = Some(changes::Table::new(hands));
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("By hand loss")));
            ui.ctx().request_discard("Inspect hands that lose a size");
        }
        let keep = row.sizes.len();
        if keep < self.menu.sizes().len() {
            let total = 1 + self
                .review
                .rows
                .iter()
                .filter(|r| r.sizes.len() == keep)
                .count();
            let title = if self.run.is_some() {
                "See comparison".into()
            } else {
                format!("Re-solve {total} games")
            };
            let b = keyed_button(
                ui,
                rect(r.right() - 191., r.bottom() - 40., 191., 40.),
                &title,
                Some(MINT),
                "Re-solve",
            );
            b.widget_info(|| WidgetInfo::labeled(Role::Button, b.enabled(), &title));
            if b.on_hover_text("Solve the original game and every option in this list. Each player can adapt from the start.").clicked(){
                self.run.get_or_insert_with(||retrain::Run::new(ui,&self.study,&self.menu,keep,total));
                self.comparing=true;
                ui.ctx().request_discard("Compare independently trained strategies");
            }
        }
        Exit::Stay
    }

    fn rows(&mut self, ui: &Ui, r: Rect) {
        let count = self.review.rows[self.selected].sizes.len();
        let mut rows = self
            .review
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.sizes.len() == count)
            .collect::<Vec<_>>();
        rows.sort_by(|(_, a), (_, b)| a.loss.total_cmp(&b.loss));
        let highest = rows.last().unwrap().1.loss;
        let h = (r.height() / rows.len() as f32).min(73.);
        let x = r.left();
        for (i, (id, row)) in rows.into_iter().enumerate() {
            let band = rect(x, r.top() + i as f32 * h, r.width(), h - 4.);
            let selected = id == self.selected;
            let click = hit(ui, band, ("sizes", id));
            let sizes = amounts(row);
            let loss = value(row.loss);
            let affected = frequency(row.affected);
            let caption = format!("Sizes {sizes}, loss {loss} bb, {affected} of hands affected");
            click.widget_info(|| WidgetInfo::selected(Role::Button, true, selected, &caption));
            ui.ctx()
                .accesskit_node_builder(click.id, |n| n.set_selected(selected));
            ui.painter().rect_filled(
                band,
                8,
                if selected {
                    rgb(24, 57, 61)
                } else if click.hovered() {
                    rgb(35, 46, 61)
                } else {
                    WELL
                },
            );
            if selected || click.has_focus() {
                outline(ui, band, 8, if click.has_focus() { TEXT } else { MINT });
            }
            let cy = band.center().y - 1.;
            deal::fit(
                ui,
                rect(x + 12., cy - 12., r.width() * 0.46, 24.),
                &sizes,
                15.,
                if selected { MINT } else { TEXT },
            );
            right(
                ui,
                pos2(x + r.width() * 0.728, cy),
                &loss,
                15.,
                if row.loss > 0. { GOLD } else { TEXT },
            );
            right(ui, pos2(r.right() - 12., cy), &affected, 15., TEXT);
            if row.loss > 0. {
                let w = (r.width() - 24.) * (row.loss / highest) as f32;
                ui.painter()
                    .rect_filled(rect(x + 12., band.bottom() - 5., w, 2.), 1, GOLD);
            }
            if click.on_hover_text(caption).clicked() {
                self.selected = id;
                ui.ctx().request_discard("Show the hands that change");
            }
        }
    }

    fn detail(&self, ui: &Ui, r: Rect, node: Node<'_>) {
        let row = &self.review.rows[self.selected];
        let full = self.review.rows.last().unwrap();
        let (x, y, w) = (r.left(), r.top(), r.width());
        heading(ui, pos2(x, y + 18.), "Local cost", 22., TEXT);
        let help = "What if each hand picked its best move? Compare all sizes with the ones you kept. Later play stays fixed.";
        paragraph(ui, rect(x, y + 51., w, 62.), help, MUTED);
        readout(ui, rect(x, y, w, 113.), "about local", || {
            format!("Local cost. {help}")
        });
        for (i, (title, amount)) in [
            ("Original mix", format!("{} bb", value(self.review.played))),
            ("Best with all sizes", format!("{} bb", value(full.value))),
            ("Best with selection", format!("{} bb", value(row.value))),
            ("Average loss", format!("{} bb", value(row.loss))),
            ("Hands losing value", frequency(row.affected)),
            ("Original use of removed moves", frequency(row.removed)),
        ]
        .into_iter()
        .enumerate()
        {
            let line = rect(x, y + 117. + i as f32 * 29., w, 28.);
            let color = if i == 3 { GOLD } else { TEXT };
            label(ui, line.left_center(), title, 15., color);
            right(ui, line.right_center(), &amount, 15., color);
            readout(ui, line, ("cost", i), || format!("{title} {amount}"));
        }
        let band = rect(x, y + 302., w, 110.);
        ui.painter().rect_filled(band, 10, WELL);
        if let Some(c) = row.largest {
            let action = |a: Action| {
                let child = node.choices().find(|&(x, _)| x == a).unwrap().1;
                decision::name(a, node, child)
            };
            let loss = format!("Largest loss   ·   {} bb", value(c.loss));
            let play = format!("{}  →  {}", action(c.from), action(c.to));
            for (i, v) in c.cards.into_iter().enumerate() {
                card(
                    ui,
                    rect(x + 12. + i as f32 * 42., band.top() + 29., 37., 51.),
                    v,
                );
            }
            let text = band.shrink(12.).with_min_x(x + 105.);
            deal::fit(ui, text.with_max_y(text.top() + 28.), &loss, 15., GOLD);
            deal::fit(ui, text.shrink2(vec2(0., 28.)), &play, 15., TEXT);
            let share = format!("{} of this range", frequency(c.share));
            label(ui, text.left_bottom() - vec2(0., 13.), &share, 14., MUTED);
            readout(ui, band, "largest", || {
                format!("{}. {loss}. {play}. {share}", card_names(&c.cards))
            });
        } else {
            let text = "Each hand still has a move worth as much as its best original choice.";
            paragraph(ui, band.shrink(18.), text, MINT);
            readout(ui, band, "no loss", || text.into());
        }
    }
}
