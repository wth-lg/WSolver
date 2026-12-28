//! The exercise is separate from the sorted chart. No grading or
//! shared-card marks enter the question until the player answers.
use super::*;
use result::amount;
use std::hash::{BuildHasher, RandomState};

pub(super) struct Quiz {
    hands: Vec<omaha::Combo>,
    order: Vec<usize>,
    turn: usize,
    called: Option<bool>,
    score: usize,
}

impl Calculator {
    pub(in super::super) fn call_practice(&mut self, ui: &mut Ui, body: Rect, gap: f32) -> bool {
        self.poll(ui.ctx());
        if self.busy() {
            panel(ui, body);
            let r = Rect::from_center_size(body.center(), vec2(226., 40.));
            if button(ui, r, "Cancel practice", None) {
                self.invalidate(false);
            }
            return true;
        }
        let price = self.price();
        let (Ok(p), Some(Ok(Answer::Call(report)))) = (price, &mut self.result) else {
            self.testing = false;
            return false;
        };
        let quiz = report.quiz.as_mut().unwrap();
        let i = quiz.order[quiz.turn];
        let main = body.with_max_x(body.right() - gap - (body.width() * 0.29).clamp(275., 360.));
        let side = body.with_min_x(main.right() + gap);
        panel(ui, main);
        panel(ui, side);
        quiz.range(ui, side.shrink(18.));
        let r = main.shrink(24.);
        let exit = button(
            ui,
            rect(r.right() - 132., r.top(), 132., 32.),
            "Back to setup",
            None,
        );
        if quiz.play(ui, r, p, &report.chart) {
            report.selected = i;
            report.detail = report.chart.detail(i).map(|d| (i, d));
            report.quiz = None;
            self.testing = false;
            ui.ctx().request_discard("Explain the graded hand");
        } else if exit {
            self.invalidate(false);
            ui.ctx().request_discard("Exit call practice");
        }
        true
    }
}

impl Quiz {
    pub(super) fn new(chart: &Chart) -> Self {
        let mut quiz = Self {
            hands: chart.betting_hands(),
            order: Vec::with_capacity(5),
            turn: 0,
            called: None,
            score: 0,
        };
        quiz.deal(chart);
        quiz
    }

    fn deal(&mut self, chart: &Chart) {
        // The chart orders unsupported hands last. Sample up to five
        // distinct supported holdings with Floyd's algorithm.
        let n = chart.rows.partition_point(|r| r.outcome.is_some());
        let random = RandomState::new();
        self.turn = 0;
        self.score = 0;
        self.called = None;
        self.order.clear();
        for end in n.saturating_sub(5)..n {
            let i = (random.hash_one(end) as usize) % (end + 1);
            let next = if self.order.contains(&i) { end } else { i };
            self.order.push(next);
        }
        // Shuffle even short sets so position gives no clue about equity.
        for end in (1..self.order.len()).rev() {
            let i = (random.hash_one((end, true)) as usize) % (end + 1);
            self.order.swap(end, i);
        }
    }

    fn range(&self, ui: &mut Ui, r: Rect) {
        heading(ui, r.min + vec2(0., 12.), "Their betting range", 19., TEXT);
        let n = self.hands.len();
        let unit = if n == 1 { "hand" } else { "hands" };
        let rule = format!("{n} {unit} before removing your cards. Full weight is 100%.");
        paragraph(ui, r.with_min_y(r.top() + 38.), &rule, MUTED);
        readout(ui, r.with_max_y(r.top() + 96.), "call opponents", || {
            format!("Their betting range. {rule}")
        });
        let area = r.with_min_y(r.top() + 100.);
        let mut child = ui.new_child(UiBuilder::new().max_rect(area).id_salt("blind ranges"));
        child.shrink_clip_rect(area);
        ScrollArea::vertical().show_rows(&mut child, 34., self.hands.len(), |ui, rows| {
            for i in rows {
                let h = self.hands[i];
                let (_, tile) = ui.allocate_space(vec2(area.width() - 12., 34.));
                if i % 2 == 0 {
                    ui.painter().rect_filled(tile, 5, WELL);
                }
                for (j, pair) in h.cards.as_chunks::<2>().0.iter().enumerate() {
                    let p = tile.left_center();
                    combo(
                        ui,
                        rect(p.x + 4. + j as f32 * 56., p.y - 14., 56., 28.),
                        *pair,
                    );
                }
                let w = format!("{}%", amount(100. * h.weight));
                right(ui, tile.right_center() - vec2(6., 0.), &w, 14., TEXT);
                readout(ui, tile, ("blind bet", i), || {
                    format!("{}. Weight {w}", card_names(&h.cards))
                });
            }
        });
    }

    fn play(&mut self, ui: &Ui, r: Rect, price: Price, chart: &Chart) -> bool {
        let row = &chart.rows[self.order[self.turn]];
        let outcome = row.outcome.unwrap();
        let betting = price.pot_if_called() * price.break_even();
        let (x, y, w) = (r.left(), r.top(), r.width());
        let title = format!(
            "Call practice  ·  {} of {}",
            self.turn + 1,
            self.order.len()
        );
        heading(ui, pos2(x, y + 16.), &title, 21., TEXT);
        let step = ((w - 42.) / 9.).min(r.height() * 0.136);
        let display = |left: f32, name: &str, cards: &[u8]| {
            label(ui, pos2(left, y + 72.), name, 15., MUTED);
            for (i, c) in cards.iter().enumerate() {
                let slot = rect(
                    left + step * i as f32,
                    y + 94.,
                    step - 6.,
                    (step - 6.) * 1.38,
                );
                card(ui, slot, *c);
            }
        };
        display(x, "Board", &chart.board);
        display(r.right() - 4. * step + 6., "Your hand", &row.hand.cards);
        let at = y + r.height() * 0.44;
        let text = format!(
            "Call {} to contest {} chips?",
            amount(betting),
            amount(price.pot_if_called())
        );
        heading(ui, pos2(x, at), &text, 23., TEXT);
        let rule = "Up to five random hands, each equally likely. Your opponent’s weights count. Both players cover the bet. No raises or rake.";
        paragraph(ui, rect(x, at + 25., w, 56.), rule, MUTED);
        readout(ui, r.with_max_y(at + 87.), "Omaha question", || {
            format!(
                "{title}. Board {}. Your hand {}. {text} {rule}",
                card_names(&chart.board),
                card_names(&row.hand.cards)
            )
        });
        let v = price.value(outcome);
        let even = v.abs() <= 1e-12 * price.pot_if_called();
        let slot = |j: usize| {
            rect(
                x + j as f32 * (w + 12.) / 2.,
                r.bottom() - 55.,
                (w - 12.) / 2.,
                55.,
            )
        };
        let Some(called) = self.called else {
            label(
                ui,
                pos2(x, r.bottom() - 93.),
                "Choose a move to see your result.",
                16.,
                TEXT,
            );
            for (j, name) in ["1    Fold", "2    Call"].into_iter().enumerate() {
                let key = [Key::Num1, Key::Num2][j];
                if button(ui, slot(j), name, None) || pressed(ui, key) {
                    self.called = Some(j == 1);
                    self.score += usize::from(even || ((v > 0.) == (j == 1)));
                    ui.ctx().request_discard("Grade one call");
                    break;
                }
            }
            return false;
        };
        let good = even || (called == (v > 0.));
        let reason = if even {
            "Both moves break even.".into()
        } else {
            format!(
                "{} earns {} chips more on average.",
                if v > 0. { "Calling" } else { "Folding" },
                amount(v.abs())
            )
        };
        let picked = if called { "called" } else { "folded" };
        let score = format!(
            "You {picked}  ·  {} of {} correct",
            self.score,
            self.turn + 1
        );
        let explain = format!(
            "{reason} Your share is {:.2}%. You need {:.2}%.",
            outcome.equity() * 100.,
            price.break_even() * 100.
        );
        let area = r.with_min_y(at + 102.);
        heading(ui, area.min, &score, 20., if good { MINT } else { GOLD });
        paragraph(ui, area.with_min_y(area.top() + 23.), &explain, TEXT);
        readout(
            ui,
            area.with_max_y(area.bottom() - 61.),
            "Omaha grade",
            || format!("{score}. {explain}"),
        );
        if button(ui, slot(0), "Explain hand", None) {
            return true;
        }
        let last = self.turn + 1 == self.order.len();
        if button(
            ui,
            slot(1),
            if last {
                "Practice again"
            } else {
                "Next question"
            },
            Some(MINT),
        ) {
            if last {
                self.deal(chart);
            } else {
                self.called = None;
                self.turn += 1;
            }
            ui.ctx().request_discard("Next practice hand");
        }
        false
    }
}

fn pressed(ui: &Ui, shortcut: Key) -> bool {
    ui.is_enabled()
        && ui.memory(|m| m.allows_interaction(ui.layer_id()))
        && ui.input(|input| {
            input.events.iter().any(|event| {
                matches!(event, Event::Key {
                    key, pressed: true, repeat: false,
                    modifiers: Modifiers::NONE, ..
                } if *key == shortcut)
            })
        })
}
