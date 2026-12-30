mod later;
mod verdict;

use super::*;
use chop_solver::tree::Kind;
use history::{
    analysis::{self, Analysis, Assumptions, Grade},
    review::Position,
};
use std::{
    sync::mpsc::{self, Receiver, TryRecvError},
    thread,
};
use wsolver::Stop;

type Reply = Result<(Analysis, Option<study::Offer>), String>;

#[derive(Default)]
pub(super) struct Grader {
    pub(super) ranges: [String; 2],
    rehearsal: rehearsal::Rehearsal,
    result: Option<Reply>,
    later: later::Comparison,
    retry: Option<session::retry::Single>,
    chooser: Option<models::Chooser>,
    job: Option<Receiver<Reply>>,
    retired: bool,
    new_result: bool,
    demo: bool,
    defaults: bool,
    reset_editors: bool,
}

impl Grader {
    pub fn invalidate(&mut self) {
        self.rehearsal.close();
        self.later.close();
        self.result = None;
        self.retired = true;
        self.retry = None;
        self.chooser = None;
    }

    // The active grade belongs to this editor. A replay step or range change
    // invalidates it. Only expose it after the player reveals the recording.
    pub(super) fn show_practice<'a>(
        &mut self,
        ctx: &Context,
        current: impl Fn(usize) -> &'a Decision,
    ) -> bool {
        use rehearsal::GradeView;
        self.poll();
        let result = &self.result;
        let busy = self.job.is_some();
        let mut request = None;
        let [oop, ip] = &self.ranges;
        let visible = self.rehearsal.show(ctx, &mut request, |index| {
            let d = current(index);
            let grade = result
                .as_ref()
                .and_then(|r| r.as_ref().ok())
                .map(|(g, _)| g)
                .filter(|g| {
                    matches!(g.grade, Grade::Graded { .. })
                        && Cursor::at(&g.decision) == Cursor::at(d)
                        && g.decision.hero_cards == d.hero_cards
                        && g.decision.board == d.board
                        && g.spot["oop_range"].as_str() == Some(oop.as_str())
                        && g.spot["ip_range"].as_str() == Some(ip.as_str())
                });
            let view = match grade {
                Some(g) => GradeView::Ready(g),
                None if busy => GradeView::Working,
                None if result.is_some() => GradeView::Unavailable,
                None => GradeView::New,
            };
            (&d.observed, view)
        });
        if let Some(index) = request {
            self.start(ctx, current(index));
        }
        visible
    }

    pub fn overlay(&mut self, ctx: &Context, records: &[Record], selected: usize) -> bool {
        self.later.poll();
        if let Some(Ok((grade, _))) = &self.result
            && self.later.show(ctx, grade)
        {
            return true;
        }
        let (Some(retry), Some(Ok((result, _)))) = (&mut self.retry, &self.result) else {
            return false;
        };
        if retry.show(ctx, result, &records[selected]) {
            self.retry = None;
            ctx.request_discard("Return to the graded decision");
        }
        true
    }

    fn edited(&mut self, queued: bool, queue: &mut session::Queue) {
        self.defaults = false;
        self.invalidate();
        if queued {
            queue.invalidate();
        }
    }

    pub fn reset(&mut self, demo: bool) {
        self.invalidate();
        self.demo = demo;
        self.defaults = demo;
        self.reset_editors = true;
        self.ranges = if demo {
            let a = &example().assumptions;
            [a.oop_range.clone(), a.ip_range.clone()]
        } else {
            Default::default()
        };
    }

    pub fn restore(&mut self, a: &Assumptions) {
        if self.ranges[0] != a.oop_range || self.ranges[1] != a.ip_range {
            self.ranges = [a.oop_range.clone(), a.ip_range.clone()];
            self.defaults = false;
        }
    }

    pub fn busy(&self) -> bool {
        self.job.is_some() || self.rehearsal.busy() || self.later.busy()
    }

    pub fn poll(&mut self) {
        let Some(rx) = &self.job else { return };
        let result = match rx.try_recv() {
            Ok(value) => value,
            Err(TryRecvError::Disconnected) => Err("Analysis stopped. Try smaller ranges.".into()),
            Err(TryRecvError::Empty) => return,
        };
        self.job = None;
        if !self.retired {
            self.result = Some(result);
            self.new_result = true;
        }
    }

    fn start(&mut self, ctx: &Context, d: &Decision) {
        self.result = None;
        if self.ranges.iter().any(|r| r.trim().is_empty()) {
            let help = "Enter both street-start ranges. Include your exact cards in your range.";
            self.result = Some(Err(help.into()));
            return;
        }
        let [oop_range, ip_range] = self.ranges.clone();
        let assumptions = Assumptions {
            oop_range,
            ip_range,
            target_exploitability: Some(0.1),
            threads: Some(1),
            max_iterations: Some(2000),
        };
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        self.retired = false;
        let ctx = ctx.clone();
        let snapshot = d.clone();
        thread::spawn(move || {
            let result = analysis::grade(&snapshot, &assumptions).map(|analysis| {
                let offer = study::Offer::new(&analysis);
                (analysis, offer)
            });
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        hand: &Hand,
        review: &Review,
        hit: filter::Hit,
        queue: &mut session::Queue,
    ) -> Option<&mut study::Offer> {
        let cursor = hit.cursor;
        let x = r.left();
        let y = r.top();
        let w = r.width();
        let title = if self.demo {
            "Sample hand"
        } else {
            "Decision analysis"
        };
        // A grade puts the Study link at the right of this row.
        let graded = matches!(self.result, Some(Ok((_, Some(_)))));
        if !graded {
            heading(ui, pos2(x, y + 15.), title, 18., TEXT);
        }
        let frame = &hand.streets[cursor.street];
        let Some((index, d)) = review
            .decisions
            .iter()
            .enumerate()
            .find(|(_, d)| Cursor::at(d) == cursor)
        else {
            let reason = review
                .omissions
                .iter()
                .find(|o| o.street == frame.street)
                .map(|o| o.reason);
            replay::seats(ui, r.with_min_y(y + 49.), hand, frame, reason);
            return None;
        };
        if !self.busy()
            && !queue.busy()
            && ui.input(|i| i.raw.dropped_files.is_empty())
            && button(
                ui,
                rect(if graded { x } else { r.right() - 138. }, y, 138., 32.),
                "Practice decision",
                None,
            )
            && !repeating(ui)
        {
            self.rehearsal
                .start(ui.ctx(), index, d.prefix(), self.ranges.clone());
            return None;
        }
        heading(
            ui,
            pos2(x, y + 57.),
            format!("{:?} ranges", d.street),
            15.,
            TEXT,
        );
        let queued = queue.index(hit.index, index).is_some();
        let status = pos2(r.right() - 116., y + 57.);
        if self.defaults {
            right(ui, status, "Sample", 13., GOLD);
        } else if self.demo
            && d.street == Street::River
            && editor_link(ui, status, "Reset", "review ranges")
        {
            self.reset(true);
            if queued {
                queue.invalidate();
            }
        }
        if !self.busy()
            && !queue.busy()
            && button(
                ui,
                rect(r.right() - 106., y + 41., 106., 32.),
                "Saved ranges",
                None,
            )
            && !repeating(ui)
        {
            TextEdit::store_state(ui.ctx(), Id::unique("review pair name"), Default::default());
            self.chooser = Some(models::Chooser::new(d, &self.ranges));
        }
        if let Some(chooser) = &mut self.chooser {
            let action = chooser.show(ui.ctx(), d, &self.ranges, queued);
            if !matches!(action, models::Choice::Stay) {
                self.chooser = None;
                ui.ctx().request_discard("Return to Review ranges");
            }
            if let models::Choice::Apply(pair) = action
                && self.ranges != pair
            {
                self.ranges = pair;
                self.reset_editors = true;
                self.edited(queued, queue);
            }
        }
        let reset_editors = std::mem::take(&mut self.reset_editors);
        for (i, (title, seat, role)) in [
            ("OOP · first", &d.oop, Position::Oop),
            ("IP · second", &d.ip, Position::Ip),
        ]
        .into_iter()
        .enumerate()
        {
            let y = y + 84. + i as f32 * 61.;
            fit(ui, rect(x, y - 10., 95., 20.), title, 14., MUTED);
            let who = if d.hero == role {
                format!("You · {}", seat.name)
            } else {
                seat.name.clone()
            };
            fit(
                ui,
                rect(x + 99., y - 10., w - 99., 20.),
                &who,
                14.,
                if d.hero == role { MINT } else { TEXT },
            );
            let field = rect(x, y + 12., w, 34.);
            let id = ui.make_persistent_id(("review range", i));
            let edit = range_input(ui, field, id, reset_editors, &mut self.ranges[i]);
            if edit != Ok(false) {
                self.edited(queued, queue);
                if graded {
                    ui.ctx().request_discard("Remove previous grade");
                }
                if edit.is_err() {
                    self.result =
                        Some(Err("Range cleared. Enter at most 32 KiB per player.".into()));
                }
            }
        }
        let btn = rect(x, y + 199., w, 38.);
        if queue.busy() {
            if button(ui, btn, "Session in progress…", None) {
                queue.open = true;
            }
        } else if self.busy() {
            // Keep Tab beside the grade while its button is waiting for the worker.
            let message = if self.retired || self.rehearsal.busy() || self.later.busy() {
                "Finishing previous solve…"
            } else {
                "Solving on this Mac…"
            };
            let id = ui.make_persistent_id("Grade decision");
            ui.painter().rect_filled(btn, 8, WELL);
            if ui.memory(|m| m.has_focus(id)) {
                ui.interact(btn, id, Sense::focusable_noninteractive())
                    .widget_info(|| WidgetInfo::labeled(Role::Label, false, message));
                outline(ui, btn, 8, TEXT);
            }
            ui.painter().text(
                btn.center(),
                Align2::CENTER_CENTER,
                message,
                bold(14.),
                MINT,
            );
        } else {
            if button(
                ui,
                btn.with_max_x(btn.center().x - 4.),
                "Grade decision",
                (!graded).then_some(MINT),
            ) && !repeating(ui)
            {
                self.start(ui.ctx(), d);
                ui.ctx().request_repaint();
            }
            let title = if queued {
                "Update queue"
            } else {
                "Queue decision"
            };
            if button(ui, btn.with_min_x(btn.center().x + 4.), title, None)
                && let Err(e) = queue.save(hit.index, index, &self.ranges)
            {
                self.result = Some(Err(e));
            }
        }
        let mut body = r.with_min_y(btn.bottom() + 8.);
        if !graded {
            let name = replay::describe(&frame.actions[cursor.action], hand.big_blind);
            fit(
                ui,
                body.with_max_y(body.top() + 24.),
                &format!("Recorded  ·  {name}"),
                16.,
                MINT,
            );
            body.min.y += 34.;
        }
        match &mut self.result {
            Some(Ok((result, offer))) => {
                if report(
                    ui,
                    body,
                    result,
                    &mut self.later,
                    queue.busy(),
                    std::mem::take(&mut self.new_result),
                ) && !repeating(ui)
                {
                    remember_focus(ui);
                    self.retry = Some(session::retry::Single::default());
                    ui.ctx().request_discard("Hide the recorded decision");
                }
                return offer.as_mut();
            }
            Some(Err(e)) => {
                heading(ui, body.min + vec2(0., 11.), "Check ranges", 17., CORAL);
                paragraph(ui, body.with_min_y(body.top() + 34.), e.as_str(), MUTED);
                readout(ui, body, "range error", || format!("Check ranges. {e}"));
            }
            None if self.demo && index == example().decision_index => {
                let price = d.observed.to_call_bb;
                let pot = d.pot_before_bb;
                let total = price + pot;
                heading(
                    ui,
                    body.min + vec2(0., 11.),
                    format!("Call {price} bb into {pot} bb?"),
                    18.,
                    TEXT,
                );
                paragraph(
                    ui,
                    body.with_min_y(body.top() + 33.),
                    format!(
                        "You hold Pine’s eights. A call ends betting. To break even vs folding with no rake, win {price} ÷ {total} = {:.0}% of the time. Count each tie as half a win.",
                        100. * price / total
                    ),
                    TEXT,
                );
                heading(
                    ui,
                    body.min + vec2(0., 126.),
                    "Grade the recorded fold",
                    16.,
                    MINT,
                );
                paragraph(
                    ui,
                    body.with_min_y(body.top() + 147.),
                    "Practice decision uses the ranges above and hides your move. Grade decision includes recorded sizes. No rake. Target gap 0.1% of pot. Up to 2,000 iterations or 15 s.",
                    MUTED,
                );
            }
            None => {
                heading(ui, body.min + vec2(0., 11.), "How this works", 16., TEXT);
                paragraph(
                    ui,
                    body.with_min_y(body.top() + 32.),
                    "Enter both street-start ranges, including your cards. Practice decision offers fresh choices without using your move to set the sizes.",
                    MUTED,
                );
                paragraph(
                    ui,
                    body.with_min_y(body.top() + 118.),
                    "Grade decision uses recorded sizes and half-pot bets and raises. Both models train through the river with no rake. Target gap 0.1% of pot. Up to 2,000 iterations or 15 s.",
                    MUTED,
                );
            }
        }
        None
    }
}

pub(super) fn range_input(
    ui: &mut Ui,
    field: Rect,
    id: Id,
    reset_editors: bool,
    range: &mut String,
) -> Result<bool, ()> {
    ui.painter().rect_filled(field, 7, WELL);
    if reset_editors {
        TextEdit::store_state(ui.ctx(), id, Default::default());
    }
    // A complete Hold'em combo list fits inline. Reject an oversized
    // edit before layout rather than solve a truncated range.
    const LIMIT: usize = 32 * 1024;
    let rejected = ui.memory(|m| m.has_focus(id))
        && ui.input_mut(|input| {
            let before = input.events.len();
            input
                .events
                .retain(|e| !matches!(e, Event::Paste(s) | Event::Text(s) if s.len() > LIMIT));
            input.events.len() != before
        });
    let response = ui.put(
        field.shrink2(vec2(9., 4.)),
        TextEdit::singleline(range)
            .id(id)
            .hint_text("Enter a range, e.g. AA,AKs,88")
            .frame(Frame::NONE)
            .margin(0)
            .font(FontId::proportional(15.))
            .desired_width(field.width() - 18.)
            .align(Align2::LEFT_CENTER),
    );
    outline(ui, field, 7, if response.has_focus() { MINT } else { LINE });
    if rejected || range.len() > LIMIT {
        range.clear();
        Err(())
    } else {
        Ok(response.changed())
    }
}

fn report(
    ui: &mut Ui,
    r: Rect,
    result: &Analysis,
    later: &mut later::Comparison,
    queued_job: bool,
    fresh: bool,
) -> bool {
    let Grade::Graded { observed_index, .. } = &result.grade else {
        verdict::show(ui, r, result, fresh);
        return false;
    };
    let buttons = r.with_min_y(r.bottom() - 38.);
    verdict::show(ui, r.with_max_y(buttons.top() - 10.), result, fresh);
    let split = buttons.center().x - 7.;
    let retry = button(
        ui,
        buttons.with_max_x(split - 4.),
        "Try this decision",
        Some(MINT),
    );
    if !queued_job
        && ui.input(|i| i.raw.dropped_files.is_empty())
        && !later.busy()
        && button(
            ui,
            buttons.with_min_x(split + 4.),
            "Compare later play",
            None,
        )
        && !repeating(ui)
    {
        later.start(ui.ctx(), result, *observed_index);
    }
    retry
}
