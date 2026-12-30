mod bets;
mod board;
mod limits;
mod locks;
mod paint;
mod preview;
mod text;

enum Open {
    Board,
    Paint(usize),
    Text(usize),
}

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Table,
    Bets,
    Limits,
}

use super::*;
use crate::desktop::fields;
use preview::Preview;

pub(super) struct Editor {
    draft: Study,
    page: Page,
    locks: Option<locks::Review>,
    picker: Option<board::Picker>,
    sheet: Option<text::Sheet>,
    paint: Option<Box<paint::Draft>>,
    limits: limits::Limits,
    check: Option<Job<Preview>>,
    preview: Option<Preview>,
    error: Option<String>,
}

pub(super) enum Finish {
    Dismiss,
    Use(Box<Study>),
}

pub(super) fn support(text: &str, board: &[chop_solver::cards::Card]) -> Option<(usize, f64)> {
    let weights = wsolver::three::physical::range::read(text).ok()?;
    let stats = board::Stats::new(&weights, board);
    Some((stats.live, stats.mass))
}

impl Editor {
    pub fn new(study: &Study) -> Self {
        Self {
            draft: study.clone(),
            page: Page::Table,
            locks: None,
            paint: None,
            sheet: None,
            picker: None,
            limits: limits::Limits::new(study),
            check: None,
            preview: None,
            error: None,
        }
    }

    pub(super) fn review_sizes(study: &Study) -> Self {
        Self {
            locks: Some(locks::Review::newest(study.locks.len())),
            ..Self::new(study)
        }
    }

    pub(super) fn range(study: &Study, seat: usize) -> Self {
        let mut edit = Self::new(study);
        edit.sheet = Some(text::Sheet::new(study, seat));
        edit
    }

    fn clear(&mut self) {
        if let Some(job) = &self.check {
            job.stop();
        }
        self.preview = None;
        self.error = None;
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) -> Option<Finish> {
        if let Some(list) = &mut self.locks {
            if let Some(apply) = list.show(ui, body, gap, &self.draft.locks) {
                if apply {
                    list.apply(&mut self.draft.locks);
                    self.clear();
                }
                self.locks = None;
                let name = if self.draft.locks.is_empty() {
                    "Check setup"
                } else {
                    "review locks"
                };
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(name)));
                ui.ctx().request_discard("Return to setup");
            }
            return None;
        }
        if let Some(picker) = &mut self.picker {
            if let Some(done) = picker.show(ui, body, gap) {
                self.picker = None;
                if let board::Done::Use(board) = done {
                    self.draft.board = board;
                    self.clear();
                }
                ui.ctx().request_discard("Return to players");
            }
            return None;
        }
        if let Some(sheet) = &mut self.sheet {
            if let Some(done) = sheet.show(ui, body) {
                let seat = sheet.seat;
                self.sheet = None;
                if let text::Done::Use(value) = done
                    && self.draft.ranges[seat] != value
                {
                    self.draft.ranges[seat] = value;
                    self.clear();
                }
                ui.ctx().request_discard("Return to seat ranges");
            }
            return None;
        }
        if let Some(draft) = &mut self.paint {
            if let Some(commit) = draft.show(ui, body, gap) {
                let seat = draft.seat;
                self.paint = None;
                if let paint::Finish::Use(text) = commit {
                    self.draft.ranges[seat] = text;
                    self.clear();
                }
                ui.ctx().request_discard("Return to players");
            }
            return None;
        }
        if let Some(result) = self.check.as_ref().and_then(Job::poll) {
            if !self.check.as_ref().unwrap().stopping() {
                match result {
                    Ok(stats) => {
                        self.error = stats.check().err();
                        self.preview = Some(stats);
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            self.check = None;
        }
        let info = body.with_min_x(body.right() - (body.width() * 0.36).clamp(342., 428.));
        let left = body.with_max_x(info.left() - gap);
        panel(ui, left);
        panel(ui, info);
        let form = left.shrink(19.);
        heading(ui, form.left_top() + vec2(0., 15.), "Edit setup", 22., TEXT);
        let r = form.with_min_y(form.top() + 54.);
        for (i, (page, name)) in [
            (Page::Table, "Players"),
            (Page::Bets, "Bet sizes"),
            (Page::Limits, "Solver"),
        ]
        .into_iter()
        .enumerate()
        {
            let b = rect(form.right() - 346. + i as f32 * 117., form.top(), 112., 34.);
            let nav = hit(ui, b, ("three-way edit", name));
            let color = nav_tab(ui, &nav, name, page == self.page);
            ui.painter()
                .text(b.center(), Align2::CENTER_CENTER, name, bold(14.), color);
            if nav.clicked() && page != self.page {
                self.page = page;
                ui.ctx().request_discard("Change setup tab");
            }
        }
        let mut open = None;
        let changed = match self.page {
            Page::Table => table(ui, r, &mut self.draft, &mut open),
            Page::Bets => bets::show(ui, r, &mut self.draft),
            Page::Limits => self.limits.show(ui, r, &mut self.draft),
        };
        if changed {
            self.clear();
        }
        if let Some(request) = open {
            match request {
                Open::Board => self.picker = Some(board::Picker::new(&self.draft)),
                Open::Text(seat) => self.sheet = Some(text::Sheet::new(&self.draft, seat)),
                Open::Paint(seat) => match paint::Draft::new(&self.draft, seat) {
                    Ok(draft) => self.paint = Some(Box::new(draft)),
                    Err(e) => {
                        self.clear();
                        self.error = Some(e);
                    }
                },
            }
            ui.ctx().request_discard("Edit setup details");
        }
        let r = info.shrink(18.);
        heading(ui, r.left_top() + vec2(0., 15.), "Study preview", 20., TEXT);
        if !self.draft.locks.is_empty() {
            let n = self.draft.locks.len();
            let title = format!("{} {}", n, if n == 1 { "lock" } else { "locks" });
            let badge = rect(r.right() - 118., r.top(), 118., 32.);
            let open = keyed_button(
                ui,
                badge,
                &format!("View {title}"),
                Some(GOLD),
                "review locks",
            );
            open.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Review {title}")));
            if open.clicked() {
                self.locks = Some(locks::Review::new(n));
                ui.ctx().request_discard("Review strategy locks");
            }
        }
        preview::board(
            ui,
            rect(r.left(), r.top() + 47., r.width(), 107.),
            &self.draft.board,
        );
        let message = r.with_min_y(r.top() + 173.).with_max_y(r.bottom() - 60.);
        let mut tip = message;
        if let Some(p) = &self.preview {
            p.show(ui, message);
            tip.min.y += 200.;
        }
        let help = if let Some(p) = &self.preview {
            if self.draft.flop != p.study.flop || self.draft.turn != p.study.turn {
                "Fits your budget. Using this board will clear bet sizes from earlier streets."
            } else {
                p.help()
            }
        } else {
            "Check your setup to see how many deals are possible and how much memory the solver needs. This step leaves your current study unchanged."
        };
        let note = match self.error.as_deref() {
            Some(e) if !self.draft.locks.is_empty() && e.contains("line and board") => {
                "This lock belongs to another line and board. Restore the board or use the gold button above to review the lock."
            }
            Some(e) if !self.draft.locks.is_empty() && e.contains("legal actions or prices") => {
                "The bet sizes changed. Restore those sizes or open the locks above and remove the affected one."
            }
            Some(e) => e,
            None => help,
        };
        paragraph(
            ui,
            tip,
            note,
            if self.error.is_some() { CORAL } else { MUTED },
        );
        readout(ui, tip, "preview", || note.to_owned());
        let row = r.with_min_y(r.bottom() - 43.);
        if button(ui, row.with_max_x(row.left() + 104.), "Cancel", None) {
            return Some(Finish::Dismiss);
        }
        let go = row.with_min_x(row.left() + 117.);
        if self.check.is_some() {
            heading(ui, go.left_center(), "Checking…", 15., MINT);
        } else if let Some(p) = &self.preview
            && self.error.is_none()
        {
            if button(ui, go, "Use setup", Some(MINT)) {
                return Some(Finish::Use(Box::new(p.study.clone())));
            }
        } else if button(ui, go, "Check setup", Some(MINT)) {
            self.clear();
            match self
                .limits
                .apply(&self.draft)
                .and_then(|s| preview::start(ui, s))
            {
                Ok(job) => self.check = Some(job),
                Err(e) => self.error = Some(e),
            }
            ui.ctx().request_discard("Check three-way setup");
        }
        None
    }
}

fn input(ui: &mut Ui, r: Rect, name: &str, text: &mut String, multi: bool) -> bool {
    label(ui, r.min - vec2(0., 13.), name, 14., MUTED);
    fields::named_input(ui, r, name, name, text, multi)
}

fn table(ui: &mut Ui, r: Rect, s: &mut Study, open: &mut Option<Open>) -> bool {
    let x = r.left();
    let y = r.top();
    let a = r.width() * 0.44;
    let w = (r.width() - a - 24.) / 2.;
    if editor_link(ui, pos2(x + a, y + 6.), "Pick cards", "Board") {
        *open = Some(Open::Board);
    }
    let mut changed = input(ui, rect(x, y + 20., a, 36.), "Board", &mut s.board, false);
    changed |= input(
        ui,
        rect(x + a + 12., y + 20., w, 36.),
        "Pot (bb)",
        &mut s.pot_bb,
        false,
    );
    changed |= input(
        ui,
        rect(x + a + w + 24., y + 20., w, 36.),
        "Minimum bet (bb)",
        &mut s.min_bet_bb,
        false,
    );
    let top = y + 77.;
    heading(ui, pos2(x, top + 16.), "Button", 15., TEXT);
    let width = ((r.width() - 116.) / 3.).min(112.);
    for n in 1..=3 {
        let b = rect(x + 99. + (n - 1) as f32 * (width + 7.), top, width, 33.);
        let selected = s.button == n;
        let pick = button_response(ui, b, &format!("Seat {n}"), selected.then_some(BLUE));
        pick.widget_info(|| {
            WidgetInfo::selected(
                Role::RadioButton,
                true,
                selected,
                format!("Button at seat {n}"),
            )
        });
        if pick.clicked() && !selected {
            s.button = n;
            changed = true;
        }
    }
    let step = ((r.height() - 198.) / 3.).clamp(81., 119.);
    for i in 0..3 {
        let height = step - 36.;
        let top = y + 149. + i as f32 * step;
        let n = i + 1;
        let full = keyed_button(
            ui,
            rect(r.right() - 309., top - 25., 80., 22.),
            "Full text",
            None,
            ("range text", i),
        );
        full.widget_info(|| {
            WidgetInfo::labeled(Role::Button, true, format!("Full text, Seat {n}"))
        });
        if full.clicked() {
            *open = Some(Open::Text(i));
        }
        if editor_link(
            ui,
            pos2(r.right() - 144., top - 14.),
            "Paint range",
            &format!("Seat {n}"),
        ) {
            *open = Some(Open::Paint(i));
        }
        changed |= input(
            ui,
            rect(x, top, r.width() - 144., height),
            &format!("Seat {n} range"),
            &mut s.ranges[i],
            true,
        );
        changed |= input(
            ui,
            rect(r.right() - 132., top, 132., height.min(44.)),
            &format!("Stack {n} (bb)"),
            &mut s.stacks_bb[i],
            false,
        );
    }
    let tip = r.with_min_y(y + 131. + 3. * step);
    let note = "Try Qs 9s 4d on the board. Try AA, AKs or AhKh as a range. Type all for every hand or “all, 22:0” to skip pocket twos. A zero stack means all-in.";
    paragraph(ui, tip, note, MUTED);
    readout(ui, tip, "input help", || note.into());
    changed
}
