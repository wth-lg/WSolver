//! A disposable experiment. Only a cloned spot ever receives a lock.
mod compare;
mod memory;
mod play;
mod presets;
mod preview;
mod rate;
mod replies;
mod rules;

use super::*;
use chop_solver::{cards::card_name, spot::Lock};
use rules::Rule;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{
    Arc, Weak,
    atomic::{AtomicBool, Ordering},
};
use wsolver::navigation::{Method, Solved, Tree};

type Job = Receiver<Result<Phase, String>>;

enum Task {
    Solve(Vec<(Lock, Scope)>, memory::Limit),
    Rate {
        key: String,
        target: f64,
        update: wsolver::postflop::frequency::Update,
    },
    Preview(preview::Request),
    Estimate(Vec<Lock>),
}

#[derive(Default)]
pub(super) struct Lab {
    pinned: Vec<Rule>,
    editor: Option<Editor>,
    job: Option<Job>,
    returning: bool,
}

#[derive(Clone, Copy, PartialEq, Debug, Hash, serde::Serialize, serde::Deserialize)]
enum Scope {
    Hand,
    Class,
    Range,
}

enum Phase {
    Draft,
    Running(Arc<AtomicBool>),
    Previewing(Arc<AtomicBool>),
    Measuring(Arc<AtomicBool>),
    Estimate(Box<wsolver::postflop::CompactEstimate>),
    Preview(Box<preview::Impact>),
    Cancelled,
    Failed(String),
    Ready(Box<play::Candidate>),
}

// Cancel previews and Compact work on edits, close or Study replacement. Lab retains the
// receiver until the worker returns, so the next run cannot overlap it.
impl Drop for Phase {
    fn drop(&mut self) {
        if let Self::Running(cancel) | Self::Previewing(cancel) | Self::Measuring(cancel) = self {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Draft,
    Pins,
    Rate,
}

struct Editor {
    node: usize,
    selected: usize,
    tab: Tab,
    rate: rate::Input,
    saved: Option<presets::Page>,
    opened: Option<String>,
    initial_focus: Option<&'static str>,
    large: bool,
    scope: Scope,
    fields: Vec<String>,
    phase: Phase,
    view: compare::Selection,
}

fn cards(hand: &Hand) -> String {
    hand.cards.map(card_name).concat()
}

// Accept only whole hundredths of a percent, including the last field.
fn hundredths(input: &str) -> Option<u32> {
    let s = input.trim();
    let (whole, fraction) = s.split_once('.').unwrap_or((s, ""));
    if whole.len() > 3
        || fraction.len() > 2
        || !whole
            .bytes()
            .chain(fraction.bytes())
            .all(|c| c.is_ascii_digit())
    {
        return None;
    }
    let n = whole.parse::<u32>().ok()? * 100
        + match fraction.len() {
            0 => 0,
            1 => fraction.parse::<u32>().ok()? * 10,
            _ => fraction.parse::<u32>().ok()?,
        };
    (n <= 10000).then_some(n)
}

// Put the rounding remainder on the largest share. Always show the new
// percentages for review before the user runs a solve.
fn normalized(weights: &[f32]) -> Vec<String> {
    let total: f32 = weights.iter().sum();
    let mut shares: Vec<_> = weights
        .iter()
        .map(|w| (w / total * 10000.).round() as i32)
        .collect();
    let remainder = 10000 - shares.iter().sum::<i32>();
    *shares.iter_mut().max().unwrap() += remainder;
    shares
        .into_iter()
        .map(|n| (n as f64 / 100.).to_string())
        .collect()
}

// A rounded single hand is not a class policy. Wait for an explicit edit.
fn draft(study: &Study, hand: &Hand) -> Vec<String> {
    if study.board.len() == 5 {
        vec![String::new(); hand.frequency.len()]
    } else {
        normalized(&hand.frequency)
    }
}

fn preview_limit(study: &Study, pinned: &[Rule]) -> Option<&'static str> {
    if study.board.len() != 5 {
        Some("Preview needs a river study.")
    } else if !pinned.is_empty() || !study.solved.tree().spot().locks.is_empty() {
        Some("Preview needs a draft without pins or locks.")
    } else {
        None
    }
}

fn worker_busy(ui: &Ui) -> bool {
    ui.data(|data| {
        data.get_temp::<Weak<()>>(slot())
            .is_some_and(|job| job.strong_count() > 0)
    })
}

impl Session {
    pub(in crate::desktop) fn experiment_notice(&self, ui: &Ui) -> Option<(bool, &'static str)> {
        if worker_busy(ui) {
            return Some((false, "Wait for the previous What if? job to finish."));
        }
        preview_limit(&self.study, &self.experiment.pinned)?;
        let hint = if memory::available(&self.study) {
            "Check memory and solve again with selected hands fixed."
        } else if self.study.board.len() != 5 {
            "Set a lock here. Preview mix needs a river Study."
        } else {
            "Review locks here. Preview mix needs a draft without pins or locks."
        };
        Some((true, hint))
    }

    pub(in crate::desktop) fn open_experiment(&mut self) {
        self.experiment
            .open(&self.study, self.node, self.selected, "Larger text");
    }

    pub(in crate::desktop) fn open_overall_rate(&mut self) {
        let editor = self
            .experiment
            .open(&self.study, self.node, self.selected, "Overall rate");
        editor.tab = Tab::Rate;
        editor.view.at_opening();
    }
}

impl Lab {
    fn poll(&mut self) {
        // Keep the single job slot occupied even if the edit was abandoned.
        let Some(job) = &self.job else { return };
        let result = match job.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Disconnected) => Err("The solver stopped unexpectedly.".into()),
            Err(TryRecvError::Empty) => return,
        };
        self.job = None;
        if let Some(editor) = &mut self.editor
            && matches!(
                editor.phase,
                Phase::Running(_) | Phase::Previewing(_) | Phase::Measuring(_)
            )
        {
            editor.phase = result.unwrap_or_else(Phase::Failed);
            if matches!(editor.phase, Phase::Ready(_))
                && let Some(name) = editor.rate.switch_focus()
            {
                editor.initial_focus = Some(name);
            }
        }
    }

    fn open(
        &mut self,
        study: &Study,
        node: usize,
        selected: usize,
        focus: &'static str,
    ) -> &mut Editor {
        let hand = &study.decisions[node].hands[selected];
        self.editor.insert(Editor {
            node,
            selected,
            tab: Tab::Draft,
            rate: rate::Input::new(study),
            saved: None,
            opened: None,
            initial_focus: Some(focus),
            large: false,
            scope: Scope::Hand,
            fields: draft(study, hand),
            phase: Phase::Draft,
            view: compare::Selection::new(study, node, hand),
        })
    }

    pub(super) fn show(&mut self, ui: &Ui, r: Rect, study: &Study, node: usize, selected: usize) {
        let area = rect(r.right() - 94., r.top() - 2., 94., 32.);
        let open = button_response(ui, area, "What if?", None);
        open.widget_info(|| WidgetInfo::labeled(Role::Button, true, "What if?"));
        if self.returning && ui.memory(|m| m.allows_interaction(ui.layer_id())) {
            open.request_focus();
            self.returning = false;
        }
        if open.clicked() && self.editor.is_none() {
            self.open(study, node, selected, "Hand");
        }
        let was_previewing = self
            .editor
            .as_ref()
            .is_some_and(|e| matches!(e.phase, Phase::Previewing(_)));
        let was_measuring = self
            .editor
            .as_ref()
            .is_some_and(|e| matches!(e.phase, Phase::Measuring(_)));
        self.poll();
        let Some(editor) = &mut self.editor else {
            return;
        };
        let playing = matches!(&editor.phase, Phase::Ready(c) if c.page == play::Page::Playing);
        let modal = Modal::new(Id::unique("study experiment"))
            .backdrop_color(if playing {
                BG
            } else {
                Color32::from_black_alpha(184)
            })
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(18)
                    .corner_radius(16)
                    .stroke(Stroke::new(1., LINE)),
            )
            .show(ui.ctx(), |ui| {
                ui.visuals_mut().extreme_bg_color = BG;
                ui.visuals_mut().widgets.inactive.weak_bg_fill = rgb(34, 44, 60);
                ui.visuals_mut().widgets.hovered.weak_bg_fill = rgb(48, 64, 83);
                let size =
                    (ui.ctx().content_rect().size() - Vec2::splat(60.)).min(vec2(1152., 680.));
                let (_, area) = ui.allocate_space(size);
                let min = area.min;
                let scale = editor.scale();
                if editor.rate.comparing {
                    return editor.runs(ui, area, study);
                }
                if let Phase::Ready(candidate) = &mut editor.phase
                    && playing
                {
                    return candidate.show(ui, area, scale);
                }
                if let Phase::Ready(candidate) = &mut editor.phase
                    && let Some(page) = &mut candidate.hands
                    && page.visible
                {
                    let back =
                        page.show(ui, area, study, &candidate.solved, scale, &mut editor.view);
                    if !page.visible {
                        editor.initial_focus = Some(rate::OPEN);
                    }
                    return back;
                }
                if let Phase::Ready(candidate) = &mut editor.phase
                    && let Some(page) = &mut candidate.replies
                    && !page.inspecting()
                {
                    let back = page.show(ui, area, study, &candidate.solved, scale);
                    if page.inspect(&mut editor.view, study) {
                        editor.initial_focus = Some(replies::RETURN);
                        ui.ctx().request_discard("Inspect reply hand");
                    }
                    return back;
                }
                if let Some(page) = &mut editor.saved {
                    if let Some((name, rules)) = page.show(ui, area, study, scale)
                        && self.pinned.is_empty()
                    {
                        self.pinned = rules;
                        editor.opened = Some(format!("Set {name} opened. Solve again to compare."));
                        editor.phase = Phase::Draft;
                        return true;
                    }
                    return control(
                        ui,
                        rect(area.right() - 160., min.y, 160., 40.),
                        page.back(),
                        None,
                        scale,
                    );
                }
                heading(ui, min + vec2(0., 18.), "What if?", 24. * scale, TEXT);
                editor.tabs(ui, min, self.pinned.len(), study);
                if !ui.is_sizing_pass()
                    && let Some(target) = editor.initial_focus.take()
                {
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(target)));
                }
                let subtitle = if matches!(&editor.phase, Phase::Ready(c) if c.replies.is_some()) {
                    let info = "Reply EV uses all opposing hands that reach this line.";
                    readout(
                        ui,
                        rect(min.x, min.y + 40., 500., 28.),
                        "reply pricing",
                        || info.into(),
                    );
                    info
                } else if editor.tab == Tab::Rate {
                    if self.pinned.is_empty() {
                        "One opening action. Each hand chooses its own mix."
                    } else {
                        "Pins stay in place and sit out this experiment."
                    }
                } else if study.board.len() == 5 {
                    "Study stays unchanged. Save or open sets in Pinned rules."
                } else {
                    "Study stays unchanged. Pins apply only to this Study."
                };
                label(ui, min + vec2(0., 55.), subtitle, 15. * scale, MUTED);
                for (i, c) in study.board.iter().enumerate() {
                    card(
                        ui,
                        rect(area.right() - 382. + i as f32 * 42., min.y + 5., 37., 52.),
                        *c,
                    );
                }
                let left = rect(
                    min.x,
                    min.y + 78.,
                    (area.width() - 618.).min(420.),
                    area.height() - 78.,
                );
                let busy = self.job.is_some() || worker_busy(ui);
                let right = area.with_min_x(left.right() + 20.).with_min_y(left.top());
                let mut run = match editor.tab {
                    Tab::Pins => editor.list(ui, left, study, &mut self.pinned, busy),
                    Tab::Draft => editor.rule(ui, left, study, &mut self.pinned, busy),
                    Tab::Rate => editor.overall(ui, left, study, busy),
                };
                if !busy && editor.tab == Tab::Rate && run.is_none() {
                    run = editor.alternate(ui, right, study);
                }
                if let Some(task) = run {
                    if matches!(task, Task::Rate { .. }) {
                        editor.view.at_opening();
                    }
                    match start(ui.ctx(), study, task) {
                        Ok((job, phase)) => {
                            self.job = Some(job);
                            editor.phase = phase;
                        }
                        Err(e) => editor.phase = Phase::Failed(e.to_string()),
                    }
                }
                let previewing = matches!(editor.phase, Phase::Previewing(_));
                let measuring = matches!(editor.phase, Phase::Measuring(_));
                if (measuring
                    || previewing
                    || matches!(editor.phase, Phase::Running(_))
                        && (editor.tab == Tab::Rate
                            || matches!(study.solved.method(), Method::Compact(_))))
                    && button(
                        ui,
                        rect(left.right() + 277., left.top(), 126., 34.),
                        if measuring {
                            "Cancel check"
                        } else if previewing {
                            "Cancel preview"
                        } else {
                            "Cancel solve"
                        },
                        None,
                    )
                {
                    editor.phase = Phase::Cancelled;
                }

                if let Phase::Estimate(estimate) = &editor.phase {
                    if was_measuring
                        && ui.memory(|m| {
                            m.focused().is_none_or(|id| {
                                id == ui.make_persistent_id("Check memory")
                                    || id == ui.make_persistent_id("Cancel check")
                            })
                        })
                    {
                        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Back to hands")));
                    }
                    if memory::show(ui, right, study, estimate, scale) {
                        editor.phase = Phase::Draft;
                        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Check memory")));
                        ui.ctx().request_discard("Return from memory check");
                    }
                } else if let Phase::Preview(impact) = &mut editor.phase {
                    if was_previewing
                        && ui.memory(|m| {
                            m.focused().is_none_or(|id| {
                                id == ui.make_persistent_id("Preview mix")
                                    || id == ui.make_persistent_id("Cancel preview")
                            })
                        })
                    {
                        ui.memory_mut(|m| {
                            m.request_focus(ui.make_persistent_id("Compare decisions"))
                        });
                    }
                    if impact.show(ui, right, study, editor.node, &editor.fields, scale) {
                        editor.phase = Phase::Draft;
                        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Preview mix")));
                        ui.ctx().request_discard("Return to decisions");
                    }
                } else {
                    editor.view.show(
                        ui,
                        right,
                        study,
                        &editor.phase,
                        (editor.comparison(self.pinned.len()), &editor.rate),
                        scale,
                    );
                    if let Phase::Ready(candidate) = &mut editor.phase {
                        if let Some(page) = &mut candidate.replies {
                            if control(
                                ui,
                                rect(right.left() + 240., right.top(), 142., 34.),
                                replies::RETURN,
                                None,
                                scale,
                            ) {
                                page.resume(&mut editor.view);
                                ui.ctx().request_discard("Return to hand changes");
                            }
                        } else {
                            let selected = editor.view.selected(study);
                            candidate.replies = replies::offer(
                                ui,
                                right,
                                study,
                                &candidate.solved,
                                selected,
                                scale,
                            );
                            if study.board.len() == 5 && editor.tab != Tab::Rate {
                                candidate.offer(ui, right, scale);
                            }
                        }
                    }
                    if control(
                        ui,
                        rect(right.left() + 394., left.top(), 148., 34.),
                        "Use as draft",
                        None,
                        scale,
                    ) {
                        editor.load(study);
                        ui.ctx().request_discard("Change draft");
                    }
                }
                control(
                    ui,
                    rect(area.right() - 158., min.y + 9., 158., 40.),
                    "Back to Study",
                    None,
                    scale,
                )
            });
        if modal.inner || modal.should_close() {
            if editor.rate.comparing {
                editor.rate.comparing = false;
                editor.initial_focus = Some(rate::OPEN_RUNS);
                ui.ctx().request_discard("Return from comparison");
                return;
            }
            if let Phase::Ready(candidate) = &mut editor.phase
                && let Some(page) = &mut candidate.hands
                && page.visible
            {
                if page.close_exchange() {
                    ui.ctx().request_discard("Return to the filtered hands");
                    return;
                }
                page.visible = false;
                editor.initial_focus = Some(rate::OPEN);
                ui.ctx().request_discard("Return from opening hands");
                return;
            }
            if let Phase::Ready(candidate) = &mut editor.phase
                && let Some(page) = &mut candidate.replies
                && !(modal.inner && page.inspecting())
            {
                if page.inspecting() {
                    page.resume(&mut editor.view);
                } else if !page.close_detail() {
                    candidate.replies = None;
                    editor.initial_focus = Some(replies::OPEN);
                }
                ui.ctx().request_discard("Return from replies");
                return;
            }
            if let Phase::Ready(candidate) = &mut editor.phase
                && playing
            {
                candidate.page = play::Page::Returned;
                editor.initial_focus = Some(play::PLAY);
                ui.ctx().request_discard("Return to the comparison");
                return;
            }
            if let Some(page) = &mut editor.saved {
                if !page.cancel_delete() {
                    editor.saved = None;
                    editor.initial_focus = Some(if self.pinned.is_empty() {
                        "Open rules"
                    } else {
                        "Save rules"
                    });
                }
                ui.ctx().request_discard("Return from saved rules");
                return;
            }
            self.editor = None;
            self.returning = true;
            ui.ctx().request_discard("Return from What if");
        }
    }
}

fn note(ui: &Ui, area: Rect, text: &str, size: f32, color: Color32) {
    let galley = ui
        .painter()
        .layout(text.into(), FontId::proportional(size), color, area.width());
    ui.painter().galley(area.left_top(), galley, color);
    readout(ui, area, text, || text.to_owned());
}

// Keep the same focus IDs and keyboard activation as the Study buttons.
fn control(ui: &Ui, area: Rect, name: &str, accent: Option<Color32>, scale: f32) -> bool {
    let response = hit(ui, area, name);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, response.enabled(), name));
    let hot = response.hovered() || response.has_focus();
    let fill = accent.unwrap_or(rgb(34, 44, 60));
    ui.painter().rect_filled(
        area,
        8,
        if hot {
            fill.lerp_to_gamma(TEXT, 0.14)
        } else {
            fill
        },
    );
    if response.has_focus() {
        outline(ui, area.expand(2.), 10, TEXT);
    }
    ui.painter().text(
        area.center(),
        Align2::CENTER_CENTER,
        name,
        fit(ui, name, 15. * scale, area.width() - 12.),
        if accent.is_some() { INK } else { TEXT },
    );
    response.clicked()
}

fn toggle(ui: &Ui, area: Rect, titles: [&str; 2], state: &mut bool, scale: f32) -> bool {
    if !control(ui, area, titles[*state as usize], None, scale) {
        return false;
    }
    *state = !*state;
    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(titles[*state as usize])));
    true
}

fn line(node: &Decision) -> String {
    if node.path.is_empty() {
        "Street start".into()
    } else {
        // Two actions per row keep exact raise amounts inside the decision selector.
        let mut text = String::new();
        for (i, (_, name)) in node.path.iter().enumerate() {
            if i > 0 {
                text.push_str(if i == 2 { "\n" } else { " › " });
            }
            text.push_str(name);
        }
        text
    }
}

// A Study can be replaced while its worker is finishing. Only the worker
// holds this slot alive. Its result channel belongs to the original Lab.
fn slot() -> Id {
    Id::unique("What if worker")
}

fn start(ctx: &Context, study: &Study, task: Task) -> std::io::Result<(Job, Phase)> {
    let solved = study.solved.clone();
    let river = study.board.len() == 5;
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = cancel.clone();
    let phase = match &task {
        Task::Solve(..) | Task::Rate { .. } => Phase::Running(cancel),
        Task::Preview(_) => Phase::Previewing(cancel),
        Task::Estimate(_) => Phase::Measuring(cancel),
    };
    let (tx, rx) = mpsc::channel();
    let worker = Arc::new(());
    ctx.data_mut(|data| data.insert_temp(slot(), Arc::downgrade(&worker)));
    let ctx = ctx.clone();

    std::thread::Builder::new().spawn(move || {
        let answer = match task {
            Task::Estimate(locks) => memory::check(&solved, locks, &stop)
                .map_err(|e| format!("Memory check unavailable · {e}")),
            Task::Preview(request) => request
                .evaluate(&solved, &stop)
                .map(|impact| Phase::Preview(Box::new(impact)))
                .map_err(|e| format!("Preview unavailable · {e}")),
            Task::Rate {
                key,
                target,
                update,
            } => rate::solve(&solved, &key, target, update, &stop),
            Task::Solve(rules, limit) => {
                let method = *solved.method();
                let mut spot = solved.tree().spot().clone();
                drop(solved);
                if let memory::Limit::Once(mib) = limit {
                    spot.max_memory_mb = mib;
                }
                let (locks, scopes): (Vec<_>, Vec<_>) = rules.into_iter().unzip();
                spot.locks.extend(locks);
                solve(spot, method, river, &stop)
                    .map(|result| {
                        Phase::Ready(Box::new(play::Candidate::new(result, scopes, river)))
                    })
                    .map_err(|e| format!("Solve failed · {e}"))
            }
        };
        let _ = tx.send(answer);
        drop(worker);
        ctx.request_repaint();
    })?;
    Ok((rx, phase))
}

fn solve(
    spot: wsolver::Spot,
    method: Method,
    river: bool,
    stop: &AtomicBool,
) -> Result<Solved, String> {
    let tree = Tree::new(spot)?;
    match method {
        Method::Native => tree.solve(),
        Method::Compact(info) => tree
            .solve_compact(info.schedule, info.requested, stop, |_| {})
            .map_err(|e| {
                if e.ends_with("above max_memory_mb") && river {
                    "This solve exceeds the memory limit. Narrow the ranges or raise Memory in Solve settings, then solve Study again.".to_owned()
                } else if e.ends_with("above max_memory_mb") {
                    "This solve exceeds the memory limit. Choose Check memory to review your options.".to_owned()
                } else {
                    e
                }
            }),
    }
}

impl Editor {
    fn tabs(&mut self, ui: &Ui, min: Pos2, count: usize, study: &Study) {
        let previous = self.tab;
        let scale = self.scale();
        for (tab, title, left, width) in [
            (Tab::Draft, "Draft", 129., 62.),
            (Tab::Pins, &format!("Pinned rules · {count}"), 198., 139.),
            (Tab::Rate, "Overall rate", 344., 111.),
        ] {
            if control(
                ui,
                rect(min.x + left, min.y, width, 36.),
                title,
                (self.tab == tab).then_some(MINT),
                scale,
            ) {
                self.tab = tab;
            }
        }
        if previous != self.tab {
            if self.tab == Tab::Rate || previous == Tab::Rate {
                self.rate.other = None;
                self.phase = Phase::Draft;
                if self.tab == Tab::Rate {
                    self.view.at_opening();
                } else {
                    self.view = compare::Selection::new(
                        study,
                        self.node,
                        &study.decisions[self.node].hands[self.selected],
                    );
                }
                ui.ctx().request_discard("Change experiment");
            } else if matches!(
                self.phase,
                Phase::Measuring(_) | Phase::Estimate(_) | Phase::Previewing(_) | Phase::Preview(_)
            ) {
                self.phase = Phase::Draft;
            }
        }
        if toggle(
            ui,
            rect(min.x + 462., min.y, 111., 36.),
            ["Larger text", "Normal text"],
            &mut self.large,
            scale,
        ) {
            ui.ctx().request_discard("Resize What if text");
        }
    }

    fn comparison(&self, count: usize) -> Tab {
        if self.tab == Tab::Rate {
            Tab::Rate
        } else if count == 0 {
            Tab::Draft
        } else {
            Tab::Pins
        }
    }

    fn scale(&self) -> f32 {
        if self.large { 1.25 } else { 1. }
    }

    fn load(&mut self, study: &Study) {
        self.rate.other = None;
        let (index, combo) = self.view.selected(study);
        let hands = &study.decisions[index].hands;
        if let Some(i) = hands.iter().position(|h| cards(h) == combo) {
            self.node = index;
            self.selected = i;
            self.scope = Scope::Hand;
            self.fields = draft(study, &hands[i]);
            self.phase = Phase::Draft;
            self.tab = Tab::Draft;
        } else {
            self.phase = Phase::Failed(format!(
                "{combo} is blocked, unreachable or missing EVs here. Your draft is unchanged."
            ));
        }
    }

    fn rule(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        study: &Study,
        pinned: &mut Vec<Rule>,
        busy: bool,
    ) -> Option<Task> {
        let node = &study.decisions[self.node];
        let hand = &node.hands[self.selected];
        ui.painter().rect_filled(r, 12, WELL);
        let x = r.left() + 16.;
        let y = r.top();
        let scale = self.scale();
        let width = r.width() - 32.;
        let end = x + width;
        let status_y = r.bottom() - 144.;
        heading(
            ui,
            pos2(x, y + 22.),
            format!("Editing   ·   {}", node.position),
            18. * scale,
            TEXT,
        );
        let path = line(node);
        ui.painter().text(
            pos2(x, y + 52.),
            Align2::LEFT_CENTER,
            &path,
            fit(ui, &path, 14. * scale, width),
            MUTED,
        );
        readout(ui, rect(x, y, width, 70.), "draft seat", || {
            format!(
                "Editing {}. Board {}. {path}. {}",
                node.position,
                study
                    .board
                    .iter()
                    .copied()
                    .map(card_name)
                    .collect::<Vec<_>>()
                    .join(" "),
                match self.scope {
                    Scope::Hand => cards(hand),
                    Scope::Class => class(hand.cell()),
                    Scope::Range => "Live range".into(),
                }
            )
        });
        let mut changed = false;
        for (i, (scope, name)) in [
            (Scope::Hand, "Hand"),
            (Scope::Class, "Class"),
            (Scope::Range, "Range"),
        ]
        .into_iter()
        .enumerate()
        {
            let slot = (width + 8.) / 3.;
            if control(
                ui,
                rect(x + i as f32 * slot, y + 78., slot - 8., 36.),
                name,
                (self.scope == scope).then_some(MINT),
                scale,
            ) && self.scope != scope
            {
                self.scope = scope;
                if study.board.len() == 5 {
                    self.fields = draft(study, hand);
                }
                changed = true;
            }
        }
        let cell = hand.cell();
        match self.scope {
            Scope::Hand => {
                for (i, c) in hand.cards.iter().enumerate() {
                    card(ui, rect(x + i as f32 * 34., y + 120., 30., 42.), *c);
                }
                label(
                    ui,
                    pos2(x + 78., y + 141.),
                    format!("{} only", cards(hand)),
                    16. * scale,
                    TEXT,
                );
            }
            Scope::Class => label(
                ui,
                pos2(x, y + 141.),
                if node.missing_ev > 0. {
                    format!("All live {} hands", class(cell))
                } else {
                    let n = node.cells[cell].indices.len();
                    format!(
                        "{}   ·   {n} live {}",
                        class(cell),
                        if n == 1 { "hand" } else { "hands" }
                    )
                },
                16. * scale,
                TEXT,
            ),
            Scope::Range => label(
                ui,
                pos2(x, y + 141.),
                if node.missing_ev > 0. {
                    "All original live hands".into()
                } else {
                    let n = node.hands.len();
                    format!(
                        "Live range   ·   {n} {}",
                        if n == 1 { "hand" } else { "hands" }
                    )
                },
                16. * scale,
                TEXT,
            ),
        }
        let input = 82. * scale;
        let original = end - input - 14.;
        let pure = width - input - 96.;
        label(ui, pos2(x, y + 178.), "Always (bb)", 14. * scale, MUTED);
        right(ui, pos2(original, y + 178.), "Original", 14. * scale, MUTED);
        right(ui, pos2(end, y + 178.), "Set each (%)", 14. * scale, MUTED);
        let step = ((status_y - y - 210.) / node.actions.len() as f32).min(56.);
        let height = (step - 5.).min(42.);
        for (i, a) in node.actions.iter().enumerate() {
            let (name, color) = action(a, i);
            let top = y + 196. + step * i as f32;
            ui.painter()
                .rect_filled(rect(x, top + 5., 4., height - 10.), 2, color);
            if control(
                ui,
                rect(x + 8., top, pure - 8., height),
                &format!("{name} only"),
                None,
                scale,
            ) {
                self.fields.fill("0".into());
                self.fields[i] = "100".into();
                changed = true;
                ui.ctx().request_discard("Reflect pure action");
            }
            let prior = match self.scope {
                Scope::Hand => Some(f64::from(hand.frequency[i])),
                _ if node.missing_ev > 0. => None,
                Scope::Class => Some(node.cells[cell].mix[i]),
                Scope::Range => Some(node.mix[i]),
            };
            let prior = prior.map_or_else(|| "—".into(), reach);
            right(
                ui,
                pos2(original, top + height / 2.),
                &prior,
                15. * scale,
                TEXT,
            );
            let field = ui.put(
                rect(end - input, top, input, height),
                TextEdit::singleline(&mut self.fields[i])
                    .id(ui.make_persistent_id(("mix", self.node, self.selected, self.scope, i)))
                    .char_limit(24)
                    .hint_text("—")
                    .font(FontId::proportional(16. * scale))
                    .align(Align2::LEFT_CENTER)
                    .margin(Margin::symmetric(7, 3)),
            );
            ui.ctx().accesskit_node_builder(field.id, |n| {
                n.set_label(format!("{name}, original {prior}, set percent per hand"))
            });
            changed |= field.changed();
        }
        if node.actions.len() <= 2 {
            let caption = match self.scope {
                Scope::Hand => "Pick a move or type a mix for this hand.",
                _ if node.missing_ev > 0. => "Includes hands without action EVs.",
                _ => "Original mix weighted by deal share.",
            };
            note(
                ui,
                rect(x, y + 318., width, 56.),
                caption,
                14. * scale,
                MUTED,
            );
        }
        let untouched = self.fields.iter().all(String::is_empty);
        let mix = self
            .fields
            .iter()
            .map(|s| hundredths(s))
            .collect::<Option<Vec<_>>>();
        let total = mix.as_ref().map(|p| p.iter().sum::<u32>());
        let valid = total == Some(10000);
        let status = match total {
            None if untouched => "Original mixes intact".into(),
            None => "Use 0–100, up to two decimals.".into(),
            Some(10000) => "Total 100%".into(),
            Some(n) => format!("Total {:.2}%", n as f64 / 100.),
        };
        let color = if untouched {
            TEXT
        } else if valid {
            MINT
        } else {
            GOLD
        };
        label(ui, pos2(x, status_y), &status, 14. * scale, color);
        readout(
            ui,
            rect(x, status_y - 14., width, 28.),
            "mix status",
            || status.clone(),
        );
        if valid {
            right(
                ui,
                pos2(end, status_y),
                if node
                    .actions
                    .iter()
                    .any(|a| a.kind == wsolver::navigation::Kind::Raise)
                {
                    "Raises are totals"
                } else {
                    "Mix in 0.01% steps"
                },
                14. * scale,
                MUTED,
            );
        }
        if let Some(values) = &mix
            && total.is_some_and(|t| t > 0)
            && !valid
            && control(
                ui,
                rect(end - 115., status_y - 16., 115., 32.),
                "Normalize",
                None,
                scale,
            )
        {
            self.fields = normalized(&values.iter().map(|x| *x as f32).collect::<Vec<_>>());
            changed = true;
            ui.ctx().request_discard("Review normalized mix");
        }
        if untouched
            && control(
                ui,
                rect(end - 140., status_y - 17., 140., 34.),
                &format!("Use {} mix", cards(hand)),
                None,
                scale,
            )
        {
            self.fields = normalized(&hand.frequency);
            changed = true;
            ui.ctx().request_discard("Review copied percentages");
        }
        if changed {
            self.phase = Phase::Draft;
        }
        let preview = rect(x, status_y + 25., width, 42.);
        let run = rect(x, status_y + 78., width, 36.);
        let mut check = false;
        if memory::available(study) {
            if !pinned.is_empty() {
                note(
                    ui,
                    preview,
                    "Check memory in Pinned rules.",
                    14. * scale,
                    MUTED,
                );
            } else if valid {
                check = memory::offer(ui, preview, &self.phase, busy, scale);
            } else {
                note(
                    ui,
                    preview,
                    "Set a total of 100% to check memory.",
                    14. * scale,
                    MUTED,
                );
            }
        } else if let Some(reason) = preview_limit(study, pinned) {
            note(ui, preview, reason, 14. * scale, GOLD);
        } else if matches!(self.phase, Phase::Preview(_)) {
            if control(ui, preview, "Reset mix", None, scale) {
                self.fields = draft(study, hand);
                self.phase = Phase::Draft;
                ui.ctx().request_discard("Reset mix");
                return None;
            }
        } else if !valid {
            let tip = if untouched {
                if node.actions.len() == 1 {
                    "Only one move. Its mix stays fixed.".to_owned()
                } else {
                    format!(
                        "Try {} only, then Preview mix.",
                        action(&node.actions[0], 0).0
                    )
                }
            } else {
                "Enter a total of 100% to preview.".to_owned()
            };
            note(
                ui,
                preview,
                &tip,
                15. * scale,
                if untouched { MINT } else { GOLD },
            );
        } else if !busy
            && !matches!(self.phase, Phase::Ready(_))
            && control(ui, preview, "Preview mix", Some(MINT), scale)
        {
            return Some(Task::Preview(preview::Request {
                index: self.node,
                scope: self.scope,
                selected: hand.cards,
                mix: mix?,
            }));
        }
        let Some(mix) = mix.filter(|_| valid) else {
            if untouched {
                note(
                    ui,
                    run,
                    "Or enter percentages totaling 100%.",
                    14. * scale,
                    MUTED,
                );
            }
            return None;
        };
        let pin = control(ui, run.with_max_x(x + 114.), "Pin rule", None, scale);
        let run = run.with_min_x(x + 122.);
        let solve = if !pinned.is_empty() {
            if control(ui, run, "View pinned rules", None, scale) {
                self.tab = Tab::Pins;
            }
            None
        } else if matches!(self.phase, Phase::Ready(_)) {
            if control(ui, run, "Clear lock", None, scale) {
                self.scope = Scope::Hand;
                self.fields = draft(study, hand);
                self.phase = Phase::Draft;
                ui.ctx().request_discard("Restore default mix");
            }
            None
        } else {
            self.solve_button(ui, run, busy, "Solve with lock")
        };
        if pinned.is_empty() && !matches!(self.phase, Phase::Ready(_)) {
            label(
                ui,
                pos2(x, status_y + 130.),
                "Solve again with this mix fixed.",
                14. * scale,
                MUTED,
            );
        }
        if pin || solve.is_some() || check {
            match Rule::new(study, self, mix, pinned) {
                Ok(rule) if pin => {
                    self.opened = None;
                    pinned.push(rule);
                    self.tab = Tab::Pins;
                    self.phase = Phase::Draft;
                    ui.ctx().request_discard("Show pinned rules");
                }
                Ok(rule) if check => return Some(Task::Estimate(vec![rule.lock(study)])),
                Ok(rule) => return Some(Task::Solve(vec![(rule.lock(study), rule.scope)], solve?)),
                Err(e) => self.phase = Phase::Failed(e),
            }
        }
        None
    }

    fn solve_button(&self, ui: &Ui, run: Rect, busy: bool, title: &str) -> Option<memory::Limit> {
        if busy {
            let caption = match self.phase {
                Phase::Running(_) => "Solving…",
                Phase::Previewing(_) => "Previewing…",
                Phase::Measuring(_) => "Checking memory…",
                _ => "Finishing prior run…",
            };
            outline(ui, run, 8, LINE);
            ui.painter().text(
                run.center(),
                Align2::CENTER_CENTER,
                caption,
                bold(15.),
                MUTED,
            );
            None
        } else {
            memory::Limit::button(ui, run, self, title)
        }
    }
}
