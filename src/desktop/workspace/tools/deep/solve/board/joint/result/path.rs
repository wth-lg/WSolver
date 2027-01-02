mod map;
mod payout;
use super::*;

enum Step {
    Prices,
    Deal(usize),
    Busy(Job<Reading>),
    End(String),
    Payout(usize, usize),
}

pub(super) struct Walk {
    step: Step,
    map: Option<map::Map>,
    past: Vec<Reading>,
    pool: Arc<rayon::ThreadPool>,
    stop: Arc<AtomicBool>,
}

impl Walk {
    pub(super) fn new(stop: Arc<AtomicBool>, pool: rayon::ThreadPool) -> Self {
        Self {
            step: Step::Prices,
            map: None,
            past: Vec::new(),
            pool: Arc::new(pool),
            stop,
        }
    }
}

impl Answer {
    pub(super) fn advance(&mut self, ctx: &Context, index: usize, card: Option<Card>) {
        let node = self.solution.plan().tree().node(index).unwrap();
        self.walk.step = if node.actor().is_none() {
            Step::Payout(index, 1)
        } else if node.board_len() == 5 && card.is_none() {
            Step::Deal(index)
        } else {
            let pool = self.walk.pool.clone();
            let stop = self.walk.stop.clone();
            let solution = self.solution.clone();
            Step::Busy(Job::start(ctx, move || {
                Ok(solution
                    .read(index, card, &pool, &stop)?
                    .ok_or("Stopped.")?)
            }))
        };
        ctx.request_discard("Move through the joint study");
    }

    pub(in super::super) fn navigate(&mut self, ui: &Ui, head: Rect, area: Rect) -> bool {
        if let Some(mut comparison) = self.comparison.take() {
            if comparison.show(ui, head, area, self) {
                ui.ctx().request_discard("Return to the original strategy");
            } else {
                self.comparison = Some(comparison);
            }
            return true;
        }
        if let Some(chart) = &mut self.chart {
            if let Some(change) = chart.show(ui, head, area, &mut self.info.hand) {
                self.chart = None;
                if let hands::Change::Practice(group) = change {
                    self.drill = practice::Drill::new(&self.info, &self.reading, 0, Some(group));
                }
                ui.ctx().request_discard("Leave joint hand grid");
            }
            return true;
        }
        if let Some(drill) = &mut self.drill {
            if drill.show(ui, head, area, &self.reading, &self.solution) {
                self.drill = None;
                ui.ctx().request_discard("Return to joint strategy");
            }
            return true;
        }
        if self.explaining {
            self.gap(ui, head, area);
            return true;
        }
        if let Step::Deal(i) = self.walk.step
            && let Some(m) = &mut self.walk.map
        {
            heading(ui, head.left_center(), "Compare rivers", 20., TEXT);
            if button(
                ui,
                head.with_min_x(head.right() - 169.),
                "Back to cards",
                None,
            ) || key(ui, Key::Escape)
                || key(ui, Key::Backspace)
            {
                self.walk.map = None;
                ui.ctx().request_discard("Return to cards");
            } else if let Some(c) = m.show(ui, area, &self.info) {
                self.walk.map = None;
                self.advance(ui.ctx(), i, Some(c));
            }
            return true;
        }
        let step = &mut self.walk.step;
        if let Step::Busy(job) = step
            && let Some(out) = job.poll(ui.ctx())
        {
            *step = match out {
                Ok(reading) => {
                    self.walk
                        .past
                        .push(std::mem::replace(&mut self.reading, reading));
                    Step::Prices
                }
                Err(s) => Step::End(s),
            };
        }
        let prices = matches!(step, Step::Prices);
        if prices
            && self.reading.decision().reach > 0.
            && (button(
                ui,
                rect(head.left() + 345., head.top(), 120., head.height()),
                "Practice here",
                None,
            ) || key(ui, Key::P))
        {
            self.drill = practice::Drill::new(&self.info, &self.reading, 0, None);
            ui.ctx().request_discard("Try the current decision");
            return true;
        }
        if prices
            && self.reading.decision().reach > 0.
            && (button(
                ui,
                rect(head.left() + 474., head.top(), 137., head.height()),
                "Browse hands",
                None,
            ) || key(ui, Key::G))
        {
            self.chart = Some(self.browse());
            ui.ctx().request_discard("Review the joint range");
            return true;
        }
        if prices && self.walk.past.is_empty() {
            let slot = rect(head.left() + 183., head.top(), 154., head.height());
            if button(ui, slot, "Compare solves", None) || key(ui, Key::C) {
                self.comparison = Some(compare::Compare::new(self));
                ui.ctx().request_discard("Choose another solve");
                return true;
            }
            return false;
        }
        let slot = rect(head.left() + 183., head.top(), 154., head.height());
        if button(ui, slot, "Undo move", None) || key(ui, Key::Backspace) || key(ui, Key::Escape) {
            if prices && let Some(prev) = self.walk.past.pop() {
                self.reading = prev;
            }
            *step = Step::Prices;
            ui.ctx().request_discard("Undo a joint move");
            return true;
        }
        if prices {
            return false;
        }
        heading(ui, head.left_center(), "Turn + river", 20., TEXT);
        if let Step::Payout(i, case) = step {
            payout::show(
                ui,
                area,
                &self.info,
                &self.solution,
                *i,
                case,
                self.reading.decision().card,
            );
        } else if let Step::Deal(i) = *step {
            if button(
                ui,
                head.with_min_x(head.right() - 181.),
                "Compare rivers",
                Some(MINT),
            ) || key(ui, Key::R)
            {
                self.walk.map = Some(map::Map::new(ui.ctx(), self, i));
                ui.ctx().request_discard("View all river cards");
                return true;
            }
            let r = area.shrink(12.);
            heading(
                ui,
                r.left_top() + vec2(0., 12.),
                "Choose a river",
                20.,
                TEXT,
            );
            label(
                ui,
                r.left_top() + vec2(0., 43.),
                "Board and example cards are unavailable. All other rivers are already solved.",
                15.,
                MUTED,
            );
            let grid = r.with_min_y(r.top() + 76.);
            if let Some(c) =
                super::super::super::picker::select(ui, grid, &self.info.board, &self.info.hand)
            {
                self.advance(ui.ctx(), i, Some(c));
            }
        } else {
            self.info
                .top(ui, area.with_max_y(area.top() + 170.), Some(&self.reading));
            let note = match step {
                Step::End(s) => s.as_str(),
                _ => "Reading prices…",
            };
            let panel_box = area.with_min_y(area.top() + 185.);
            panel(ui, panel_box);
            paragraph(ui, panel_box.shrink(29.), note, TEXT);
            readout(ui, panel_box, "end joint", || note.to_string());
        }
        true
    }
}
