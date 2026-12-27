//! A disposable experiment. Only a cloned spot ever receives a lock.
mod compare;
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

type Job = Receiver<Result<Solved, String>>;

#[derive(Default)]
pub(super) struct Lab {
    pinned: Vec<Rule>,
    editor: Option<Editor>,
    job: Option<Job>,
}

#[derive(Clone, Copy, PartialEq)]
enum Scope {
    Hand,
    Class,
    Range,
}

enum Phase {
    Draft,
    Running(Arc<AtomicBool>),
    Cancelled,
    Failed(String),
    Ready(Box<Solved>),
}

// Cancel Compact work on edits, close or Study replacement. Lab retains the
// receiver until the worker returns, so the next run cannot overlap it.
impl Drop for Phase {
    fn drop(&mut self) {
        if let Self::Running(cancel) = self {
            cancel.store(true, Ordering::Relaxed);
        }
    }
}

struct Editor {
    node: usize,
    selected: usize,
    listing: bool,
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
            && matches!(editor.phase, Phase::Running(_))
        {
            editor.phase = match result {
                Ok(solved) => Phase::Ready(Box::new(solved)),
                Err(message) => Phase::Failed(format!("Solve failed · {message}")),
            };
        }
    }

    pub(super) fn show(&mut self, ui: &Ui, r: Rect, study: &Study, node: usize, selected: usize) {
        let original = &study.decisions[node];
        let hand = &original.hands[selected];
        let area = rect(r.right() - 94., r.top() - 2., 94., 32.);
        if button(ui, area, "What if?", None) {
            self.editor = Some(Editor {
                node,
                selected,
                listing: false,
                scope: Scope::Hand,
                fields: normalized(&hand.frequency),
                phase: Phase::Draft,
                view: compare::Selection::new(study, node, hand),
            });
        }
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
                label(
                    ui,
                    min + vec2(0., 44.),
                    "One mix for every hand in a rule. Nothing is saved or applied to Study.",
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
                    editor.list(ui, left, study, &mut self.pinned, busy)
                } else {
                    editor.rule(ui, left, study, &mut self.pinned, busy)
                };
                if let Some(rules) = run {
                    match start(ui.ctx(), study, rules) {
                        Ok((job, cancel)) => {
                            self.job = Some(job);
                            editor.phase = Phase::Running(cancel);
                        }
                        Err(e) => editor.phase = Phase::Failed(e.to_string()),
                    }
                }
                if matches!(editor.phase, Phase::Running(_))
                    && matches!(study.solved.method(), Method::Compact(_))
                    && button(
                        ui,
                        rect(left.right() + 233., left.top(), 122., 32.),
                        "Cancel solve",
                        None,
                    )
                {
                    editor.phase = Phase::Cancelled;
                }
                editor.view.show(
                    ui,
                    area.with_min_x(left.right() + 26.).with_min_y(left.top()),
                    study,
                    &editor.phase,
                    self.pinned.len(),
                );
                if button(
                    ui,
                    rect(area.right() - 232., left.top(), 134., 32.),
                    "Use as draft",
                    None,
                ) {
                    editor.load(study);
                    ui.ctx().request_discard("Change draft");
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

fn start(
    ctx: &Context,
    study: &Study,
    rules: Vec<Lock>,
) -> std::io::Result<(Job, Arc<AtomicBool>)> {
    let method = *study.solved.method();
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = cancel.clone();
    let tree = study.solved.tree();
    let mut spot = tree.spot().clone();
    spot.locks.extend(rules);
    let (tx, rx) = mpsc::channel();
    let worker = Arc::new(());
    ctx.data_mut(|data| data.insert_temp(slot(), Arc::downgrade(&worker)));
    let ctx = ctx.clone();

    std::thread::Builder::new().spawn(move || {
        let answer = Tree::new(spot).and_then(|tree| match method {
            Method::Native => tree.solve(),
            Method::Compact(info) => {
                tree.solve_compact(info.schedule, info.requested, &stop, |_| {}).map_err(|e| {
                    if e.ends_with("above max_memory_mb") {
                        "Separate runouts exceed this memory limit. Narrow the ranges or raise Memory in Solve settings, then solve Study again.".to_owned()
                    } else {
                        e
                    }
                })
            }
        });
        let _ = tx.send(answer);
        drop(worker);
        ctx.request_repaint();
    })?;
    Ok((rx, cancel))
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
        }
    }

    fn load(&mut self, study: &Study) {
        let (index, combo) = self.view.selected(study);
        let hands = &study.decisions[index].hands;
        if let Some(i) = hands.iter().position(|h| cards(h) == combo) {
            self.node = index;
            self.selected = i;
            self.scope = Scope::Hand;
            self.fields = normalized(&hands[i].frequency);
            self.phase = Phase::Draft;
            self.listing = false;
        } else {
            self.phase = Phase::Failed(
                "Choose a hand that reaches this decision with EVs in the original study.".into(),
            );
        }
    }

    fn rule(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        study: &Study,
        pinned: &mut Vec<Rule>,
        busy: bool,
    ) -> Option<Vec<Lock>> {
        let node = &study.decisions[self.node];
        let hand = &node.hands[self.selected];
        ui.painter().rect_filled(r, 12, WELL);
        let x = r.left() + 16.;
        let y = r.top();
        heading(
            ui,
            pos2(x, y + 22.),
            format!("Draft   ·   {}", node.position),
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
        label(ui, pos2(x, y + 185.), "Always choose (bb)", 13., MUTED);
        right(ui, pos2(x + 276., y + 185.), "Or mix (%)", 13., MUTED);
        let step = (170. / node.actions.len() as f32).min(55.);
        let height = (step - 4.).min(34.);
        for (i, a) in node.actions.iter().enumerate() {
            let (name, color) = action(a, i);
            let top = y + 202. + step * i as f32;
            ui.painter()
                .rect_filled(rect(x, top + 5., 4., height - 10.), 2, color);
            if button(
                ui,
                rect(x + 10., top, 150., height),
                &format!("{name} only"),
                None,
            ) {
                self.fields.fill("0".into());
                self.fields[i] = "100".into();
                changed = true;
                ui.ctx().request_discard("Reflect pure action");
            }
            changed |= ui
                .put(
                    rect(x + 176., top, 100., height),
                    TextEdit::singleline(&mut self.fields[i])
                        .id(ui.make_persistent_id(("mix", self.node, self.selected, i)))
                        .font(FontId::proportional(16.))
                        .margin(Margin::symmetric(9, 5)),
                )
                .changed();
        }
        if node.actions.len() == 2 {
            paragraph(
                ui,
                rect(x, y + 320., 276., 44.),
                "Pin a rule to combine it with others. Choose another hand on the right.",
                MUTED,
            );
        }
        let mix = self
            .fields
            .iter()
            .map(|s| hundredths(s))
            .collect::<Option<Vec<_>>>();
        let total = mix.as_ref().map(|p| p.iter().sum::<u32>());
        let valid = total == Some(10000);
        let status = match total {
            None => "Use 0–100 with up to two decimals.".into(),
            Some(10000) => "Total 100%".into(),
            Some(n) => format!("Total {:.2}% of 100%", n as f64 / 100.),
        };
        label(
            ui,
            pos2(x, y + 386.),
            status,
            14.,
            if valid { MINT } else { GOLD },
        );
        if valid {
            right(
                ui,
                pos2(x + 276., y + 386.),
                "Mix in 0.01% steps",
                13.,
                MUTED,
            );
        }
        if let Some(values) = &mix
            && total.is_some_and(|t| t > 0)
            && !valid
            && button(ui, rect(x + 174., y + 371., 102., 31.), "Normalize", None)
        {
            self.fields = normalized(&values.iter().map(|x| *x as f32).collect::<Vec<_>>());
            changed = true;
            ui.ctx().request_discard("Review normalized mix");
        }
        if changed {
            self.phase = Phase::Draft;
        }
        let run = rect(x, y + 430., 276., 44.);
        let Some(mix) = mix.filter(|_| valid) else {
            label(ui, run.left_center(), "Enter a 100% mix", 14., GOLD);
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
                self.fields = normalized(&hand.frequency);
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
                Ok(rule) => return Some(vec![rule.lock(study)]),
                Err(e) => self.phase = Phase::Failed(e),
            }
        }
        None
    }

    fn solve_button(&self, ui: &Ui, run: Rect, busy: bool, title: &str) -> bool {
        if busy {
            let caption = match self.phase {
                Phase::Running(_) => "Solving…",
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
            button(ui, run, title, Some(MINT))
        }
    }
}
