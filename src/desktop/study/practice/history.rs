mod costs;
mod details;
mod disk;
mod filters;
mod progress;

use super::*;
use crate::desktop::revisit;
use chop_solver::cards::Card;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

const LIMIT: usize = 200;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Grade {
    Best,
    Close(f32),
    Lower(f32),
    Missed,
}

impl Grade {
    pub(super) fn new(hand: &Hand, choice: usize, graded: bool) -> Self {
        Self::from_values(hand.ev.iter().copied(), choice, graded)
    }

    fn from_values(values: impl Iterator<Item = f32> + Clone, choice: usize, graded: bool) -> Self {
        if !graded {
            return Self::Missed;
        }
        let best = values.clone().fold(f32::NEG_INFINITY, f32::max);
        let loss = best - values.clone().nth(choice).expect("valid choice");
        if loss <= CLOSE
            && values
                .enumerate()
                .any(|(i, ev)| i != choice && best - ev <= CLOSE)
        {
            Self::Close(loss)
        } else if loss == 0. {
            Self::Best
        } else {
            Self::Lower(loss)
        }
    }

    fn label(self) -> (&'static str, Color32) {
        match self {
            Self::Best => ("Best EV", MINT),
            Self::Close(_) => ("Close", MINT),
            Self::Lower(_) => ("Lower EV", GOLD),
            Self::Missed => ("Ungraded", MUTED),
        }
    }

    pub(super) fn loss(self) -> Option<f32> {
        match self {
            Self::Best => Some(0.),
            Self::Close(loss) | Self::Lower(loss) => Some(loss),
            Self::Missed => None,
        }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Answer {
    board: Vec<Card>,
    hand: [Card; 2],
    ip: bool,
    choice: String,
    grade: Grade,
    #[serde(skip)]
    live: Option<Attempt>,
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<Box<details::Snapshot>>,
}

#[derive(Clone)]
struct Attempt {
    study: Arc<()>,
    node: usize,
}

fn modal(id: Id) -> Modal {
    Modal::new(id)
        .frame(
            Frame::new()
                .inner_margin(24)
                .corner_radius(16)
                .fill(PANEL)
                .stroke(Stroke::new(1., LINE)),
        )
        .backdrop_color(Color32::from_black_alpha(190))
}

fn bounds(ui: &mut Ui) -> Rect {
    let size = (ui.ctx().content_rect().size() - Vec2::splat(100.)).min(vec2(1000., 710.));
    ui.allocate_space(size).1
}

impl Answer {
    pub(super) fn loss(&self) -> Option<f32> {
        self.grade.loss()
    }

    pub(super) fn capture(
        study: &Study,
        index: usize,
        hand: &Hand,
        choice: usize,
        grade: Grade,
    ) -> Self {
        let node = &study.decisions[index];
        Self {
            board: study.board.clone(),
            hand: hand.cards,
            ip: study.solved.tree().decisions()[index].player == 1,
            choice: move_with(&node.actions[choice], choice, chips).0,
            grade,
            live: None,
            details: Some(Box::new(details::Snapshot::new(study, index, hand, choice))),
        }
    }

    pub(super) fn review(&self, ui: &Ui, back: &str, pause: Option<&mut bool>) -> bool {
        let modal = modal(Id::unique("review practice answer")).show(ui.ctx(), |ui| {
            let r = self.snapshot().show(ui, self, back);
            let leave = "Pause to Home";
            if let Some(pause) = pause {
                let clicked = button(ui, rect(r.right() - 322., r.top(), 152., 35.), leave, None)
                    && !repeating(ui);
                let id = ui.make_persistent_id(leave);
                let focused = ui.memory(|m| m.has_focus(id));
                // Home focuses Resume immediately. Finish a keyboard press here
                // so its repeats cannot reopen the drill on arrival.
                let pending = id.with("pause key");
                let armed = ui.data_mut(|d| d.remove_temp::<bool>(pending)) == Some(true);
                if focused
                    && (clicked || armed)
                    && ui.input(|i| i.key_down(Key::Enter) || i.key_down(Key::Space))
                {
                    ui.data_mut(|d| d.insert_temp(pending, true));
                } else {
                    *pause = clicked
                        || (armed
                            && focused
                            && ui.input(|i| {
                                i.key_released(Key::Enter) || i.key_released(Key::Space)
                            }));
                }
                if *pause || focused {
                    return;
                }
            }
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(back)));
        });
        modal.should_close()
    }

    // Only answers rebuilt from a study use this view. Loaded summaries stay in History.
    fn snapshot(&self) -> &details::Snapshot {
        self.details.as_deref().expect("live answer has details")
    }

    pub(super) fn feedback(&self, ui: &Ui, r: Rect) {
        self.snapshot().feedback(ui, r, self.grade);
    }

    fn street(&self) -> &'static str {
        ["Flop", "Turn", "River"][self.board.len() - 3]
    }

    fn position(&self) -> &'static str {
        if self.ip {
            "In position"
        } else {
            "Out of position"
        }
    }

    // Saved choices end in a round-trip amount unless the action is Check or Fold.
    fn choice_label(&self) -> String {
        if let Some((verb, n)) = self.choice.rsplit_once(' ')
            && let Ok(amount) = n.parse::<f32>()
        {
            return format!("{verb} {}", display_chips(amount));
        }
        self.choice.clone()
    }
}

#[derive(Clone, Default)]
pub(super) struct Journal {
    answers: Vec<Answer>,
    // An existing, validated file represents consent to keep saving.
    saved: Option<(Saving, Vec<u8>)>,
    pub(super) error: Option<&'static str>,
}

#[derive(Clone, Copy)]
enum Saving {
    Summaries,
    Details,
}

#[derive(Clone, Copy)]
enum Confirm {
    Enable,
    Details,
    Summaries,
    Stop,
    Clear,
}

#[derive(Default, Clone, Copy, PartialEq)]
enum Tab {
    #[default]
    Answers,
    Progress,
    Costs,
}

enum Replay {
    Open(Box<revisit::Panel>, Id),
    Returning(Id),
}

#[derive(Default)]
pub(super) struct History {
    pub(super) open: bool,
    study: Arc<()>,
    confirm: Option<Confirm>,
    review: Option<usize>,
    replay: Option<Replay>,
    filters: filters::Filters,
    tab: Tab,
    progress: progress::Progress,
    costs: costs::Costs,
    reset_scroll: bool,
}

impl History {
    pub(super) fn open(&mut self) {
        self.open = true;
        self.progress.latest();
        self.costs.first();
        self.reset_scroll = true;
    }

    pub(super) fn record(
        &self,
        journal: &mut Journal,
        study: &Study,
        index: usize,
        hand: &Hand,
        choice: usize,
        grade: Grade,
    ) -> Answer {
        let mut answer = Answer::capture(study, index, hand, choice, grade);
        answer.live = Some(Attempt {
            study: self.study.clone(),
            node: index,
        });
        // Keep this deal independent of history clearing, retention and later retries.
        journal.answers.insert(0, answer.clone());
        journal.answers.truncate(LIMIT);
        if let Some(mode) = journal.mode() {
            journal.persist(Some(mode));
        }
        answer
    }

    // Use History's own modal layer so neither the list nor the paused
    // deal contributes controls or readouts while the question is open.
    pub(super) fn replay(&mut self, ui: &Ui) -> bool {
        let Some(Replay::Open(panel, opener)) = &mut self.replay else {
            return false;
        };
        let dialog = modal(Id::unique("practice history"))
            .backdrop_color(BG)
            .show(ui.ctx(), |ui| {
                let area = bounds(ui);
                panel.show(ui, area, "Back to history");
            });
        if dialog.should_close() {
            self.replay = Some(Replay::Returning(*opener));
            ui.ctx().request_discard("Restore the selected history row");
        }
        true
    }

    pub(super) fn show(
        &mut self,
        ui: &Ui,
        journal: &mut Journal,
        node: &Decision,
        index: usize,
    ) -> Option<usize> {
        let modal = modal(Id::unique("practice history"))
            .show(ui.ctx(), |ui| {
                // egui clears focus on each Escape repeat. Keep the list open
                // and restore the same button once the key is released.
                if let Some(Replay::Returning(id)) = self.replay {
                    if ui.input(|i| i.key_down(Key::Escape)) {
                        ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
                    } else {
                        ui.memory_mut(|m| m.request_focus(id));
                        self.replay = None;
                    }
                }
                if let Some(i) = self.review {
                    let answer = &journal.answers[i];
                    if let Some(snapshot) = &answer.details {
                        let back = "Back to history";
                        snapshot.show(ui, answer, back);
                        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(back)));
                        return None;
                    }
                }
                let r = bounds(ui);
                self.controls(ui, r, journal);
                if self.confirm.is_some() {
                    ui.disable();
                }
                let progress = self.tab == Tab::Progress;
                let previous = self.filters;
                if self.filters.show(ui, r, progress) {
                    if !self.filters.same_selection(previous) {
                        self.costs.first();
                    }
                    self.progress.latest();
                    self.reset_scroll = true;
                }
                let mut rows = self.filters.select(&journal.answers);
                if self.confirm.is_none() && journal.error.is_none() {
                    let count = if self.tab != Tab::Answers {
                        format!("{} of {} answers match", rows.len(), journal.answers.len())
                    } else {
                        format!("Showing {} of {} answers", rows.len(), journal.answers.len())
                    };
                    right(ui, r.right_top() + vec2(0., 49.), count, 14., TEXT);
                }
                let (visible, top, note) = if self.tab == Tab::Costs {
                    let top = self.costs.show(ui, r, &mut rows, &mut self.reset_scroll);
                    (0..rows.len(), top, "Loss is the gap to the best choice in big blinds (bb). Close counts. Missed targets don’t. These hands can’t predict future losses.")
                } else if progress {
                    let (group, top) = self.progress.show(ui, r, &rows, &mut self.reset_scroll);
                    (group, top, "Averages include Close and skip ungraded answers. Changes can reflect different pots or a different mix of spots.")
                } else {
                    summary(ui, r, &rows);
                    (0..rows.len(), r.top() + 239., "EV loss in big blinds (bb) depends on pot size. Missed targets are ungraded and don’t count toward totals.")
                };
                // Group the journal in its recorded order. Sort only the answers being reviewed.
                if !progress {
                    self.filters.sort(&mut rows);
                }
                label(ui, r.left_bottom() - vec2(0., 31.), note, 14., MUTED);
                let tip = if journal.error.is_some() {
                    "New answers stay in this window. Reopen WSolver before changing the saved copy."
                } else if matches!(journal.mode(), Some(Saving::Details)) {
                    "Retry a detailed river answer if the solve met its target without locks and the loss exceeded 0.01 bb."
                } else if journal.saved.is_some() {
                    "Summaries have no prices. Choose Save details to retry future river misses over 0.01 bb after closing Study."
                } else {
                    "Save details keeps prices for later retries of unlocked river misses over 0.01 bb. Save on Mac keeps summaries."
                };
                label(ui, r.left_bottom() - vec2(0., 9.), tip, 14., MUTED);
                readout(ui, r.with_min_y(r.bottom() - 20.), "history hint", || tip.into());
                let table = r.with_min_y(top).with_max_y(r.bottom() - 51.);
                self.rows(ui, table, &rows[visible], node, index)
            });
        if modal.should_close() || modal.inner.is_some() {
            if self.review.take().is_some() {
                ui.ctx().request_discard("Back to practice history");
            } else {
                self.open = false;
            }
        }
        if !self.open {
            self.confirm = None;
            ui.ctx().request_discard("Return to practice");
        }
        modal.inner
    }

    fn controls(&mut self, ui: &Ui, r: Rect, journal: &mut Journal) {
        let saved = journal.saved.is_some();
        let at = r.min + vec2(0., 17.);
        let info = r.min + vec2(0., 49.);
        let control = |offset, width| rect(r.right() - offset, r.top(), width, 34.);
        if let Some(command) = self.confirm {
            let (question, note, accept) = match command {
                Confirm::Enable => (
                    "Save summaries on this Mac?",
                    "Save cards, seat, choice and grade for current and future answers. No names, ranges or action values.",
                    "Enable saving",
                ),
                Confirm::Details => (
                    "Save current and future answer details on this Mac?",
                    "Includes cards, seat, betting line, pot, stack, actions, grades, mix, EVs, reach, solve method, lock status, gap and target.",
                    "Enable details",
                ),
                Confirm::Summaries => (
                    "Remove saved details and keep summaries?",
                    "Keep saving cards, seat, choice and grade in the older format. Full details stay in this window until you close it.",
                    "Keep summaries",
                ),
                Confirm::Stop => (
                    "Stop saving and delete the saved copy?",
                    "Your answers stay in this window until you quit or clear history.",
                    "Stop and delete",
                ),
                Confirm::Clear => (
                    "Clear all Practice history, including hidden answers?",
                    if saved {
                        "Delete the saved copy and stop saving. Your session totals stay the same."
                    } else {
                        "Clear the list in this window. Your session totals stay the same."
                    },
                    "Clear answers",
                ),
            };
            heading(ui, at, question, 21., TEXT);
            if matches!(command, Confirm::Details) {
                label(ui, info - vec2(0., 8.), note, 14., TEXT);
                label(
                    ui,
                    info + vec2(0., 9.),
                    "Local text file without names or ranges. Older apps can’t read it. Choose Summaries only to switch back.",
                    14.,
                    MUTED,
                );
            } else {
                label(ui, info, note, 14., MUTED);
            }
            if button(ui, control(254., 90.), "Cancel", None) {
                self.confirm = None;
            } else if button(
                ui,
                control(154., 154.),
                accept,
                Some(if matches!(command, Confirm::Enable | Confirm::Details) {
                    MINT
                } else {
                    CORAL
                }),
            ) && !repeating(ui)
            {
                match command {
                    Confirm::Enable => {
                        journal.persist(Some(Saving::Summaries));
                    }
                    Confirm::Details => {
                        journal.persist(Some(Saving::Details));
                    }
                    Confirm::Summaries => {
                        journal.persist(Some(Saving::Summaries));
                    }
                    Confirm::Stop => {
                        journal.persist(None);
                    }
                    Confirm::Clear => {
                        if !saved || journal.persist(None) {
                            journal.answers.clear();
                            self.filters = filters::Filters::default();
                        }
                    }
                }
                self.confirm = None;
            }
            return;
        }

        heading(ui, at, "Practice history", 23., TEXT);
        let (mode, color) = match (journal.mode(), journal.error) {
            (Some(_), Some(_)) => ("Saving paused", GOLD),
            (Some(Saving::Details), None) => ("Details saved", MINT),
            (Some(Saving::Summaries), None) => ("Summaries saved", MINT),
            (None, _) => ("In memory only", MUTED),
        };
        for (i, (tab, name)) in [
            (Tab::Answers, "Answers"),
            (Tab::Progress, "Progress"),
            (Tab::Costs, "Costs"),
        ]
        .into_iter()
        .enumerate()
        {
            let area = rect(r.left() + 185. + i as f32 * 91., r.top(), 85., 34.);
            if select(ui, area, name, self.tab == tab) && self.tab != tab {
                self.tab = tab;
                self.reset_scroll = true;
            }
        }
        heading(ui, info, mode, 14., color);
        let info = info + vec2(144., 0.);
        if let Some(error) = journal.error {
            label(ui, info, error, 14., CORAL);
        } else {
            label(
                ui,
                info,
                format!(
                    "Up to {LIMIT} answers. Live retries add answers. Reset session keeps history."
                ),
                14.,
                MUTED,
            );
        }
        if journal.error.is_none() {
            let (title, command) = if saved {
                ("Stop saving", Confirm::Stop)
            } else {
                ("Save on Mac", Confirm::Enable)
            };
            if button(ui, control(452., 112.), title, None) {
                self.confirm = Some(command);
            }
            let (title, command) = if matches!(journal.mode(), Some(Saving::Details)) {
                ("Summaries only", Confirm::Summaries)
            } else {
                ("Save details", Confirm::Details)
            };
            if button(ui, control(332., 132.), title, None) {
                self.confirm = Some(command);
            }
        }
        if (!saved || journal.error.is_none())
            && button(ui, control(192., 112.), "Clear history", None)
        {
            self.confirm = Some(Confirm::Clear);
        }
        if button(ui, control(72., 72.), "Done", None) {
            self.open = false;
        }
    }

    fn rows(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        rows: &[(usize, &Answer)],
        node: &Decision,
        index: usize,
    ) -> Option<usize> {
        let x = r.left() + 12.;
        let y = r.top() + 12.;
        let end = r.right() - 22.;
        for (offset, title) in [
            (0., "Street"),
            (104., "Board"),
            (263., "Your hand"),
            (349., "Choice · bb"),
            (497., "Grade"),
        ] {
            label(ui, pos2(x + offset, y), title, 13., MUTED);
        }
        right(ui, pos2(end - 188., y), "EV loss · bb", 13., MUTED);
        let list = r.with_min_y(y + 20.);
        if rows.is_empty() {
            let (title, hint) = if self.filters.active() {
                (
                    "No matching answers",
                    "Change a filter or choose Reset filters to see all answers.",
                )
            } else {
                (
                    "Choose an action in Practice",
                    "Your answers will appear here.",
                )
            };
            heading(ui, list.left_center() + vec2(4., -14.), title, 19., TEXT);
            label(ui, list.left_center() + vec2(4., 15.), hint, 15., MUTED);
            return None;
        }
        let mut child = ui.new_child(UiBuilder::new().id_salt("answers").max_rect(list));
        child.shrink_clip_rect(list);
        let mut retry = None;
        let mut scroll = ScrollArea::vertical();
        if std::mem::take(&mut self.reset_scroll) {
            scroll = scroll.vertical_scroll_offset(0.);
        }
        let height = if list.height() < 320. { 48. } else { 52. };
        scroll.show_rows(&mut child, height, rows.len(), |ui, visible| {
            if self.tab == Tab::Costs && ui.is_enabled() {
                let step = height + ui.spacing().item_spacing.y;
                let page = (list.height() / step).floor() * step;
                match shortcut(ui) {
                    Some(Key::PageDown) => ui.scroll_with_delta(vec2(0., -page)),
                    Some(Key::PageUp) => ui.scroll_with_delta(vec2(0., page)),
                    _ => {}
                }
            }
            for &(i, a) in &rows[visible] {
                let (_, row) = ui.allocate_space(vec2(list.width() - 10., height));
                let y = row.center().y;
                ui.painter().rect_filled(row, 8, WELL);
                heading(ui, pos2(x, y - 10.), a.street(), 15., TEXT);
                label(ui, pos2(x, y + 10.), a.position(), 13., MUTED);
                for (j, c) in a.board.iter().enumerate() {
                    card(ui, rect(x + 104. + j as f32 * 29., y - 18., 25., 35.), *c);
                }
                combo(ui, rect(x + 263., y - 16., 64., 32.), a.hand);
                let choice = if self.tab == Tab::Costs {
                    a.choice.clone()
                } else {
                    a.choice_label()
                };
                ui.painter().text(
                    pos2(x + 349., y),
                    Align2::LEFT_CENTER,
                    &choice,
                    fit(ui, &choice, 15., 136.),
                    TEXT,
                );
                let (title, col) = a.grade.label();
                heading(ui, pos2(x + 497., y), title, 14., col);
                right(
                    ui,
                    pos2(end - 188., y),
                    a.grade.loss().map_or_else(|| "—".into(), |v| bb(v.into())),
                    15.,
                    TEXT,
                );
                let slot = rect(end - 90., y - 16., 90., 32.);
                let Some(details) = &a.details else {
                    label(ui, pos2(end - 169., y), "Summary", 14., MUTED);
                    right(ui, pos2(end, y), "Review only", 14., MUTED);
                    readout(ui, slot, ("summary", i), || {
                        "Summary only. No saved prices to retry.".into()
                    });
                    continue;
                };
                let child = ui.new_child(UiBuilder::new().id_salt(i).max_rect(row));
                if button(&child, rect(end - 169., y - 16., 76., 32.), "Details", None)
                    && !repeating(ui)
                {
                    // The journal stays fixed while History is open. Use its index, not the filtered row.
                    self.review = Some(i);
                    ui.ctx().request_discard("Review practice answer");
                }
                // Resolve the cards only in the original solve and decision.
                if let Some(attempt) = &a.live
                    && Arc::ptr_eq(&attempt.study, &self.study)
                    && attempt.node == index
                    && let Some(hand) = node.hands.iter().position(|h| h.cards == a.hand)
                {
                    if button(&child, rect(end - 82., y - 16., 82., 32.), "Retry", None)
                        && !repeating(ui)
                    {
                        retry = Some(hand);
                    }
                } else {
                    match details.retry(a) {
                        Ok(saved) => {
                            let open = button_response(&child, slot, "Retry saved", None);
                            open.widget_info(|| {
                                WidgetInfo::labeled(Role::Button, open.enabled(), "Retry saved")
                            });
                            if open.clicked() && !repeating(ui) {
                                self.replay = Some(Replay::Open(
                                    Box::new(revisit::Panel::new(saved)),
                                    open.id,
                                ));
                                ui.ctx().request_discard("Retry a saved decision");
                            }
                        }
                        Err(reason) => {
                            right(ui, pos2(end, y), "Review only", 14., MUTED);
                            readout(&child, slot, "review only", || reason.into());
                            child
                                .interact(slot, child.make_persistent_id("why"), Sense::hover())
                                .on_hover_text(reason);
                        }
                    }
                }
            }
        });
        retry
    }
}

#[derive(Default)]
struct Stats {
    count: usize,
    graded: usize,
    total: f64,
}
impl Stats {
    fn add(&mut self, grade: Grade) {
        self.count += 1;
        if let Some(loss) = grade.loss() {
            self.graded += 1;
            self.total += f64::from(loss);
        }
    }

    fn sum(&self) -> String {
        if self.graded == 0 {
            "—".into()
        } else {
            format!("{} bb", bb(self.total))
        }
    }

    fn avg(&self) -> String {
        if self.graded == 0 {
            "—".into()
        } else {
            format!("{} bb", bb(self.total / self.graded as f64))
        }
    }
}
fn summary(ui: &Ui, r: Rect, rows: &[(usize, &Answer)]) {
    let mut seats = [Stats::default(), Stats::default()];
    let mut all = Stats::default();
    for &(_, a) in rows {
        all.add(a.grade);
        seats[usize::from(a.ip)].add(a.grade);
    }
    let items = [
        ("Graded", format!("{} of {}", all.graded, rows.len()), MINT),
        (
            "Missed target",
            (rows.len() - all.graded).to_string(),
            if rows.len() > all.graded { GOLD } else { TEXT },
        ),
        ("Total EV loss", all.sum(), TEXT),
        ("Per graded answer", all.avg(), TEXT),
    ];
    let w = (r.width() + 10.) / 4.;
    for (i, (title, value, col)) in items.into_iter().enumerate() {
        let p = r.min + vec2(i as f32 * w, 116.);
        ui.painter()
            .rect_filled(Rect::from_min_size(p, vec2(w - 10., 68.)), 9, WELL);
        label(ui, p + vec2(14., 19.), title, 14., MUTED);
        ui.painter().text(
            p + vec2(14., 47.),
            Align2::LEFT_CENTER,
            &value,
            fit(ui, &value, 22., w - 36.),
            col,
        );
    }
    for (i, s) in seats.iter().enumerate() {
        let p = r.min + vec2(i as f32 * 2. * w + 12., 207.);
        heading(
            ui,
            p,
            ["Out of position", "In position"][i],
            15.,
            [BLUE, MINT][i],
        );
        label(
            ui,
            p + vec2(124., 0.),
            format!("{} graded    ·    Avg loss  {}", s.graded, s.avg()),
            14.,
            TEXT,
        );
    }
    ui.painter()
        .hline(r.x_range(), r.top() + 230., Stroke::new(1., LINE));
}

fn select(ui: &Ui, r: Rect, name: &str, selected: bool) -> bool {
    let response = hit(ui, r, ("history", name));
    response
        .widget_info(|| WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), selected, name));
    ui.painter().rect_filled(r, 7, WELL);
    highlight(ui, r, &response, selected);
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        name,
        bold(14.),
        if selected { MINT } else { TEXT },
    );
    response.clicked()
}

fn highlight(ui: &Ui, r: Rect, response: &Response, selected: bool) {
    if selected {
        ui.painter().rect_filled(r, 7, rgb(26, 55, 60));
    }
    if response.has_focus() {
        outline(ui, r, 7, TEXT);
    } else if selected {
        outline(ui, r, 7, MINT);
    } else if response.hovered() {
        outline(ui, r, 7, MUTED);
    }
}
