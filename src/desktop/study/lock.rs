//! A disposable experiment. Only a cloned spot ever receives a lock.
mod compare;
mod preview;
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
    Solve(Vec<Lock>),
    Preview(preview::Request),
}

#[derive(Default)]
pub(super) struct Lab {
    pinned: Vec<Rule>,
    editor: Option<Editor>,
    job: Option<Job>,
    returning: bool,
}

#[derive(Clone, Copy, PartialEq, Debug, Hash)]
enum Scope {
    Hand,
    Class,
    Range,
}

enum Phase {
    Draft,
    Running(Arc<AtomicBool>),
    Previewing(Arc<AtomicBool>),
    Preview(Box<preview::Impact>),
    Cancelled,
    Failed(String),
    Ready(Box<Solved>),
}

// Cancel previews and Compact work on edits, close or Study replacement. Lab retains the
// receiver until the worker returns, so the next run cannot overlap it.
impl Drop for Phase {
    fn drop(&mut self) {
        if let Self::Running(cancel) | Self::Previewing(cancel) = self {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

struct Editor {
    node: usize,
    selected: usize,
    listing: bool,
    focus_scope: bool,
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
            && matches!(editor.phase, Phase::Running(_) | Phase::Previewing(_))
        {
            editor.phase = result.unwrap_or_else(Phase::Failed);
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, r: Rect, study: &Study, node: usize, selected: usize) {
        let original = &study.decisions[node];
        let hand = &original.hands[selected];
        let area = rect(r.right() - 94., r.top() - 2., 94., 32.);
        let open = button_response(ui, area, "What if?", None);
        open.widget_info(|| WidgetInfo::labeled(Role::Button, true, "What if?"));
        if self.returning && ui.memory(|m| m.allows_interaction(ui.layer_id())) {
            open.request_focus();
            self.returning = false;
        }
        if open.clicked() && self.editor.is_none() {
            self.editor = Some(Editor {
                node,
                selected,
                listing: false,
                focus_scope: true,
                scope: Scope::Hand,
                fields: draft(study, hand),
                phase: Phase::Draft,
                view: compare::Selection::new(study, node, hand),
            });
        }
        let was_previewing = self
            .editor
            .as_ref()
            .is_some_and(|e| matches!(e.phase, Phase::Previewing(_)));
        self.poll();
        let Some(editor) = &mut self.editor else {
            return;
        };
        let modal = Modal::new(Id::unique("study experiment"))
            .backdrop_color(Color32::from_black_alpha(184))
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(22)
                    .corner_radius(16)
                    .stroke(Stroke::new(1., LINE)),
            )
            .show(ui.ctx(), |ui| {
                ui.visuals_mut().extreme_bg_color = BG;
                ui.visuals_mut().widgets.inactive.weak_bg_fill = rgb(34, 44, 60);
                ui.visuals_mut().widgets.hovered.weak_bg_fill = rgb(48, 64, 83);
                let (_, area) = ui.allocate_space(vec2(916., 566.));
                let min = area.min;
                heading(ui, min + vec2(0., 14.), "What if?", 25., TEXT);
                editor.tabs(ui, min, self.pinned.len());
                if editor.focus_scope && !ui.is_sizing_pass() {
                    editor.focus_scope = false;
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Hand")));
                }
                label(
                    ui,
                    min + vec2(0., 44.),
                    "Set one mix for all selected hands. Study stays unchanged.",
                    14.,
                    MUTED,
                );
                for (i, c) in study.board.iter().enumerate() {
                    card(
                        ui,
                        rect(min.x + 536. + i as f32 * 41., min.y + 2., 36., 50.),
                        *c,
                    );
                }
                let left = rect(min.x, min.y + 74., 308., 492.);
                let busy = self.job.is_some()
                    || ui.data(|data| {
                        data.get_temp::<Weak<()>>(slot())
                            .is_some_and(|job| job.strong_count() > 0)
                    });
                let run = if editor.listing {
                    editor
                        .list(ui, left, study, &mut self.pinned, busy)
                        .map(Task::Solve)
                } else {
                    editor.rule(ui, left, study, &mut self.pinned, busy)
                };
                if let Some(task) = run {
                    match start(ui.ctx(), study, task) {
                        Ok((job, phase)) => {
                            self.job = Some(job);
                            editor.phase = phase;
                        }
                        Err(e) => editor.phase = Phase::Failed(e.to_string()),
                    }
                }
                let measuring = matches!(editor.phase, Phase::Previewing(_));
                if (measuring
                    || matches!(editor.phase, Phase::Running(_))
                        && matches!(study.solved.method(), Method::Compact(_)))
                    && button(
                        ui,
                        rect(left.right() + 233., left.top(), 122., 32.),
                        if measuring {
                            "Cancel preview"
                        } else {
                            "Cancel solve"
                        },
                        None,
                    )
                {
                    editor.phase = Phase::Cancelled;
                }
                let right = area.with_min_x(left.right() + 26.).with_min_y(left.top());
                if let Phase::Preview(impact) = &mut editor.phase {
                    if was_previewing {
                        ui.memory_mut(|m| {
                            m.request_focus(ui.make_persistent_id("Compare decisions"))
                        });
                    }
                    if impact.show(ui, right, study, editor.node, &editor.fields) {
                        editor.phase = Phase::Draft;
                        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Preview mix")));
                        ui.ctx().request_discard("Return to decisions");
                    }
                } else {
                    editor
                        .view
                        .show(ui, right, study, &editor.phase, self.pinned.len());
                    if button(
                        ui,
                        rect(area.right() - 232., left.top(), 134., 32.),
                        "Use as draft",
                        None,
                    ) {
                        editor.load(study);
                        ui.ctx().request_discard("Change draft");
                    }
                }
                button(
                    ui,
                    rect(area.right() - 144., min.y + 8., 144., 38.),
                    "Back to Study",
                    None,
                )
            });
        if modal.inner || modal.should_close() {
            self.editor = None;
            self.returning = true;
            ui.ctx().request_discard("Return from What if");
        }
    }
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
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = cancel.clone();
    let phase = match &task {
        Task::Solve(_) => Phase::Running(cancel),
        Task::Preview(_) => Phase::Previewing(cancel),
    };
    let (tx, rx) = mpsc::channel();
    let worker = Arc::new(());
    ctx.data_mut(|data| data.insert_temp(slot(), Arc::downgrade(&worker)));
    let ctx = ctx.clone();

    std::thread::Builder::new().spawn(move || {
        let answer = match task {
            Task::Preview(request) => request
                .evaluate(&solved, &stop)
                .map(|impact| Phase::Preview(Box::new(impact)))
                .map_err(|e| format!("Preview unavailable · {e}")),
            Task::Solve(rules) => {
                let method = *solved.method();
                let mut spot = solved.tree().spot().clone();
                drop(solved);
                spot.locks.extend(rules);
                solve(spot, method, &stop)
                    .map(|result| Phase::Ready(Box::new(result)))
                    .map_err(|e| format!("Solve failed · {e}"))
            }
        };
        let _ = tx.send(answer);
        drop(worker);
        ctx.request_repaint();
    })?;
    Ok((rx, phase))
}

fn solve(spot: wsolver::Spot, method: Method, stop: &AtomicBool) -> Result<Solved, String> {
    let tree = Tree::new(spot)?;
    match method {
        Method::Native => tree.solve(),
        Method::Compact(info) => tree
            .solve_compact(info.schedule, info.requested, stop, |_| {})
            .map_err(|e| {
                if e.ends_with("above max_memory_mb") {
                    "Separate runouts exceed this memory limit. Narrow the ranges or raise Memory in Solve settings, then solve Study again.".to_owned()
                } else {
                    e
                }
            }),
    }
}

impl Editor {
    fn tabs(&mut self, ui: &Ui, min: Pos2, count: usize) {
        if button(
            ui,
            rect(min.x + 148., min.y - 3., 90., 33.),
            "Draft",
            (!self.listing).then_some(MINT),
        ) {
            self.listing = false;
        }
        if button(
            ui,
            rect(min.x + 246., min.y - 3., 142., 33.),
            &format!("Pinned rules · {count}"),
            self.listing.then_some(MINT),
        ) {
            self.listing = true;
            if matches!(self.phase, Phase::Previewing(_) | Phase::Preview(_)) {
                self.phase = Phase::Draft;
            }
        }
    }

    fn load(&mut self, study: &Study) {
        let (index, combo) = self.view.selected(study);
        let hands = &study.decisions[index].hands;
        if let Some(i) = hands.iter().position(|h| cards(h) == combo) {
            self.node = index;
            self.selected = i;
            self.scope = Scope::Hand;
            self.fields = draft(study, &hands[i]);
            self.phase = Phase::Draft;
            self.listing = false;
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
        heading(
            ui,
            pos2(x, y + 22.),
            format!("Editing   ·   {}", node.position),
            18.,
            TEXT,
        );
        let path = line(node);
        ui.painter().text(
            pos2(x, y + 52.),
            Align2::LEFT_CENTER,
            &path,
            fit(ui, &path, 14., 276.),
            MUTED,
        );
        readout(ui, rect(x, y, 276., 70.), "draft seat", || {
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
            if button(
                ui,
                rect(x + i as f32 * 94., y + 74., 88., 34.),
                name,
                (self.scope == scope).then_some(MINT),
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
                    15.,
                    TEXT,
                );
            }
            Scope::Class => label(
                ui,
                pos2(x, y + 141.),
                if node.missing_ev > 0. {
                    format!("All live {} hands", class(cell))
                } else {
                    format!(
                        "{}   ·   {} live in the original",
                        class(cell),
                        node.cells[cell].indices.len()
                    )
                },
                15.,
                TEXT,
            ),
            Scope::Range => label(
                ui,
                pos2(x, y + 141.),
                if node.missing_ev > 0. {
                    "All original live hands".into()
                } else {
                    format!("All {} original live hands", node.hands.len())
                },
                15.,
                TEXT,
            ),
        }
        label(ui, pos2(x, y + 178.), "Always (bb)", 13., MUTED);
        right(ui, pos2(x + 183., y + 178.), "Original", 13., MUTED);
        right(ui, pos2(x + 276., y + 178.), "Set each (%)", 13., MUTED);
        let step = (151. / node.actions.len() as f32).min(51.);
        let height = (step - 4.).min(34.);
        for (i, a) in node.actions.iter().enumerate() {
            let (name, color) = action(a, i);
            let top = y + 191. + step * i as f32;
            ui.painter()
                .rect_filled(rect(x, top + 5., 4., height - 10.), 2, color);
            if button(
                ui,
                rect(x + 8., top, 108., height),
                &format!("{name} only"),
                None,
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
            right(ui, pos2(x + 183., top + height / 2.), &prior, 14., TEXT);
            let field = ui.put(
                rect(x + 194., top, 82., height),
                TextEdit::singleline(&mut self.fields[i])
                    .id(ui.make_persistent_id(("mix", self.node, self.selected, self.scope, i)))
                    .char_limit(24)
                    .hint_text("—")
                    .font(FontId::proportional(16.))
                    .margin(Margin::symmetric(7, 3)),
            );
            ui.ctx().accesskit_node_builder(field.id, |n| {
                n.set_label(format!("{name}, original {prior}, set percent per hand"))
            });
            changed |= field.changed();
        }
        if node.actions.len() == 2 {
            let caption = match self.scope {
                Scope::Hand => "Use a move or enter a mix for this hand.",
                _ if node.missing_ev > 0. => "Preview includes hands without action EVs.",
                _ => "Original mix weighted by deal share.",
            };
            label(ui, pos2(x, y + 327.), caption, 13., MUTED);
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
            None => "Use 0–100 with up to two decimals.".into(),
            Some(10000) => "Total 100%".into(),
            Some(n) => format!("Total {:.2}% of 100%", n as f64 / 100.),
        };
        label(
            ui,
            pos2(x, y + 356.),
            status,
            14.,
            if untouched {
                TEXT
            } else if valid {
                MINT
            } else {
                GOLD
            },
        );
        if valid {
            right(
                ui,
                pos2(x + 276., y + 356.),
                "Mix in 0.01% steps",
                13.,
                MUTED,
            );
        }
        if let Some(values) = &mix
            && total.is_some_and(|t| t > 0)
            && !valid
            && button(ui, rect(x + 174., y + 341., 102., 31.), "Normalize", None)
        {
            self.fields = normalized(&values.iter().map(|x| *x as f32).collect::<Vec<_>>());
            changed = true;
            ui.ctx().request_discard("Review normalized mix");
        }
        if untouched
            && button(
                ui,
                rect(x + 149., y + 341., 127., 31.),
                &format!("Use {} mix", cards(hand)),
                None,
            )
        {
            self.fields = normalized(&hand.frequency);
            changed = true;
            ui.ctx().request_discard("Review copied percentages");
        }
        if changed {
            self.phase = Phase::Draft;
        }
        let run = rect(x, y + 430., 276., 44.);
        let note = pos2(x, y + 398.);
        if study.board.len() != 5 {
            label(ui, note, "Preview needs a river study.", 14., MUTED);
        } else if !pinned.is_empty() || !study.solved.tree().spot().locks.is_empty() {
            label(
                ui,
                note,
                "Preview needs a draft without pins or locks.",
                13.,
                GOLD,
            );
        } else if untouched && node.actions.len() == 1 {
            label(ui, note, "Only one move. Its mix stays fixed.", 14., MUTED);
        } else if untouched {
            label(
                ui,
                note,
                format!(
                    "Try {} only, then Preview mix.",
                    action(&node.actions[0], 0).0
                ),
                14.,
                MINT,
            );
        } else if matches!(self.phase, Phase::Preview(_)) {
            if button(ui, rect(x, y + 380., 276., 36.), "Reset mix", None) {
                self.fields = draft(study, hand);
                self.phase = Phase::Draft;
                ui.ctx().request_discard("Reset mix");
                return None;
            }
        } else if valid
            && !busy
            && !matches!(self.phase, Phase::Ready(_))
            && button(ui, rect(x, y + 380., 276., 36.), "Preview mix", Some(MINT))
        {
            return Some(Task::Preview(preview::Request {
                index: self.node,
                scope: self.scope,
                selected: hand.cards,
                mix: mix?,
            }));
        }
        let Some(mix) = mix.filter(|_| valid) else {
            label(
                ui,
                run.left_center(),
                if untouched {
                    "Or enter percentages totaling 100%."
                } else {
                    "Enter a 100% mix"
                },
                14.,
                MUTED,
            );
            return None;
        };
        let pin = button(
            ui,
            run.with_max_x(x + 108.),
            "Pin rule",
            (!pinned.is_empty()).then_some(MINT),
        );
        let run = run.with_min_x(x + 116.);
        let solve = if !pinned.is_empty() {
            if button(ui, run, "View pinned rules", None) {
                self.listing = true;
            }
            false
        } else if matches!(self.phase, Phase::Ready(_)) {
            if button(ui, run, "Clear lock", None) {
                self.scope = Scope::Hand;
                self.fields = draft(study, hand);
                self.phase = Phase::Draft;
                ui.ctx().request_discard("Restore default mix");
            }
            false
        } else {
            self.solve_button(ui, run, busy, "Solve with lock")
        };
        if pin || solve {
            match Rule::new(study, self, mix, pinned) {
                Ok(rule) if pin => {
                    pinned.push(rule);
                    self.listing = true;
                    self.phase = Phase::Draft;
                    ui.ctx().request_discard("Show pinned rules");
                }
                Ok(rule) => return Some(Task::Solve(vec![rule.lock(study)])),
                Err(e) => self.phase = Phase::Failed(e),
            }
        }
        None
    }

    fn solve_button(&self, ui: &Ui, run: Rect, busy: bool, title: &str) -> bool {
        if busy {
            let caption = match self.phase {
                Phase::Running(_) => "Solving…",
                Phase::Previewing(_) => "Previewing…",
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
            false
        } else {
            let primary = self.listing || matches!(self.phase, Phase::Preview(_));
            button(ui, run, title, primary.then_some(MINT))
        }
    }
}
