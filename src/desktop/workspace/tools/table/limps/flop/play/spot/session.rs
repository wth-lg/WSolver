use super::{Assessment, FULL, Study, key, name, review, verb};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::table::sampled::six::flop::{Exercise, Grade, Question};
const SIZE: usize = Exercise::SIZE;

#[derive(Default)]
pub(super) struct Set {
    current: usize,
    selected: Option<usize>,
    first: Vec<([u8; 2], Assessment)>,
    replay: bool,
    rounds: Vec<u32>,
    schedule: Vec<u32>,
    saved: Vec<Assessment>,
}
impl Set {
    pub(super) fn resumed(ex: &Exercise, answers: &[Assessment], repeat: bool) -> Self {
        if repeat {
            return Self {
                schedule: ex.questions.iter().map(|q| q.round).collect(),
                saved: answers.to_vec(),
                ..Self::default()
            };
        }
        let current = answers.len().min(SIZE - 1);
        Self {
            current,
            first: ex
                .questions
                .iter()
                .zip(answers)
                .map(|(q, &answer)| (q.hand, answer))
                .collect(),
            rounds: ex
                .questions
                .iter()
                .take(answers.len())
                .map(|q| q.round)
                .collect(),
            selected: (answers.len() == SIZE).then_some(current),
            replay: false,
            ..Self::default()
        }
    }

    pub(super) fn record(&mut self, round: u32, pair: [u8; 2], m: Assessment) {
        if self.first.len() == self.current {
            self.first.push((pair, m));
            self.rounds.push(round);
        }
    }
    pub(super) fn questions(&self, round: u32, hand: [u8; 2]) -> Vec<Question> {
        let mut items = self
            .first
            .iter()
            .zip(&self.rounds)
            .map(|(&(hand, m), &round)| Question {
                round,
                hand,
                choice: Some(m.chosen),
            })
            .collect::<Vec<_>>();
        if items.len() == self.current {
            items.push(Question {
                round,
                hand,
                choice: None,
            });
        }
        items
    }
    pub(super) fn retry(&mut self) {
        self.replay = true;
    }
    pub(super) fn caption(&self) -> String {
        let suffix = if self.replay { "   ·   Retry" } else { "" };
        format!("Practice here   ·   {} of {SIZE}{suffix}", self.current + 1)
    }
    pub(super) fn next(&mut self, round: u32) -> u32 {
        self.current += 1;
        self.replay = false;
        if self.current == SIZE {
            self.current = 0;
            self.first.clear();
            self.rounds.clear();
            self.schedule.clear();
            self.saved.clear();
        }
        self.schedule
            .get(self.current)
            .copied()
            .unwrap_or_else(|| round.wrapping_add(1))
    }
    pub(super) fn advance_label(&self) -> &'static str {
        if self.current + 1 == SIZE {
            "New set"
        } else {
            "Next hand"
        }
    }
    pub(super) fn tip(&self) -> &'static str {
        if self.replay {
            "Retry for practice. Your first answer stays on record."
        } else {
            "Only your first answer counts. Choose 1 or 2."
        }
    }
}

impl Set {
    pub(super) fn selected(&self) -> Option<(usize, u32)> {
        self.selected.map(|i| (i, self.rounds[i]))
    }

    pub(super) fn next_miss(&self) -> Option<usize> {
        let i = self.selected?;
        let n = self.first.len();
        (1..n)
            .map(|j| (i + j) % n)
            .find(|&k| self.first[k].1.grade() == Grade::Behind)
    }

    pub(super) fn miss(&mut self, i: usize) -> u32 {
        self.selected = Some(i);
        self.rounds[i]
    }

    fn comparison(&self) -> String {
        if self.saved.is_empty() {
            return "Retries leave your first answer in place. A new set clears this list.".into();
        }
        let mut n = 0;
        let mut before = 0.;
        let mut now = 0.;
        for (i, (prior, (_, current))) in self.saved.iter().zip(&self.first).enumerate() {
            if self.schedule.get(i) == self.rounds.get(i)
                && let (Some(a), Some(b)) = (prior.loss_ticks(), current.loss_ticks())
            {
                before += a;
                now += b;
                n += 1;
            }
        }
        if n == 0 {
            return "No matching graded choices yet. Both attempts need a grade.".into();
        }
        let units = 2. * f64::from(n);
        let which = if n == 1 {
            "1 matched choice".into()
        } else {
            format!("{n} matched choices")
        };
        format!(
            "Cost per choice   ·   {which}\nSaved {:.2} bb   ·   Replay {:.2} bb",
            before / units,
            now / units
        )
    }

    pub(super) fn results(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        left: Rect,
        side: Rect,
        study: &Study,
        flop: [u8; 3],
    ) -> bool {
        if self.first.is_empty() {
            return false;
        }
        let Some(index) = self.selected else {
            if button(
                ui,
                rect(row.right() - 676., row.top(), 111., row.height()),
                "Results",
                None,
            ) || key(ui, Key::S)
            {
                self.selected = Some(self.first.len() - 1);
                ui.ctx().request_discard("Review the set");
                return true;
            }
            return false;
        };
        let count = self.first.len();
        let title = format!("Your first choices   ·   {count} of {SIZE}");
        heading(ui, row.left_center(), &title, 19., TEXT);
        let seat = FULL[self.first[0].1.actor];
        let cards = flop
            .iter()
            .chain(&study.plan().start().community()[3..])
            .copied()
            .collect::<Vec<_>>();
        let at = row.left() + 277.;
        for (i, &v) in cards.iter().enumerate() {
            card(
                ui,
                rect(at + 29. * i as f32, row.center().y - 18., 25., 36.),
                v,
            );
        }
        label(
            ui,
            pos2(at + 29. * cards.len() as f32 + 9., row.center().y),
            seat,
            15.,
            MUTED,
        );
        readout(
            ui,
            row.with_max_x(row.right() - 340.),
            "first answers",
            || format!("{title}. {seat}. Board {}.", card_names(&cards)),
        );
        if button(
            ui,
            row.with_min_x(row.right() - 152.),
            "Back to drill",
            Some(MINT),
        ) || key(ui, Key::Escape)
            || key(ui, Key::S)
        {
            self.selected = None;
            ui.ctx().request_discard("Resume this question");
            return true;
        }
        let mut pick = index;
        if key(ui, Key::ArrowUp) {
            pick = pick.saturating_sub(1)
        }
        if key(ui, Key::ArrowDown) {
            pick = (pick + 1).min(count - 1)
        }
        panel(ui, left);
        let b = left.shrink(20.);
        let pt = |x, y| b.min + vec2(x, y);
        let ahead = self
            .first
            .iter()
            .filter(|(_, m)| m.grade() == Grade::Ahead)
            .count();
        let mut graded = 0;
        let mut sum = 0.;
        for &(_, m) in &self.first {
            if let Some(loss) = m.loss_ticks() {
                sum += loss / 2.;
                graded += 1;
            }
        }
        let score = format!(
            "{ahead} ahead   ·   {graded} graded   ·   {} ungraded",
            count - graded
        );
        let avg = if graded == 0 {
            "No reliable cost yet".to_owned()
        } else {
            format!("{:.2} bb per graded choice", sum / graded as f64)
        };
        heading(ui, pt(0., 13.), &score, 17., TEXT);
        label(ui, pt(0., 43.), &avg, 15., MUTED);
        let note = self.comparison();
        readout(ui, b.with_max_y(pt(0., 63.).y), "set summary", || {
            format!("{score}. {avg}. {note}")
        });
        let pitch = ((b.height() - 144.) / SIZE as f32).clamp(53., 83.);
        for (i, (pair, m)) in self.first.iter().enumerate() {
            let r =
                Rect::from_min_size(pt(0., 72. + pitch * i as f32), vec2(b.width(), pitch - 6.));
            let sel = i == index;
            ui.painter()
                .rect_filled(r, 8, if sel { rgb(21, 56, 62) } else { WELL });
            if sel {
                outline(ui, r, 8, MINT)
            }
            for (j, &v) in pair.iter().enumerate() {
                card(
                    ui,
                    rect(
                        r.left() + 10. + j as f32 * 31.,
                        r.center().y - 18.,
                        26.,
                        36.,
                    ),
                    v,
                );
            }
            let a = verb(m.chosen);
            let (what, color) = match m.grade() {
                Grade::Ahead => ("Ahead".into(), MINT),
                Grade::Behind => (format!("{:.2} bb cost", m.loss_ticks().unwrap() / 2.), GOLD),
                Grade::Close => ("Close".into(), MUTED),
                _ => ("No grade".into(), MUTED),
            };
            heading(ui, r.left_center() + vec2(83., 0.), &a, 15., TEXT);
            right(ui, r.right_center() - vec2(103., 0.), &what, 15., color);
            let tile = r.shrink(6.).with_min_x(r.right() - 87.);
            if button(ui, tile, &format!("Hand {}", i + 1), sel.then_some(BLUE)) {
                pick = i;
            }
            readout(
                ui,
                r.with_max_x(tile.left() - 3.),
                ("first choice", i),
                || format!("Hand {}. {}. {a}. {what}.", i + 1, card_names(pair)),
            );
        }
        if pick != index {
            self.selected = Some(pick);
            ui.ctx().request_discard("Show this answer");
        }
        paragraph(ui, b.with_min_y(b.bottom() - 53.), note, MUTED);
        review::show_move(&self.first[pick].1, ui, side, pick, name(study.rule()));
        true
    }
}
