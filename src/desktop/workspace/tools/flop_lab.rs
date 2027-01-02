//! Three-street, two-player board studies.
use crate::desktop::{jobs::Job, paint::*};
use eframe::egui::*;
use rayon::ThreadPoolBuilder;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use wsolver::table::turn::flop::{FlopStudy, Precision, Prepared};
mod cards;
mod felt;
mod gallery;
mod local;
mod method;
mod offer;
mod open;
mod resources;
mod run;
mod setup;
mod stop;
mod turns;
mod wagers;

#[derive(Default)]
pub(super) struct Panel {
    large: bool,
    custom: bool,
    open: Option<Open>,
    resources: bool,
    snapshot: Option<felt::Snapshot>,
    details: Option<setup::View>,
    solve: run::Solve,
    loading: Option<Loading>,
    ready: Option<Arc<Prepared>>,
    error: Option<String>,
}
enum Open {
    Paste(open::Panel),
    Saved(local::Shelf),
    Boards(gallery::Gallery),
}
struct Loading {
    stop: Arc<AtomicBool>,
    job: Job<Option<Arc<Prepared>>>,
}
impl Drop for Loading {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
fn key(ui: &Ui, k: Key) -> bool {
    ui.memory(|m| m.allows_interaction(ui.layer_id()))
        && ui.input_mut(|i| i.consume_key(Modifiers::NONE, k))
}
impl Panel {
    fn check(&mut self, ctx: &Context, d: FlopStudy) {
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        self.error = None;
        let job = Job::start(ctx, move || {
            let pool = ThreadPoolBuilder::new()
                .num_threads(d.workers)
                .build()
                .map_err(|e| e.to_string())?;
            Ok(d.prepare(&pool, &done)?.map(Arc::new))
        });
        self.loading = Some(Loading { stop, job });
    }
    pub(super) fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let ui = &mut ui.new_child(UiBuilder::new().id_salt("Flop lab").max_rect(body));
        let head = body.with_max_y(body.top() + 36.);
        let main = body.with_min_y(head.bottom() + gap);
        let x = main.left() + main.width() * 0.53;
        let right = main.with_min_x(x + gap);
        let a = right.shrink(22.);
        let line = |y: f32, h: f32| rect(a.left(), a.top() + y, a.width(), h);
        let foot = a.with_min_y(a.bottom() - 44.);
        if let Some(open) = &mut self.open {
            let decision = match open {
                Open::Paste(p) => p.show(ui, head, main),
                Open::Saved(s) => s.show(ui, head, main),
                Open::Boards(s) => s.show(ui, head, main),
            };
            if let Some(next) = decision {
                self.open = None;
                if let Some(item) = next {
                    *self = Self {
                        custom: true,
                        snapshot: Some(item),
                        ..Default::default()
                    };
                }
                ui.ctx().request_discard("Return from opening a flop");
            }
            return;
        }
        let snap = self.snapshot.get_or_insert_with(|| {
            FlopStudy::lesson(self.large)
                .map(|d| FlopStudy { rounds: 32, ..d })
                .and_then(felt::Snapshot::new)
                .expect("valid starting flop")
        });
        if let Some(details) = &mut self.details {
            if details.show(ui, head, main, snap) {
                if let Some(item) = details.revised.take() {
                    *self = Self {
                        custom: true,
                        snapshot: Some(item),
                        ..Default::default()
                    };
                } else {
                    self.details = None;
                }
                ui.ctx().request_discard("Close flop setup");
            }
            return;
        }
        let mut d = snap.setup.clone();
        if self.solve.browsing(ui, head, main, &mut d) {
            return;
        }
        if let Some(hand) = self.solve.practice_hand() {
            d.source.example = hand;
        }
        let accent = if self.large { GOLD } else { MINT };
        heading(ui, head.left_center(), "Flop lab", 22., TEXT);
        label(
            ui,
            head.left_center() + vec2(124., 0.),
            "Plan the flop, turn and river together",
            16.,
            MUTED,
        );
        if self.loading.is_none()
            && self.solve.configurable()
            && !self.resources
            && (button(ui, head.with_min_x(head.right() - 153.), "Flop setup", None)
                || key(ui, Key::F))
        {
            self.details = Some(setup::View::default());
            ui.ctx().request_discard("Review the full setup");
        }
        if self.loading.is_none()
            && self.solve.configurable()
            && !self.resources
            && (button(
                ui,
                rect(head.right() - 313., head.top(), 151., head.height()),
                "Open setup",
                None,
            ) || key(ui, Key::O))
        {
            self.open = Some(Open::Paste(open::Panel::default()));
            ui.ctx().request_discard("Open a flop setup");
        }
        if self.loading.is_none()
            && self.solve.configurable()
            && !self.resources
            && (button(
                ui,
                rect(head.right() - 465., head.top(), 143., head.height()),
                "Saved flops",
                None,
            ) || key(ui, Key::L))
        {
            self.open = Some(Open::Saved(local::Shelf::default()));
            ui.ctx().request_discard("Browse my flops");
        }
        let mut view = snap.view(d.source.example);
        if self.solve.range_only() {
            view.hand = None;
        }
        felt::table(ui, main.with_max_x(x), view);
        panel(ui, right);
        if let Some(x) = &self.loading
            && let Some(r) = x.job.poll(ui.ctx())
        {
            let cancelled = x.stop.load(Ordering::Relaxed);
            self.loading = None;
            if !cancelled {
                match r {
                    Ok(p) => self.ready = p,
                    Err(e) => self.error = Some(e),
                }
            }
        }
        if let Some(x) = &self.loading {
            let note = "Rebuilding the preflop ranges and checking the available cards…";
            heading(
                ui,
                line(0., 29.).left_center(),
                "Checking memory",
                22.,
                TEXT,
            );
            paragraph(ui, line(54., 100.), note, MUTED);
            readout(ui, a, "checking", || note.to_owned());
            if button(ui, foot, "Stop and return", None) || key(ui, Key::Escape) {
                x.stop.store(true, Ordering::Relaxed);
                self.loading = None;
                ui.ctx().request_discard("Stop preparing the board");
            }
        } else if let Some(p) = &mut self.ready {
            if self.solve.show(ui, a, &d, p) {
                return;
            }
            if self.solve.stop_rule(ui, a, &mut snap.setup) {
                return;
            }
            if self.solve.method(ui, a, &mut snap.setup) {
                return;
            }
            if self.resources {
                if resources::show(ui, a, &mut snap.setup, p) {
                    self.resources = false;
                    ui.ctx().request_discard("Review the new budget");
                }
                return;
            }
            if button(
                ui,
                rect(a.right() - 136., a.top(), 136., 33.),
                "Resources",
                None,
            ) || key(ui, Key::W)
            {
                self.resources = true;
                ui.ctx().request_discard("Set worker count and memory");
            }
            let b = p.budget();
            heading(
                ui,
                line(0., 26.).left_center(),
                "Training memory",
                21.,
                TEXT,
            );
            let coverage = if b.complete {
                format!("All {} turns", b.turns)
            } else if d.turns == [11, 51] && b.turns == 2 {
                "Only the four or ace of spades".into()
            } else {
                format!("{} supported of {} selected", b.turns, d.turns.len())
            };
            let mib = |x: usize| format!("{:.1} MiB", x as f64 / 1048576.);
            let rows = [
                ("Turns", coverage),
                ("Rivers", "All legal cards".to_owned()),
                ("Compact history", mib(b.compact_bytes())),
                ("Double precision", mib(b.bytes())),
                ("Small", mib(b.training_bytes(Precision::Small))),
                ("Your limit", format!("{} MiB", d.memory_mib)),
            ];
            for (i, (name, v)) in rows.iter().enumerate() {
                let row = line(36. + i as f32 * 26., 26.);
                label(ui, row.left_center(), name, 15., MUTED);
                crate::desktop::paint::right(
                    ui,
                    row.right_center(),
                    v,
                    15.,
                    if i == 5 && !resources::fits(&d, p) {
                        CORAL
                    } else if i
                        == match d.precision() {
                            Precision::Compact => 2,
                            Precision::Double => 3,
                            Precision::Small => 4,
                        }
                    {
                        MINT
                    } else {
                        TEXT
                    },
                );
            }
            let suggestion = offer::Offer::for_game(&d, b);
            let help = if let Some(next) = &suggestion {
                next.note
            } else if !resources::fits(&d, p) {
                "Over your limit. Choose Resources to change the precision or memory allowance."
            } else if d.small_play {
                "Small also rounds live turn and river strategies. It can be slower. Final prices use double precision. Leave room for the app."
            } else if b.indexed {
                "Shared weights keep the folded players’ cards in the calculation. This saves space without rounding those weights. Leave room for the app."
            } else if d.precision() == Precision::Double {
                "Double keeps the current strategy, training history and prices in double precision. Leave extra room for the app."
            } else {
                "Compact history rounds the stored training numbers. Final prices use double precision. Allow extra memory for the app."
            };
            if let Some(next) = suggestion {
                paragraph(ui, line(199., 43.), help, MUTED);
                if button(ui, line(245., 34.), &next.button, None) || key(ui, Key::U) {
                    next.apply(&mut snap.setup, p);
                    ui.ctx().request_discard("Review the fitting memory choice");
                    return;
                }
            } else {
                paragraph(ui, line(206., 81.), help, MUTED);
            }
            readout(ui, a, "flop budget", || {
                format!(
                    "{}. {help}",
                    rows.iter()
                        .map(|(k, v)| format!("{k} {v}"))
                        .collect::<Vec<_>>()
                        .join(". ")
                )
            });
            if self
                .solve
                .settings(ui, a, &mut snap.setup, p, &mut self.resources)
            {
                self.ready = None;
                ui.ctx().request_discard("Return to pots");
            }
        } else if self.custom {
            heading(ui, line(0., 28.).left_center(), "Your flop", 23., TEXT);
            let n = d.turns.len();
            let subset = n > 0 && n < 49;
            let title = if subset {
                format!("{n} possible turn{}", if n == 1 { "" } else { "s" })
            } else {
                "All 49 turns".to_owned()
            };
            heading(ui, line(46., 23.).left_center(), &title, 17., MINT);
            if (1..=7).contains(&n) {
                setup::turn_faces(ui, line(85., 58.), &d.turns);
            } else {
                let line = if subset {
                    "Choose Turn cards to review the highlighted cards."
                } else {
                    "Every card off the flop is eligible. The two private hands affect which turns reach each player."
                };
                paragraph(
                    ui,
                    rect(a.left(), a.top() + 83., a.width(), 66.),
                    line,
                    MUTED,
                );
            }
            let bets = [&d.source.rounds[0].levels, &d.turn, &d.river]
                .map(|s| setup::bets(s))
                .join("  /  ");
            label(
                ui,
                line(166., 27.).left_center(),
                "Flop / turn / river",
                15.,
                MUTED,
            );
            crate::desktop::paint::right(ui, line(166., 27.).right_center(), &bets, 15., TEXT);
            let budget = format!("{}    ·    {} MiB", resources::precision(&d), d.memory_mib);
            label(
                ui,
                line(197., 27.).left_center(),
                "Training limit",
                15.,
                MUTED,
            );
            crate::desktop::paint::right(ui, line(197., 27.).right_center(), &budget, 15., TEXT);
            let tip = if subset {
                "Both players know which turns can appear. Check memory to rebuild the preflop ranges and review the cost of this exercise."
            } else {
                "Check memory to rebuild the preflop ranges and see how much space the full study needs before you start training."
            };
            let msg = self.error.as_deref().unwrap_or(tip);
            paragraph(
                ui,
                line(242., 104.),
                msg,
                if self.error.is_some() { CORAL } else { TEXT },
            );
            readout(ui, a, "custom flop", || {
                format!(
                    "{title}. {}. {}. Flop, turn, river {bets}. {budget}. {msg}",
                    setup::turns(&d),
                    card_names(&d.turns)
                )
            });
            if button(ui, foot.translate(vec2(0., -55.)), "Edit flop setup", None) {
                self.details = Some(setup::View::default());
                ui.ctx().request_discard("Adjust this flop");
            }
            if button(ui, foot.with_max_x(a.left() + 144.), "Examples", None)
                || key(ui, Key::Escape)
            {
                *self = Self::default();
                ui.ctx().request_discard("Return to flop examples");
            } else if button(
                ui,
                foot.with_min_x(a.left() + 154.),
                "Check memory",
                Some(MINT),
            ) || key(ui, Key::C)
            {
                self.check(ui.ctx(), d);
                ui.ctx().request_discard("Review custom memory");
            }
        } else {
            heading(
                ui,
                line(0., 24.).left_center(),
                "Would you bet top pair?",
                23.,
                TEXT,
            );
            let note = "You act first. Choose a pot to see what can happen next.";
            paragraph(ui, line(41., 56.), note, MUTED);
            for (i, (title, amount, button_key)) in [
                ("Single raise", "5 bb", Key::Num1),
                ("4-bet pot", "48.5 bb", Key::Num2),
            ]
            .iter()
            .enumerate()
            {
                let r = line(105. + i as f32 * 64., 54.);
                let selected = self.large == (i == 1);
                let hot = hit(ui, r, ("choose pot", title));
                let color = if selected { accent } else { MUTED };
                hot.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, *title));
                ui.ctx()
                    .accesskit_node_builder(hot.id, |a| a.set_selected(selected));
                if hot.clicked() || key(ui, *button_key) {
                    self.large = i == 1;
                    self.snapshot = None;
                    self.error = None;
                    ui.ctx().request_discard("Compare starting pots");
                }
                ui.painter().rect_filled(
                    r,
                    9,
                    if selected {
                        PANEL.lerp_to_gamma(accent, 0.12)
                    } else {
                        WELL
                    },
                );
                outline(
                    ui,
                    r,
                    9,
                    if hot.has_focus() || hot.hovered() {
                        TEXT
                    } else if selected {
                        color
                    } else {
                        LINE
                    },
                );
                label(ui, r.left_center() + vec2(16., 0.), i + 1, 15., color);
                heading(ui, r.left_center() + vec2(48., 0.), *title, 16., color);
                crate::desktop::paint::right(
                    ui,
                    r.right_center() - vec2(18., 0.),
                    *amount,
                    17.,
                    color,
                );
            }
            let (scope, why) = if self.large {
                (
                    "Two possible turns",
                    "Four players folded. In this exercise the turn must be the four or ace of spades. That changes how you play the flop.",
                )
            } else {
                (
                    "Every turn and river",
                    "Two players started. You called the button’s raise to 2.5 bb. Both players can bet half the pot on each street.",
                )
            };
            heading(ui, line(250., 27.).left_center(), scope, 18., accent);
            let info = self.error.as_deref().unwrap_or(why);
            paragraph(
                ui,
                line(290., 100.),
                info,
                if self.error.is_some() { CORAL } else { MUTED },
            );
            readout(ui, a, "flop cards", || format!("{note} {scope}. {info}"));
            if button(ui, foot.with_max_x(a.left() + 155.), "More boards", None) || key(ui, Key::B)
            {
                self.open = Some(Open::Boards(gallery::Gallery::new(self.large)));
                ui.ctx().request_discard("Choose another flop");
            } else if button(
                ui,
                foot.with_min_x(a.left() + 165.),
                "Check memory",
                Some(accent),
            ) || key(ui, Key::C)
            {
                self.check(ui.ctx(), d);
                ui.ctx().request_discard("Check the game");
            }
        }
    }
}
