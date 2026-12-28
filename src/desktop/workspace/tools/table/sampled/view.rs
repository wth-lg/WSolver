use super::{super::play, Profile};
use crate::desktop::{fields, paint::*};
use chop_solver::{
    cards::{card_name, parse_card},
    equity::{combo_cards, combo_index},
};
use eframe::egui::*;
use wsolver::table::{
    Node,
    sampled::{Decision, Hand},
};

impl Profile {
    pub(super) fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let left = body.with_max_x(body.left() + body.width() * 0.462);
        let right_panel = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right_panel);
        let node = self.tree.replay(&self.line).expect("legal line");
        self.summary(ui, left.shrink(16.), node);
        let r = right_panel.shrink(16.);
        let x = r.left();
        let top = r.top();
        if !self.line.is_empty() {
            let back = self.line.len() - 1;
            for (name, offset, keep) in [("Back", 160., back), ("Start", 78., 0)] {
                if button(ui, rect(r.right() - offset, top, 76., 32.), name, None) {
                    self.line.truncate(keep);
                    self.boards.reset_line();
                    self.search.clear();
                    ui.ctx().request_discard("Return to earlier decision");
                    return;
                }
            }
        }
        let last = play::Study::history(&self.tree, &self.game, &self.line);
        label(ui, pos2(x, top + 48.), last, 14., MUTED);
        let Some(seat) = node.actor() else {
            play::terminal(ui, r, node, self.game.ante);
            let active = node
                .bets()
                .iter()
                .enumerate()
                .filter(|&(seat, &bet)| {
                    node.live_mask() & (1 << seat) != 0
                        && bet + self.game.ante < self.game.stacks[seat]
                })
                .count();
            if active >= 2 {
                paragraph(
                    ui,
                    r.with_min_y(r.bottom() - 92.),
                    "See how this line changes possible hands and future cards on a board you choose.",
                    MUTED,
                );
                if button(
                    ui,
                    r.with_min_y(r.bottom() - 39.),
                    "Inspect board",
                    Some(MINT),
                ) {
                    self.boards.open = true;
                    ui.ctx().request_discard("Inspect the played line");
                }
            } else {
                label(
                    ui,
                    r.left_bottom() - vec2(0., 16.),
                    "Board inspection needs two live seats with chips left.",
                    14.,
                    MUTED,
                );
            }
            return;
        };
        let title = format!("Seat {} to act", seat + 1);
        heading(ui, pos2(x, top + 16.), title, 22., TEXT);
        let rows = &self.report.decisions;
        let i = rows
            .binary_search_by_key(&node.index(), |d| d.node)
            .unwrap();
        let decision = &rows[i];
        let area = r.with_min_y(top + 70.);
        let index = &mut self.selected[seat];
        let Some(hand) = pick(ui, area, decision, index, &mut self.search) else {
            return;
        };
        let c = hand.coverage;
        let (message, color) = if c.counterfactual == 0 {
            ("Untrained   ·   Uniform fallback", GOLD)
        } else if c.reached == 0 {
            ("This hand never reached this line in training", GOLD)
        } else if decision.actions.len() == 1 {
            ("Forced action", TEXT)
        } else {
            ("Average strategy for this hand", BLUE)
        };
        heading(ui, pos2(x, top + 148.), message, 16., color);
        let counts = format!(
            "Dealt {}   ·   Opponents {}   ·   All seats {}",
            c.dealt, c.counterfactual, c.reached
        );
        label(ui, pos2(x, top + 176.), counts, 14., TEXT);
        let header = top + 207.;
        label(ui, pos2(x + 10., header), "Action (chips)", 14., MUTED);
        right(ui, pos2(r.right() - 10., header), "Frequency", 14., MUTED);
        let n = decision.actions.len() as f32;
        let step = ((r.height() - 291.) / n).clamp(34., 51.);
        let stack = self.game.stacks[seat] - self.game.ante;
        let price = *node.bets().iter().max().unwrap();
        for (i, (&a, &p)) in decision.actions.iter().zip(&hand.strategy).enumerate() {
            let area = rect(x, top + 222. + step * i as f32, r.width(), step - 4.);
            let name = play::describe(a, node.bets()[seat], stack, price);
            let freq = play::percent(p, true);
            let response = hit(ui, area, ("sampled action", node.index(), i));
            response
                .widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{name}, {freq}")));
            play::action_bar(ui, &response, a, &name, p as f32, 0.);
            right(ui, area.right_center() - vec2(10., 0.), freq, 14., TEXT);
            if response.clicked() {
                self.line.push((seat, a));
                self.search.clear();
                ui.ctx().request_discard("Play a public action");
                return;
            }
        }
        let y = top + 222. + step * n + 12.;
        if r.bottom() - y > 51. {
            paragraph(
                ui,
                r.with_min_y(y),
                "Counts show when prior moves had positive probability for opponents alone or for all seats. Only actions pass to the next seat.",
                MUTED,
            );
        }
    }

    fn summary(&self, ui: &Ui, r: Rect, node: Node<'_>) {
        let bottom = play::Study::seat_table(ui, r, node, &self.game, None);
        let x = r.left();
        let note = "Bets exclude antes. Check-down after preflop. No rake.";
        label(ui, pos2(x, bottom + 6.), note, 14., MUTED);
        let report = &self.report;
        let y = r.bottom() - 151.;
        let title = if report.accepted == 0 {
            "No accepted deals"
        } else {
            "Training sample"
        };
        heading(ui, pos2(x, y), title, 17., GOLD);
        let seed = format!("Seed {}", report.seed);
        right(ui, pos2(r.right(), y), seed, 14., TEXT);
        let deals = format!(
            "{} accepted   ·   {} rejected (card overlap)",
            report.accepted, report.collisions
        );
        label(ui, pos2(x, y + 30.), deals, 15., TEXT);
        let batches = report.iterations + report.empty_batches;
        let rounds = format!(
            "Batches {batches}   ·   Tries each {}   ·   Rounds {}",
            report.batch_size, report.iterations
        );
        label(ui, pos2(x, y + 56.), rounds, 14., TEXT);
        paragraph(
            ui,
            r.with_min_y(y + 78.),
            if node.actor().is_some() {
                "Chart (C) shows move values on fresh deals. Evaluate compares whole strategies on a separate sample."
            } else {
                "Betting is complete. Go back to measure an earlier move, or use Evaluate to compare whole strategies."
            },
            MUTED,
        );
    }
}

fn find(hands: &[Hand], text: &str) -> Option<usize> {
    let text = text.trim();
    if !text.is_ascii() || text.len() != 4 {
        return None;
    }
    let a = parse_card(&text[..2]).ok()?;
    let b = parse_card(&text[2..]).ok()?;
    if a == b {
        return None;
    }
    let combo = combo_index(a, b) as u16;
    hands.iter().position(|h| h.combo == combo)
}

fn pick<'a>(
    ui: &mut Ui,
    r: Rect,
    d: &'a Decision,
    index: &mut usize,
    search: &mut String,
) -> Option<&'a Hand> {
    let id = ("hand search", d.actor, d.node);
    let ui = &mut ui.new_child(UiBuilder::new().id_salt(id).max_rect(r));
    let count = d.hands.len();
    let y = r.top();
    let x = r.right() - 134.;
    label(ui, pos2(x, y + 7.), "Find two cards", 14., MUTED);
    fields::input(ui, rect(x, y + 22., 134., 32.), "Find hand", search, false);
    if count > 1 {
        for (name, dx, delta) in [("Prev", 282., count - 1), ("Next", 210., 1)] {
            if button(ui, rect(r.right() - dx, y + 22., 64., 32.), name, None) {
                *index = (*index + delta) % count;
                search.clear();
            }
        }
    }
    if !search.is_empty() {
        let Some(found) = find(&d.hands, search) else {
            paragraph(
                ui,
                r.with_min_y(y + 83.),
                "Enter two cards in this seat’s starting range, like AcAh. Clear the field to go back.",
                GOLD,
            );
            return None;
        };
        *index = found;
    }
    let hand = &d.hands[*index];
    let cards = combo_cards(hand.combo as usize);
    for (i, c) in cards.into_iter().enumerate() {
        card(ui, rect(r.left() + 45. * i as f32, y, 39., 53.), c);
    }
    let [a, b] = cards.map(card_name);
    let x = r.left() + 98.;
    heading(ui, pos2(x, y + 13.), format!("{a}{b}"), 18., TEXT);
    label(
        ui,
        pos2(x, y + 42.),
        format!("{} of {count}", *index + 1),
        14.,
        MUTED,
    );
    Some(hand)
}
