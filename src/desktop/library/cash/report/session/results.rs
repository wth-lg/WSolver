//! First attempts remain immutable when a player retries a deal.
use super::super::super::practice::cards;
use super::{N, Session, deal, drill};
use crate::desktop::paint::*;
use eframe::egui::*;

impl Session {
    pub(super) fn results(
        &mut self,
        ui: &Ui,
        r: Rect,
        source: &drill::Line<'_>,
        line: &deal::Line,
        first: bool,
        ready: bool,
    ) {
        let at = |x, y| r.min + vec2(x, y);
        let title = format!("{N} deals complete");
        let cost = format!("{} bb total EV cost", deal::bb(self.cost));
        let mean = format!("{} bb per deal", deal::bb(self.cost / N as f64));
        heading(ui, at(0., 22.), &title, 23., TEXT);
        heading(ui, at(252., 22.), &cost, 23., MINT);
        right(ui, at(890., 22.), &mean, 18., TEXT);
        let hint =
            "Cost is the gap from your first choice to the highest measured value for that hand.";
        label(ui, at(0., 59.), hint, 16., MUTED);
        readout(ui, r.with_max_y(r.top() + 75.), "cash results", || {
            format!("{title}. {cost}. {mean}. {hint}")
        });
        for (x, name) in [
            (14., "Deal"),
            (82., "Flop"),
            (219., "Your hand"),
            (346., "First choice"),
            (484., "Highest EV"),
            (659., "Cost (bb)"),
        ] {
            label(ui, at(x, 96.), name, 15., MUTED);
        }
        let mut retry = None;
        let mut most = (0usize, 0.);
        for (i, &[b, h]) in self.draws.iter().enumerate() {
            let hand = source.deal(b, h).expect("same pool");
            let q = &hand.question;
            let chosen = self.choices[i].expect("completed deal");
            let answer = hand.answer(&q.actions[chosen].0).expect("first choice");
            if answer.loss > most.1 {
                most = (i, answer.loss);
            }
            let best = answer
                .moves
                .iter()
                .position(|m| m.ev == answer.best_ev)
                .unwrap();
            let top = if answer
                .moves
                .iter()
                .filter(|m| m.ev == answer.best_ev)
                .count()
                > 1
            {
                "Tie"
            } else {
                &line.actions[best].name
            };
            let loss = deal::bb(answer.loss);
            let original = &line.actions[chosen];
            let y = 115. + i as f32 * 66.;
            let pos = |x| at(x, y + 29.);
            let row = Rect::from_min_size(at(0., y), vec2(890., 59.));
            ui.painter().rect_filled(row, 9, WELL);
            heading(ui, pos(22.), (i + 1).to_string(), 17., TEXT);
            cards(ui, at(82., y + 9.), &q.board, 29.);
            cards(ui, at(219., y + 9.), &q.cards, 29.);
            heading(ui, pos(346.), &original.name, 16., original.color);
            label(ui, pos(484.), top, 16., TEXT);
            right(
                ui,
                pos(729.),
                &loss,
                17.,
                if answer.loss >= 0.01 { GOLD } else { TEXT },
            );
            readout(
                ui,
                row.with_max_x(row.right() - 130.),
                ("first attempt", i),
                || {
                    format!(
                        "Deal {}. Flop {}. You held {}. Chose {}. Highest EV {}. Cost {} big blinds.",
                        i + 1,
                        card_names(&q.board),
                        card_names(&q.cards),
                        original.name,
                        top,
                        loss
                    )
                },
            );
            let name = format!("Retry {}", i + 1);
            let button = keyed_button(
                ui,
                Rect::from_min_size(at(759., y + 10.), vec2(118., 39.)),
                &name,
                None,
                ("cash retry", i),
            );
            button.widget_info(|| WidgetInfo::labeled(Role::Button, button.enabled(), &name));
            let key = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5][i];
            if ready && (button.clicked() || ui.input_mut(|v| v.consume_key(Modifiers::NONE, key)))
            {
                retry = Some(i);
            }
        }
        let largest = if most.1 == 0. {
            "Every first choice had the highest measured EV.".into()
        } else {
            format!(
                "Largest cost on deal {}    ·    {} bb",
                most.0 + 1,
                deal::bb(most.1)
            )
        };
        heading(ui, at(0., 469.), &largest, 17., TEXT);
        let note = "Press 1–5 to retry a deal. Only the first choice counts.";
        label(ui, at(0., 508.), note, 16., MUTED);
        readout(
            ui,
            Rect::from_min_size(at(0., 444.), vec2(500., 94.)),
            "first tries",
            || format!("{largest}. {note}"),
        );
        if deal::primary(ui, at(726., 478.), "Finish", first) && ready {
            ui.close();
            return;
        }
        if let Some(i) = retry {
            self.retry = Some(super::Retry {
                index: i,
                choice: None,
            });
            self.changed = ui.ctx().cumulative_frame_nr();
            ui.ctx().request_discard("Retry saved hand");
        } else if button(
            ui,
            Rect::from_min_size(at(541., 478.), vec2(168., 44.)),
            "New set",
            None,
        ) && ready
        {
            *self = Self::new(ui);
            ui.ctx().request_discard("Start a new set");
        }
    }
}
