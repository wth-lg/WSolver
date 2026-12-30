use super::*;
use crate::desktop::{
    fields::named_input,
    limits::memory,
    model::{Compact, chips, schedule_name},
};
use wsolver::postflop::Progress;

pub(super) enum Action {
    #[cfg(target_os = "macos")]
    Save,
    Inspect,
    Pause,
    Resume,
    Continue(f32, u32),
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

pub(super) fn at_limit(setup: &Setup, round: u32) -> bool {
    round == 100_000 || fixed(setup) && round == setup.limits.max_iterations
}

pub(super) fn percent(value: f64) -> String {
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

fn entry(ui: &mut Ui, r: Rect, name: &str, value: &mut String) {
    label(ui, r.left_top() - vec2(0., 15.), name, 13., MUTED);
    named_input(ui, r, name, name, value, false);
}

impl Draft {
    pub fn new(setup: &Setup, p: Progress) -> Self {
        let goal = setup.goal().unwrap();
        let cap = setup.limits.max_iterations;
        Self {
            goal: if p.exploitability_pct <= f64::from(goal) {
                chips((p.exploitability_pct / 2.) as f32)
            } else {
                chips(goal)
            },
            cap: if p.iterations == cap && !fixed(setup) {
                let next = (cap * 2).min(100_000);
                if cfg!(target_os = "macos") {
                    // The first example ends on round 1. A limit of 2
                    // would strand the next result between save points.
                    next.next_multiple_of(10)
                } else {
                    next
                }
            } else {
                cap
            }
            .to_string(),
        }
    }

    fn validate(&self, setup: &Setup, p: Progress) -> Result<(f32, u32), &'static str> {
        let original = setup.limits.max_iterations;
        if p.exploitability_pct <= 0. {
            return Err("There is no smaller positive target. End live to release training.");
        }
        if at_limit(setup, p.iterations) {
            return Err("This run has reached its round limit. End live to release training.");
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
        let goal =
            goal.ok_or("Choose a positive target below the gap, no higher than the last target.")?;
        Ok((goal, cap))
    }

    fn draw(&mut self, ui: &mut Ui, r: Rect, setup: &Setup, p: Progress) -> Option<Action> {
        let x = r.left();
        let y = r.top();
        entry(
            ui,
            rect(x, y + 24., 188., 38.),
            "New target (%)",
            &mut self.goal,
        );
        if fixed(setup) {
            heading(
                ui,
                pos2(x + 208., y + 13.),
                format!(
                    "{} {} · Fixed",
                    self.cap,
                    if self.cap == "1" { "round" } else { "rounds" }
                ),
                15.,
                TEXT,
            );
            paragraph(
                ui,
                rect(x + 208., y + 27., r.width() - 208., 40.),
                "HS uses this limit from round one. More rounds need a new solve. Time left carries over.",
                MUTED,
            );
        } else {
            entry(
                ui,
                rect(x + 206., y + 24., 188., 38.),
                "Total rounds",
                &mut self.cap,
            );
            paragraph(
                ui,
                rect(x + 414., y + 23., r.width() - 414., 45.),
                if cfg!(target_os = "macos") {
                    "Save at 10, 20, 30…\nTime carries over."
                } else {
                    "Time left carries over."
                },
                MUTED,
            );
        }
        let check = self.validate(setup, p);
        let (message, color) = match check {
            Ok(_) => (
                "Continue replaces the result and ends its drill. To keep the answer, use Save spot and select Include solved results.",
                MUTED,
            ),
            Err(message) => (message, GOLD),
        };
        paragraph(ui, rect(x, y + 74., r.width(), 52.), message, color);
        label(
            ui,
            pos2(x, y + 128.),
            "End live keeps the result. Editing, solving a new street or quitting ends training.",
            14.,
            MUTED,
        );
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
        if let Ok((goal, cap)) = check
            && button(
                ui,
                rect(r.right() - 144., bottom, 144., 40.),
                "Continue",
                Some(MINT),
            )
        {
            return Some(Action::Continue(goal, cap));
        }
        None
    }
}

impl Analysis {
    pub(super) fn draw(&mut self, ui: &mut Ui, setup: &Setup) -> Option<Action> {
        if let Phase::Published(_, _, Some(Tool::Inspect(reader))) = &mut self.phase {
            return reader.draw(ui, &mut self.worker);
        }
        let area = ui.max_rect();
        ui.painter().rect_filled(area, 0, BG);
        #[cfg(target_os = "macos")]
        if matches!(self.phase, Phase::Restoring(_)) {
            return progress::loading(ui).then_some(Action::Release);
        }
        let card = Rect::from_center_size(
            area.center(),
            vec2(
                640.,
                if matches!(self.phase, Phase::Published(..)) {
                    518.
                } else {
                    454.
                },
            ),
        );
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
        let target = setup.goal().unwrap();
        let goal = if target >= 1000. {
            format!("{target:e}")
        } else {
            chips(target)
        };
        let (title, accent) = match self.phase {
            #[cfg(target_os = "macos")]
            Phase::Restoring(_) => unreachable!(),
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
        let board = setup.board.split_whitespace().collect::<Vec<_>>().join(" ");
        let mut detail = format!(
            "{board}   ·   Target {goal}%   ·   {} s total",
            setup.limits.max_seconds
        );
        if self.bytes > 0 {
            detail.push_str(&format!(
                "   ·   Est. peak {}",
                memory(self.bytes as f64 / 1048576.)
            ));
        }
        label(ui, at(0., 48.), detail, 14., MUTED);
        ui.painter()
            .rect_filled(rect(x, y + 78., r.width(), 98.), 10, WELL);
        for (i, (name, value)) in [
            ("Round", format!("{now} / {cap}")),
            (
                "Measured gap",
                sample.map_or_else(|| "Waiting…".into(), |p| percent(p.exploitability_pct)),
            ),
            (
                "Active time",
                if active < 0.001 && active > 0. {
                    "<1 ms".into()
                } else {
                    format!("{active:.3} s")
                },
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let start = 18. + i as f32 * 190.;
            label(ui, at(start, 101.), name, 14., MUTED);
            let stat = ui.interact(
                rect(x + start, y + 85., 180., 70.),
                ui.make_persistent_id(("live measurement", name)),
                Sense::hover(),
            );
            stat.widget_info(|| WidgetInfo::labeled(Role::Label, true, format!("{name} {value}")));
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
        if let Phase::Published(_, _, Some(Tool::Refine(draft))) = &mut self.phase {
            if button(
                ui,
                rect(x, y + 196., 188., 40.),
                "Inspect live strategy",
                Some(MINT),
            ) {
                return Some(Action::Inspect);
            }
            #[cfg(target_os = "macos")]
            if self.can_save
                && button(
                    ui,
                    rect(x + 202., y + 196., 150., 40.),
                    "Save progress",
                    None,
                )
            {
                return Some(Action::Save);
            }
            #[cfg(target_os = "macos")]
            let (left, hint) = if self.can_save
                && (at_limit(setup, now) || sample.is_some_and(|p| p.exploitability_pct <= 0.))
            {
                (366., "Save to inspect this strategy later.")
            } else if self.can_save {
                (366., "Save a study to resume after quitting.")
            } else {
                (204., progress::ELIGIBILITY)
            };
            #[cfg(not(target_os = "macos"))]
            let (left, hint) = (
                204.,
                "Follow this Study line using the current strategy. No new solve.",
            );
            paragraph(
                ui,
                rect(x + left, y + 199., r.width() - left, 51.),
                hint,
                MUTED,
            );
            return draft.draw(ui, lower.with_min_y(y + 266.), setup, sample.unwrap());
        }
        let paused = matches!(self.phase, Phase::Paused);
        let note = if paused {
            "Training is held in memory."
        } else if sample.is_none() {
            "Preparing the spot and checking memory…"
        } else {
            "Progress updates after complete strategy checks."
        };
        heading(ui, at(0., 216.), note, 16., TEXT);
        paragraph(
            ui,
            rect(x, y + 237., r.width(), 48.),
            if paused {
                "The clock stays paused. Resume uses the remaining time. Discard frees the trainer and returns to your setup."
            } else {
                "Pause keeps training in memory. Cancel releases it. Study and Practice become available when a target or limit stops the solve."
            },
            MUTED,
        );
        let hint = "Editing, dealing, replacing the study or quitting releases live training.";
        #[cfg(target_os = "macos")]
        let hint = if paused && self.can_save {
            "Save progress to resume on this Mac after quitting."
        } else if paused {
            progress::ELIGIBILITY
        } else {
            hint
        };
        paragraph(ui, rect(x, y + 301., r.width(), 44.), hint, MUTED);
        let row = r.bottom() - 40.;
        #[cfg(target_os = "macos")]
        if paused
            && self.can_save
            && button(ui, rect(x + 218., row, 176., 40.), "Save progress", None)
        {
            return Some(Action::Save);
        }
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
