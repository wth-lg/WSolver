use super::*;

pub(super) struct Speed {
    pub jobs: usize,
    pub open: bool,
}

impl Default for Speed {
    fn default() -> Self {
        Self {
            jobs: 1,
            open: false,
        }
    }
}

const OPTIONS: [&str; 4] = ["1 at a time", "Up to 2", "Up to 3", "Up to 4"];

impl Speed {
    pub(super) fn summary(&self, report: Option<&Report>) -> String {
        if let Some(peak) = report.and_then(|r| r.parallel.as_ref()) {
            let memory = match peak.peak_estimated_mib {
                m if m > 0. && m < 0.1 => "<0.1".to_owned(),
                m => format!("{m:.1}"),
            };
            format!(
                "Last run   ·   Up to {}   ·   Peak active {}   ·   Solver workers {}   ·   Estimated trees {memory} MiB",
                peak.requested_jobs, peak.peak_jobs, peak.peak_workers
            )
        } else if self.jobs > 1 {
            format!(
                "Next run   ·   Up to {} at once. All decisions share the time budget. Finishing a solve can take longer.",
                self.jobs
            )
        } else {
            "Shared time budget. Setup and final evaluation can run over. Only graded decisions count.".into()
        }
    }
}

impl Queue {
    pub(super) fn speed_button(&mut self, ui: &Ui, r: Rect) {
        let name = OPTIONS[self.speed.jobs - 1];
        let b = keyed_button(
            ui,
            r,
            name,
            (self.speed.jobs > 1).then_some(BLUE),
            "grade speed",
        );
        b.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!("{name}. Choose how many decisions to grade at once"),
            )
        });
        if b.clicked() && !repeating(ui) {
            self.speed.open = true;
            self.focus = Some(ui.make_persistent_id(("speed choice", self.speed.jobs)));
            ui.ctx().request_discard("Choose session speed");
        }
    }

    pub(super) fn close_speed(&mut self, ui: &Ui) {
        self.speed.open = false;
        self.focus = Some(ui.make_persistent_id("grade speed"));
        ui.ctx().request_discard("Return to session");
    }

    pub(super) fn choose_speed(&mut self, ui: &Ui, r: Rect) {
        let p = r.min;
        let at = |x, y| p + vec2(x, y);
        heading(ui, at(0., 17.), "How many decisions at once?", 23., TEXT);
        if button(
            ui,
            rect(r.right() - 144., p.y, 144., 36.),
            "Back to queue",
            None,
        ) && !repeating(ui)
        {
            self.close_speed(ui);
            return;
        }
        let note = "Choose a limit for the next run. Your grades stay here until you grade again.";
        label(ui, at(0., 62.), note, 16., MUTED);
        readout(ui, rect(p.x, p.y, 629., 86.), "speed intro", || {
            format!("How many decisions at once? {note}")
        });

        // Show four possible slots. Filled slots are available to this setting.
        for (i, name) in OPTIONS.into_iter().enumerate() {
            let jobs = i + 1;
            let active = self.speed.jobs == jobs;
            let tile = rect(p.x + i as f32 * 203., p.y + 103., 191., 176.);
            let origin = tile.min + vec2(14., 0.);
            ui.painter()
                .rect_filled(tile, 12, if active { rgb(23, 56, 61) } else { WELL });
            if active {
                outline(ui, tile, 12, MINT);
            }
            let description = [
                "Lightest load",
                "Two together",
                "Three together",
                "Four together",
            ][i];
            heading(
                ui,
                origin + vec2(0., 30.),
                description,
                16.,
                if active { MINT } else { TEXT },
            );
            for j in 0..4 {
                let slot = rect(origin.x + j as f32 * 42., origin.y + 60., 36., 33.);
                ui.painter().rect_filled(
                    slot,
                    5,
                    if j < jobs {
                        if active { MINT } else { BLUE }
                    } else {
                        LINE
                    },
                );
            }
            let b = keyed_button(
                ui,
                rect(origin.x, origin.y + 121., 163., 39.),
                name,
                active.then_some(MINT),
                ("speed choice", jobs),
            );
            b.widget_info(|| {
                WidgetInfo::selected(
                    Role::Button,
                    true,
                    active,
                    format!("{name}. {description}. Use this limit"),
                )
            });
            if b.clicked() && !repeating(ui) {
                self.speed.jobs = jobs;
                self.close_speed(ui);
                return;
            }
        }

        let tips = [
            (
                "Same accuracy target",
                "Each solve keeps its target. A grade only counts if the solve reaches it.",
            ),
            (
                "One shared clock",
                "Starting more at once can help long queues. Active solves may finish after the budget.",
            ),
            (
                "Room for large trees",
                "Up to 8 solver workers share 1,024 MiB of estimated trees. Large trees can run alone.",
            ),
        ];
        for (i, (title, body)) in tips.into_iter().enumerate() {
            let y = 321. + i as f32 * 76.;
            heading(ui, at(0., y), title, 16., TEXT);
            label(ui, at(0., y + 25.), body, 15., MUTED);
            readout(
                ui,
                rect(p.x, p.y + y - 12., r.width(), 58.),
                ("speed tip", i),
                || format!("{title}. {body}"),
            );
        }
    }
}
