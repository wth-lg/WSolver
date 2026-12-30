use super::*;
use crate::desktop::model::class;
use late::practice::{Answer, Drill, Prompt};

mod play;
mod results;

pub(super) struct Round {
    pub drill: Drill,
    pub(super) prices: Prices,
    pub(super) started: bool,
    retry: bool,
    message: Option<&'static str>,
}

enum Turn {
    Stay,
    Pick(usize),
    Next,
    Review(Prompt),
    Retry,
    New,
}

impl Study {
    pub fn start_drill(&mut self) {
        if matches!(self.practice, Screen::Running(_) | Screen::Ready(_)) {
            return;
        }
        let first = self.prices.clone();
        let mut o = self.policy.options();
        o.start = first.proposals.end;
        self.practice = Screen::launch(move |cancel| {
            let p = late::train(o, cancel)?.ok_or("Practice stopped.")?;
            let second = p
                .prices(
                    late::chart::Options {
                        skip: 0,
                        proposals: 524_288,
                        ..Default::default()
                    },
                    cancel,
                )?
                .ok_or("Practice stopped.")?;
            // Start with a reproducible tour of six lines. Later rounds use fresh shuffle keys.
            let drill = first.drill(&second, 184)?;
            Ok(Round {
                drill,
                prices: second,
                started: false,
                retry: false,
                message: None,
            })
        });
    }
    pub fn drill(&mut self, ui: &Ui, row: Rect, area: Rect, gap: f32, focus: &mut bool) -> bool {
        if self.practice.running(
            ui,
            row,
            area,
            "Preparing six hands…",
            "Checking for clear moves with a second training run on different deals",
        ) {
            *focus = true;
            return false;
        }
        let back = button(
            ui,
            row.with_min_x(row.right() - 146.),
            "Back to chart",
            None,
        );
        if back || (can_focus(ui) && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
        {
            return true;
        }
        let focus_now = *focus && can_focus(ui) && !ui.input(|i| i.key_down(Key::Escape));
        if focus_now {
            *focus = false;
        }
        let Screen::Ready(r) = &self.practice else {
            panel(ui, area);
            let note = match &self.practice {
                Screen::Error(msg) if !msg.starts_with("Stopped.") => msg.as_str(),
                _ => "Practice stopped. Your chart is safe.",
            };
            let b = area.shrink(24.);
            paragraph(ui, b, note, GOLD);
            readout(ui, b, "practice setup", || note.into());
            if action(
                ui,
                rect(b.left(), b.top() + 69., 170., 44.),
                "Retry practice",
                focus_now,
                Some(MINT),
            ) {
                self.start_drill();
            }
            return false;
        };
        let turn = if let Some(q) = r.drill.current() {
            let label = if r.retry { "Retry" } else { "Practice" };
            let position = r.drill.position();
            let title = format!(
                "{label}    ·    Hand {} of {}",
                position + 1,
                r.drill.count()
            );
            heading(ui, row.left_center(), &title, 18., TEXT);
            for i in 0..r.drill.count() {
                let col = match r.drill.answers().get(i) {
                    Some(a) if a.matched() => MINT,
                    Some(_) => GOLD,
                    None if i == position => TEXT,
                    _ => LINE,
                };
                let dot = row.left_center() + vec2(252. + i as f32 * 22., 0.);
                ui.painter().circle_filled(dot, 5., col);
            }
            let count = format!(
                "{} matched   ·   {} answered",
                r.drill.score(),
                r.drill.answers().len()
            );
            right(ui, row.right_center() - vec2(170., 0.), &count, 15., MUTED);
            readout(ui, row.with_max_x(row.right() - 165.), "progress", || {
                format!("{title}. {count}")
            });
            play::question(ui, area, gap, self, q, &r.drill, focus_now)
        } else {
            results::show(ui, row, area, self, r, focus_now)
        };
        let Screen::Ready(r) = &mut self.practice else {
            unreachable!()
        };
        r.started = true;
        match turn {
            Turn::Stay => return false,
            Turn::Pick(i) => {
                r.drill.answer(i);
            }
            Turn::Next => {
                r.drill.advance();
            }
            Turn::Retry => {
                r.retry = r.drill.retry_misses();
                r.message = None;
            }
            Turn::New => {
                use std::hash::{BuildHasher, RandomState};
                let key = RandomState::new().hash_one(());
                r.message = r.drill.deal(key).err();
                if r.message.is_none() {
                    r.retry = false;
                }
            }
            Turn::Review(q) => {
                self.node = q.node;
                self.selected = q.class;
                return true;
            }
        }
        *focus = true;
        ui.ctx().request_discard("Advance practice");
        false
    }
    fn decision(&self, node: usize) -> &Spot {
        self.spots.iter().find(|s| s.node == node).unwrap()
    }
}

fn action(ui: &Ui, r: Rect, name: &str, focus: bool, col: Option<Color32>) -> bool {
    if focus {
        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(name)));
    }
    button(ui, r, name, col)
}
