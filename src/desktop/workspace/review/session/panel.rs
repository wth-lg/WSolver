use super::*;
use history::batch::Status;

impl Queue {
    pub(super) fn add_matches(
        &mut self,
        ui: &Ui,
        r: Rect,
        records: &[Record],
        filter: &filter::Filter,
        cursor: Cursor,
    ) -> bool {
        if self.busy() || !button(ui, r, "Add matches", None) || repeating(ui) {
            return false;
        }
        self.preview = Some(Preview::Matches(Box::new(selection::Preview::new(
            records, filter, self, cursor,
        ))));
        self.focus = Some(ui.make_persistent_id("Add matches"));
        true
    }

    pub(super) fn draw(
        &mut self,
        ui: &mut Ui,
        records: &Arc<[Record]>,
        source: Source,
        busy: bool,
        filter: &filter::Filter,
        (index, cursor): (usize, Cursor),
    ) -> Option<Jump> {
        if self.confirming_reset {
            self.confirm_reset(ui);
            return None;
        }
        let (_, r) = ui.allocate_space(vec2(800., 540.));
        if let (Some(drill), Some(report)) = (&mut self.retry, &self.report) {
            let back = if self.patterns.is_some() {
                "Back to report"
            } else {
                "Back to session"
            };
            if drill.show(ui, r, report, records, back) {
                self.retry = None;
            }
            return None;
        }
        // The click that reopens Session would clear focus on the inspected row.
        if let Some(id) = self.focus {
            if ui.input(|i| i.pointer.any_click()) {
                ui.ctx().request_repaint();
            } else {
                ui.memory_mut(|m| m.request_focus(id));
                self.focus = None;
            }
        }
        if self.speed.open {
            self.choose_speed(ui, r);
            return None;
        }
        if self.patterns.is_some() {
            return self.pattern_page(ui, r, records, filter, cursor);
        }
        if !matches!(self.view, breakdown::View::All) {
            return self.breakdown(ui, r, records).map(Jump::Request);
        }
        let p = r.min;
        heading(ui, p + vec2(0., 17.), "Session review", 23., TEXT);
        let source_name = match source {
            Source::Examples => "Examples",
            Source::AllIns => "All-ins",
            Source::Imported => "Imported hands",
            Source::Ohh => "OHH hands",
        };
        let scope = if filter.active() && !self.requests.is_empty() {
            "Entire queue"
        } else {
            source_name
        };
        label(ui, p + vec2(182., 18.), scope, 14., MUTED);
        if let Some(job) = &self.job
            && !job.retired
        {
            job.show(ui, r);
            return None;
        }
        if button(ui, rect(r.right() - 84., p.y, 84., 34.), "Close", None) {
            self.open = false;
        }
        let selected = filter
            .hits
            .binary_search_by_key(&index, |h| h.index)
            .is_ok()
            && records[index].review.is_some();
        let entry = if self.requests.is_empty() {
            if self.busy() {
                label(
                    ui,
                    p + vec2(0., 90.),
                    "Finishing the previous solve…",
                    16.,
                    GOLD,
                );
                return None;
            }
            let page = start::draw(
                ui,
                r,
                selected.then(|| (index, &records[index])),
                source,
                filter,
                self,
                records.len(),
            );
            if page.browse {
                return Some(Jump::Copies {
                    include_queue: false,
                });
            }
            if page.sample {
                let sample = Session::from_json(SAMPLE).expect("bundled session");
                self.requests = sample.requests;
                self.seconds = sample.max_seconds;
                self.error = None;
                return None;
            }
            Some(page)
        } else {
            None
        };
        if !self.busy()
            && selected
            && button(
                ui,
                entry
                    .as_ref()
                    .map_or(rect(p.x + 296., p.y, 106., 34.), |s| s.whole),
                "Whole hand",
                self.requests.is_empty().then_some(MINT),
            )
            && !repeating(ui)
        {
            self.preview = Some(Preview::Hand(Box::new(hand::Preview::new(
                index, records, filter, self, source,
            ))));
            return None;
        }
        if let Some(page) = &entry
            && filter.hits.is_empty()
        {
            if button(ui, page.matches, "Back to hands", None) {
                self.open = false;
            }
        } else if self.add_matches(
            ui,
            entry
                .as_ref()
                .map_or(rect(r.right() - 386., p.y, 130., 34.), |s| s.matches),
            records,
            filter,
            cursor,
        ) {
            return None;
        }
        if !self.busy()
            && self.report.as_ref().is_none_or(|r| r.ranked.is_empty())
            && self.pattern_button(ui, rect(r.right() - 244., p.y, 148., 34.), records)
        {
            return None;
        }
        if entry.is_some() {
            label(
                ui,
                p + vec2(0., 511.),
                self.error
                    .as_deref()
                    .unwrap_or("Queue up to 32 choices. Save them before replacing the hand list. Grades assume no rake."),
                14.,
                MUTED,
            );
            return None;
        }

        let count = self.requests.len();
        let y = p.y + 61.;
        if !self.busy()
            && button(
                ui,
                rect(r.right() - 124., y - 16., 124., 32.),
                "Save queue",
                None,
            )
            && !repeating(ui)
        {
            return Some(Jump::Copies {
                include_queue: true,
            });
        }
        if let Some(report) = &self.report {
            if !report.ranked.is_empty()
                && button(
                    ui,
                    rect(r.right() - 244., p.y, 148., 34.),
                    "Retry graded",
                    Some(MINT),
                )
            {
                self.retry = retry::Drill::new(report, None);
            }
            let (total, order, color) = match report.total_ev_loss_bb {
                Some(value) => (loss(value), "Highest loss first", MINT),
                None => ("Unavailable".into(), "Check skipped decisions", GOLD),
            };
            readout(ui, rect(p.x, y - 16., 660., 32.), "session grades", || {
                format!(
                    "Model EV loss {total}. {} of {count} graded. {order}. No rake.",
                    report.counts.graded
                )
            });
            heading(
                ui,
                pos2(p.x, y),
                format!("Model EV loss   {total}"),
                19.,
                color,
            );
            label(
                ui,
                pos2(p.x + 292., y),
                format!(
                    "{} of {count} graded   ·   {order}   ·   No rake",
                    report.counts.graded
                ),
                15.,
                TEXT,
            );
        } else {
            readout(ui, rect(p.x, y - 16., 660., 32.), "session count", || {
                format!(
                    "{count} of {CAPACITY} queued. Street-start ranges. No rake. Target gap 0.1%."
                )
            });
            heading(
                ui,
                pos2(p.x, y),
                format!("{count} of {CAPACITY} queued"),
                18.,
                MINT,
            );
            label(
                ui,
                pos2(p.x + 186., y),
                if self.restored {
                    "Queue restored   ·   Inspect ranges or grade   ·   No rake   ·   0.1% target gap"
                } else {
                    "Street-start ranges    ·    No rake    ·    0.1% target gap"
                },
                14.,
                MUTED,
            );
        }
        let mut list = r.with_min_y(y + 28.).with_max_y(r.bottom() - 97.);
        if let Some(report) = &self.report
            && !report.ranked.is_empty()
        {
            self.view = breakdown::summary(ui, rect(p.x, p.y + 81., r.width(), 34.), report);
            if !matches!(self.view, breakdown::View::All) {
                self.scroll_to = Some(0);
                return None;
            }
            list.min.y = p.y + 126.;
        }
        let (inspect, remove) = self.rows(ui, list, records, None);
        if let Some(i) = remove {
            self.remove(i);
        } else {
            self.footer(ui, r, records, busy);
        }
        inspect.map(Jump::Request)
    }

    pub(super) fn rows(
        &mut self,
        ui: &mut Ui,
        list: Rect,
        records: &[Record],
        subset: Option<&[usize]>,
    ) -> (Option<usize>, Option<usize>) {
        let mut inner = ui.new_child(
            UiBuilder::new()
                .id_salt(("session rows", subset.is_some()))
                .max_rect(list),
        );
        inner.shrink_clip_rect(list);
        let mut scroll = ScrollArea::vertical();
        const HEIGHT: f32 = 60.;
        if let Some(row) = self.scroll_to.take() {
            scroll =
                scroll.vertical_scroll_offset(row as f32 * (HEIGHT + ui.spacing().item_spacing.y));
        }
        let mut inspect = None;
        let mut remove = None;
        scroll.show(&mut inner, |ui| {
            let w = list.width() - 10.;
            let mut row = |ui: &mut Ui, i: usize| {
                let req = &self.requests[i];
                let (_, r) = ui.allocate_space(vec2(w, HEIGHT));
                if !ui.is_rect_visible(r) {
                    return;
                }
                let mut child = ui.new_child(UiBuilder::new().id_salt(i).max_rect(r));
                let status = self.report.as_ref().map(|report| &report.rows[i].status);
                let valid = draw_row(&mut child, r, &records[req.hand_index], req, i, status);
                let y = r.top() + 13.;
                if button(
                    &child,
                    rect(
                        r.right() - if subset.is_some() { 92. } else { 181. },
                        y,
                        83.,
                        34.,
                    ),
                    if valid { "Inspect" } else { "Replay" },
                    None,
                ) {
                    inspect = Some(i);
                }
                if subset.is_none()
                    && button(&child, rect(r.right() - 91., y, 82., 34.), "Remove", None)
                {
                    remove = Some(i);
                }
            };
            if let Some(indices) = subset {
                for &i in indices {
                    row(ui, i);
                }
            } else if let Some(report) = &self.report {
                for ranked in &report.ranked {
                    row(ui, ranked.request_index);
                }
                for entry in &report.rows {
                    if !matches!(entry.status, Status::Graded { .. }) {
                        row(ui, entry.request_index);
                    }
                }
            } else {
                for i in 0..self.requests.len() {
                    row(ui, i);
                }
            }
        });
        (inspect, remove)
    }

    fn confirm_reset(&mut self, ui: &mut Ui) {
        let (_, r) = ui.allocate_space(vec2(474., 166.));
        let p = r.min;
        let count = self.requests.len();
        let title = if count == 1 {
            "Clear this question?".to_owned()
        } else {
            format!("Clear all {count} questions?")
        };
        let detail = if self.report.is_some() {
            "This clears your queue and its report. Your hand list, notes and saved copies are unchanged."
        } else {
            "You’ll lose the queued questions and their ranges. Your hand list, notes and saved copies are unchanged."
        };
        readout(ui, r.with_max_y(p.y + 111.), "Reset scope", || {
            format!("{title} {detail}")
        });
        heading(ui, p + vec2(0., 14.), title, 22., TEXT);
        paragraph(ui, r.with_min_y(p.y + 47.), detail, TEXT);
        if let Some(id) = self.focus.take() {
            ui.memory_mut(|m| m.request_focus(id));
        }
        let y = r.bottom() - 38.;
        if button(ui, rect(p.x, y, 141., 38.), "Keep queue", None) && !repeating(ui) {
            self.confirming_reset = false;
            ui.ctx().request_discard("Return to the session");
        } else if button(
            ui,
            rect(r.right() - 148., y, 148., 38.),
            "Clear queue",
            Some(CORAL),
        ) && !repeating(ui)
        {
            self.reset();
            self.open = true;
            ui.ctx().request_discard("Show an empty session");
        }
    }

    fn footer(&mut self, ui: &Ui, r: Rect, records: &Arc<[Record]>, busy: bool) {
        let p = r.min;
        let y = r.bottom() - 79.;
        label(ui, pos2(p.x, y - 3.), GRADE_NOTE, 14., GOLD);
        let summary = self.speed.summary(self.report.as_ref());
        let note = self.error.as_deref().unwrap_or(&summary);
        readout(ui, rect(p.x, y - 13., 800., 40.), "grade limits", || {
            format!("{GRADE_NOTE} {note}")
        });
        label(
            ui,
            pos2(p.x, y + 17.),
            note,
            14.,
            if self.error.is_some() { GOLD } else { MUTED },
        );
        label(ui, pos2(p.x, y + 52.), "Budget", 14., TEXT);
        for (i, seconds) in [0.01, 5., 30., 120.].into_iter().enumerate() {
            let active = self.seconds.unwrap_or(30.) == seconds;
            let b = rect(p.x + 61. + i as f32 * 75., y + 34., 68., 36.);
            if button(ui, b, &format!("{seconds} s"), active.then_some(MINT)) && !active {
                self.seconds = Some(seconds);
                self.invalidate();
            }
        }
        self.speed_button(ui, rect(p.x + 365., y + 34., 120., 36.));
        if button(
            ui,
            rect(r.right() - 303., y + 34., 122., 36.),
            "Reset queue",
            None,
        ) && !repeating(ui)
        {
            self.confirming_reset = true;
            self.focus = Some(ui.make_persistent_id("Keep queue"));
            ui.ctx()
                .request_discard("Confirm before clearing a session");
        } else if busy || self.busy() {
            right(
                ui,
                pos2(r.right(), y + 52.),
                "Finishing prior solve…",
                14.,
                GOLD,
            );
        } else if button(
            ui,
            rect(r.right() - 168., y + 34., 168., 36.),
            "Grade session",
            Some(MINT),
        ) && !repeating(ui)
        {
            self.start(ui.ctx(), records.clone());
        }
    }
}

pub(super) fn loss(value: f64) -> String {
    format!("{} bb", amount(value))
}

pub(super) fn amount(value: f64) -> String {
    if value > 0. && value < 0.001 {
        "<0.001".into()
    } else {
        format!("{value:.3}")
    }
}

fn draw_row(
    ui: &mut Ui,
    r: Rect,
    record: &Record,
    req: &Request,
    i: usize,
    status: Option<&Status>,
) -> bool {
    ui.painter().rect_filled(r, 8, WELL);
    let d = record
        .review
        .as_ref()
        .and_then(|r| r.decisions.get(req.decision_index));
    let p = r.min + vec2(12., 0.);
    let id = hand_id(record);
    let title = d.map_or_else(
        || format!("{id}   ·   No decision"),
        |d| format!("{id}   ·   {:?} {:?}", d.street, d.observed.kind),
    );
    fit(ui, rect(p.x, p.y + 6., 238., 24.), &title, 15., TEXT);
    let position = format!(
        "Item {}    Record {}    Decision {}",
        i + 1,
        req.hand_index + 1,
        req.decision_index + 1
    );
    readout(ui, rect(p.x, p.y + 31., 238., 22.), "queue item", || {
        position.clone()
    });
    label(ui, p + vec2(0., 42.), position, 13., MUTED);
    let info = rect(p.x + 246., p.y + 7., 335., 46.);
    let Some(status) = status else {
        let a = &req.assumptions;
        for (n, (name, range)) in [("OOP", &a.oop_range), ("IP", &a.ip_range)]
            .into_iter()
            .enumerate()
        {
            let y = info.top() + 23. * n as f32;
            label(ui, pos2(info.left(), y + 11.), name, 13., MUTED);
            fit(
                ui,
                rect(info.left() + 43., y, 280., 22.),
                &range.chars().take(64).collect::<String>(),
                14.,
                TEXT,
            );
        }
        return d.is_some();
    };
    let text = match status {
        Status::Graded {
            ev_loss_bb,
            convergence,
            ..
        } => {
            let amount = loss(*ev_loss_bb);
            readout(ui, info, "item loss", || {
                format!(
                    "Graded. EV loss {amount}. Gap {:.3}% of pot.",
                    convergence.exploitability_pct
                )
            });
            heading(
                ui,
                info.left_center(),
                amount,
                18.,
                if *ev_loss_bb > 0.001 { GOLD } else { MINT },
            );
            label(
                ui,
                info.left_center() + vec2(120., 0.),
                format!("Graded   ·   {:.3}% gap", convergence.exploitability_pct),
                14.,
                MUTED,
            );
            return true;
        }
        Status::MissedTarget { convergence } => format!(
            "Missed target · {:.3}% gap after {} iterations",
            convergence.exploitability_pct, convergence.iterations
        ),
        Status::Unsupported { reason } => format!("Unsupported · {reason}"),
        Status::Failed { reason } => format!("Failed · {reason}"),
        Status::DuplicateHand { first_hand_index } => {
            format!("Duplicate hand · See record {}", first_hand_index + 1)
        }
        Status::DuplicateRequest {
            first_request_index,
        } => format!("Duplicate decision · See item {}", first_request_index + 1),
        Status::BudgetExhausted => "Time budget exhausted".into(),
        Status::Cancelled => "Cancelled".into(),
    };
    readout(ui, info, "item status", || text.clone());
    paragraph(ui, info.with_min_y(info.top() + 5.), text, GOLD);
    d.is_some()
}

impl Job {
    fn show(&self, ui: &Ui, r: Rect) {
        let done = self.progress.done.load(Ordering::Relaxed);
        let cancelling = self.progress.cancel.load(Ordering::Relaxed);
        let p = r.min + vec2(100., 188.);
        heading(
            ui,
            p,
            format!("{} of {} processed", done, self.total),
            22.,
            TEXT,
        );
        let track = rect(p.x, p.y + 32., r.width() - 200., 8.);
        ui.painter().rect_filled(track, 4, WELL);
        ui.painter().rect_filled(
            track.with_max_x(track.left() + track.width() * done as f32 / self.total as f32),
            4,
            MINT,
        );
        let note = if self.jobs > 1 {
            format!(
                "Up to {} at once. Cancel keeps results and lets active solves finish.",
                self.jobs
            )
        } else {
            "Cancel stops before the next decision. Completed grades stay available.".to_owned()
        };
        readout(
            ui,
            rect(p.x, p.y - 16., track.width(), 110.),
            "session progress",
            || format!("{done} of {} processed. {note}", self.total),
        );
        label(ui, p + vec2(0., 76.), note, 15., MUTED);
        if cancelling {
            heading(
                ui,
                p + vec2(0., 137.),
                if self.jobs > 1 {
                    "Finishing active solves…"
                } else {
                    "Finishing current solve…"
                },
                16.,
                GOLD,
            );
        } else if button(ui, rect(p.x, p.y + 120., 140., 36.), "Cancel", None) {
            self.progress.cancel.store(true, Ordering::Relaxed);
        }
    }
}
