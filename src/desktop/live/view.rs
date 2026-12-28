use super::*;
use crate::desktop::{
    field,
    limits::memory,
    model::{Compact, schedule_name},
};
use wsolver::postflop::Progress;

pub(super) enum Action {
    Pause,
    Resume,
    Continue(String, u32),
    Back,
    Release,
}

pub(super) struct Draft {
    goal: String,
    cap: String,
}

fn fixed(setup: &Setup) -> bool {
    matches!(setup.limits.compact, Some(Compact::Hs15 | Compact::Hs30))
}

fn percent(value: f64) -> String {
    if value > 0. && !(0.0001..1000.).contains(&value) {
        format!("{value:.3e}%")
    } else {
        format!(
            "{}%",
            format!("{value:.6}")
                .trim_end_matches('0')
                .trim_end_matches('.')
        )
    }
}

impl Draft {
    pub fn new(setup: &Setup, p: Progress) -> Self {
        let goal = setup.goal().unwrap();
        let cap = setup.limits.max_iterations;
        Self {
            goal: if p.exploitability_pct <= f64::from(goal) {
                ((p.exploitability_pct / 2.) as f32).to_string()
            } else {
                setup.target.clone()
            },
            cap: if p.iterations == cap && !fixed(setup) {
                (cap * 2).min(100_000)
            } else {
                cap
            }
            .to_string(),
        }
    }

    fn validate(&self, setup: &Setup, p: Progress) -> Result<u32, &'static str> {
        let original = setup.limits.max_iterations;
        if fixed(setup) && p.iterations == original {
            return Err(
                "All planned rounds ran. End live and start a fresh solve for more rounds.",
            );
        }
        let cap = self
            .cap
            .trim()
            .parse::<u32>()
            .ok()
            .filter(|&n| n >= original && n <= 100_000 && n > p.iterations)
            .ok_or("Keep or raise the round limit. Allow another round, up to 100,000.")?;
        let goal = self.goal.trim().parse::<f32>().ok().filter(|&n| {
            n > 0. && n <= setup.goal().unwrap() && f64::from(n) < p.exploitability_pct
        });
        if goal.is_none() {
            return Err(
                "Use a positive target below the measured gap, no higher than the original goal.",
            );
        }
        Ok(cap)
    }

    fn draw(&mut self, ui: &mut Ui, r: Rect, setup: &Setup, p: Progress) -> Option<Action> {
        let x = r.left();
        let y = r.top();
        field(
            ui,
            rect(x, y + 24., 188., 38.),
            "Target gap (%)",
            &mut self.goal,
            false,
        );
        if fixed(setup) {
            heading(
                ui,
                pos2(x + 208., y + 13.),
                format!("{} rounds · Fixed", self.cap),
                15.,
                TEXT,
            );
            paragraph(
                ui,
                rect(x + 208., y + 27., r.width() - 208., 40.),
                "HS uses the planned round count from the start. Changing it requires a fresh solve.",
                MUTED,
            );
        } else {
            field(
                ui,
                rect(x + 206., y + 24., 188., 38.),
                "Total rounds",
                &mut self.cap,
                false,
            );
            paragraph(
                ui,
                rect(x + 414., y + 23., r.width() - 414., 45.),
                "The time limit stays the same.",
                MUTED,
            );
        }
        let check = self.validate(setup, p);
        let (message, color) = match check {
            Ok(_) => (
                "Continuing replaces this result and ends its drill. Save it first to keep a copy. Ending live frees the trainer and keeps this result open.",
                MUTED,
            ),
            Err(message) => (message, GOLD),
        };
        paragraph(ui, rect(x, y + 80., r.width(), 56.), message, color);
        let bottom = r.bottom() - 40.;
        if button(ui, rect(x, bottom, 118., 40.), "End live", None) {
            return Some(Action::Release);
        }
        if button(
            ui,
            rect(r.right() - 288., bottom, 132., 40.),
            "Back to Study",
            None,
        ) || ui.input(|i| i.key_pressed(Key::Escape))
        {
            return Some(Action::Back);
        }
        if let Ok(cap) = check
            && button(
                ui,
                rect(r.right() - 144., bottom, 144., 40.),
                "Continue",
                Some(MINT),
            )
        {
            return Some(Action::Continue(self.goal.trim().to_owned(), cap));
        }
        None
    }
}

impl Analysis {
    pub(super) fn draw(&mut self, ui: &mut Ui, setup: &Setup) -> Option<Action> {
        let area = ui.max_rect();
        ui.painter().rect_filled(area, 0, BG);
        let card = Rect::from_center_size(area.center(), vec2(640., 454.));
        panel(ui, card);
        let r = card.shrink(30.);
        let x = r.left();
        let y = r.top();
        let at = |dx, dy| pos2(x + dx, y + dy);
        let method = schedule_name(setup.limits.compact.unwrap().schedule());
        let sample = self.worker.progress();
        let cap = setup.limits.max_iterations;
        let now = sample.map_or(0, |p| p.iterations);
        let active = sample.map_or(0., |p| p.seconds).max(self.active);
        let goal = percent(f64::from(setup.goal().unwrap()));
        let (title, accent) = match self.phase {
            Phase::Running => ("Live analysis", MINT),
            Phase::Pausing => ("Pausing at the next check", GOLD),
            Phase::Paused => ("Analysis paused", GOLD),
            Phase::Published(..) => ("Refine live analysis", MINT),
        };
        heading(ui, at(0., 13.), title, 25., TEXT);
        right(
            ui,
            at(r.width(), 13.),
            format!("Compact  ·  {method}"),
            16.,
            accent,
        );
        label(
            ui,
            at(0., 48.),
            format!(
                "{}   ·   Target {goal}   ·   {} s total",
                setup.board.split_whitespace().collect::<Vec<_>>().join(" "),
                setup.limits.max_seconds
            ),
            15.,
            MUTED,
        );
        ui.painter()
            .rect_filled(rect(x, y + 78., r.width(), 98.), 10, WELL);
        for (i, (name, value)) in [
            ("Round", format!("{now} / {cap}")),
            (
                "Measured gap",
                sample.map_or_else(|| "Waiting…".into(), |p| percent(p.exploitability_pct)),
            ),
            ("Active time", format!("{active:.2} s")),
        ]
        .into_iter()
        .enumerate()
        {
            let start = 18. + i as f32 * 190.;
            label(ui, at(start, 101.), name, 14., MUTED);
            heading(ui, at(start, 134.), value, 20., TEXT);
        }
        let track = rect(x + 18., y + 160., r.width() - 36., 4.);
        ui.painter().rect_filled(track, 2, LINE);
        ui.painter().rect_filled(
            track.with_max_x(track.left() + track.width() * now as f32 / cap as f32),
            2,
            accent,
        );
        let lower = r.with_min_y(y + 202.);
        if let Phase::Published(_, Some(draft)) = &mut self.phase {
            return draft.draw(ui, lower, setup, sample.unwrap());
        }
        let paused = matches!(self.phase, Phase::Paused);
        let note = if paused {
            format!(
                "Training is held in memory. Reserved peak {}.",
                memory(self.bytes as f64 / 1048576.)
            )
        } else if sample.is_none() {
            "Preparing the spot and checking memory…".into()
        } else {
            "Progress updates after complete strategy checks.".into()
        };
        heading(ui, at(0., 216.), note, 16., TEXT);
        paragraph(
            ui,
            rect(x, y + 237., r.width(), 48.),
            if paused {
                "The clock stays paused. Resume uses the remaining time. Discard frees the trainer and returns to your setup."
            } else {
                "Pause keeps the training on this Mac. Cancel releases it. Study and Practice become available when a target or limit stops the solve."
            },
            MUTED,
        );
        label(
            ui,
            at(0., 311.),
            "Editing, dealing, replacing the study or quitting releases live training.",
            14.,
            MUTED,
        );
        let row = r.bottom() - 40.;
        if button(
            ui,
            rect(x, row, 146., 40.),
            if paused { "Discard" } else { "Cancel solve" },
            None,
        ) {
            return Some(Action::Release);
        }
        if !matches!(self.phase, Phase::Pausing)
            && button(
                ui,
                rect(r.right() - 162., row, 162., 40.),
                if paused { "Resume" } else { "Pause" },
                Some(MINT),
            )
        {
            return Some(if paused {
                Action::Resume
            } else {
                Action::Pause
            });
        }
        None
    }
}
