mod job;
mod summary;

use crate::desktop::paint::*;
use chop_solver::cards::parse_board;
use eframe::egui::*;
use job::Job;
use wsolver::{
    from_json,
    three::physical::{
        Measurement, Solution, Stop,
        study::{EXAMPLE, Study},
    },
};

pub(super) struct Workspace {
    example: usize,
    draft: Study,
    job: Option<Job<Solution>>,
    result: Option<Solution>,
    error: Option<String>,
}

fn example(i: usize) -> Study {
    let json = [
        EXAMPLE,
        include_str!("../../../../examples/three-study-turn.json"),
        include_str!("../../../../examples/three-study-river.json"),
    ][i];
    let mut study: Study = from_json(json.as_bytes()).expect("bundled study");
    study.method = "pdcfr-plus".into();
    study
}

impl Default for Workspace {
    fn default() -> Self {
        Self {
            example: 0,
            draft: example(0),
            job: None,
            result: None,
            error: None,
        }
    }
}

impl Workspace {
    pub(super) fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        if let Some(done) = self.job.as_ref().and_then(Job::poll) {
            self.job = None;
            match done {
                Ok(solution) => self.result = Some(solution),
                Err(e) => self.error = Some(e),
            }
        }
        let ui = &mut ui.new_child(UiBuilder::new().id_salt("three-seat-study").max_rect(body));
        let left = body.with_max_x(body.left() + (body.width() * 0.375).clamp(340., 428.));
        let right = body.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        self.setup(ui, left.shrink(17.));
        let r = right.shrink(23.);
        if let Some(solution) = &self.result {
            summary::result(ui, r, solution, &self.draft);
        } else if let Some(job) = &self.job {
            summary::progress(ui, r, job, self.draft.rounds);
        } else {
            summary::intro(ui, r, &self.draft, self.error.as_deref());
        }
    }

    fn setup(&mut self, ui: &mut Ui, r: Rect) {
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 13.), "Three-way study", 21., TEXT);
        let w = (r.width() - 12.) / 3.;
        for (i, name) in ["Flop", "Turn", "River"].into_iter().enumerate() {
            let b = rect(x + i as f32 * (w + 6.), y + 42., w, 34.);
            ui.add_enabled_ui(self.job.is_none(), |ui| {
                let pick = button_response(ui, b, name, (i == self.example).then_some(BLUE));
                pick.widget_info(|| {
                    WidgetInfo::selected(
                        Role::RadioButton,
                        pick.enabled(),
                        i == self.example,
                        format!("{name} example"),
                    )
                });
                if pick.clicked() && self.example != i {
                    self.example = i;
                    self.draft = example(i);
                    self.error = None;
                    self.result = None;
                    ui.ctx().request_discard("Change the example");
                }
            });
        }
        let field = rect(x, y + 91., r.width(), (r.height() * 0.27).clamp(124., 191.));
        let study = &self.draft;
        ui.painter().rect_filled(field, 14, rgb(19, 63, 61));
        outline(ui, field, 14, rgb(44, 103, 96));
        let pot = format!("Pot   {} bb", study.pot_bb);
        ui.painter().text(
            field.center_top() + vec2(0., 23.),
            Align2::CENTER_CENTER,
            &pot,
            bold(17.),
            TEXT,
        );
        let board = parse_board(&study.board).unwrap();
        let cw = ((r.width() - 56.) / 5.).min((field.height() - 58.) * 0.73);
        let top = field.center().y + 15. - cw / 1.46;
        for (i, c) in board.iter().enumerate() {
            let left = field.center().x - (cw + 7.) * (board.len() as f32 * 0.5 - i as f32) + 3.5;
            card(ui, rect(left, top, cw, cw / 0.73), *c);
        }
        readout(ui, field, "community", || {
            format!("{pot}. Board {}", card_names(&board))
        });
        let players = r
            .with_min_y(field.bottom() + 14.)
            .with_max_y(r.bottom() - 64.);
        let height = players.height() / 3.;
        for i in 0..3 {
            let row = rect(x, players.top() + i as f32 * height, r.width(), height);
            let seat = if i + 1 == study.button {
                format!("Seat {}   ·   Button", i + 1)
            } else {
                format!("Seat {}", i + 1)
            };
            let stack = format!("{} bb", study.stacks_bb[i]);
            let y = row.center().y;
            heading(ui, pos2(x, y - 11.), &seat, 15., TEXT);
            right(ui, pos2(r.right(), y - 11.), &stack, 15., TEXT);
            label(ui, pos2(x, y + 11.), &study.ranges[i], 14., MUTED);
            if i > 0 {
                ui.painter()
                    .hline(row.x_range(), row.top(), Stroke::new(1., LINE));
            }
            readout(ui, row, ("seat", i), || {
                format!("{seat}, {stack}. Range {}", study.ranges[i])
            });
        }
        let run = r.with_min_y(r.bottom() - 43.);
        if let Some(job) = &self.job {
            if button(
                ui,
                run,
                if job.stopping() {
                    "Stopping…"
                } else {
                    "Stop study"
                },
                None,
            ) {
                job.stop();
                ui.ctx().request_discard("Stop study");
            }
        } else if self.result.is_some() {
            if button(ui, run, "Back to setup", None) {
                self.result = None;
                ui.ctx().request_discard("Back to setup");
            }
        } else if button(ui, run, "Solve study", Some(MINT)) {
            self.error = None;
            match job::solve(ui.ctx().clone(), self.draft.clone()) {
                Ok(job) => self.job = Some(job),
                Err(e) => self.error = Some(e),
            }
            ui.ctx().request_discard("Start three-way study");
        }
    }
}
