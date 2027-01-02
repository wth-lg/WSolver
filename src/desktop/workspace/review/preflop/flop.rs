//! Prepare an editable draft from the full reached ranges, without training.
use super::*;
use crate::desktop::model::{Compact, Limits, menus::Menus};
use std::sync::atomic::AtomicBool;
use wsolver::{
    postflop::{ChanceWork, CompactEstimate, Preflight, sharing::Mode},
    table::sampled::Report,
};

#[derive(Clone, Copy)]
struct Budget {
    name: &'static str,
    mib: u32,
    workers: usize,
    seconds: u32,
}

const BUDGETS: [Budget; 3] = [
    Budget {
        name: "Standard budget",
        mib: 128,
        workers: 1,
        seconds: 10,
    },
    Budget {
        name: "Larger budget",
        mib: Limits::COMPACT_MIB,
        workers: 8,
        seconds: 60,
    },
    Budget {
        name: "8 GiB local",
        mib: Limits::LOCAL_MIB,
        workers: 8,
        seconds: 60,
    },
];

impl Budget {
    fn apply(self, setup: &mut Setup) {
        setup.threads = self.workers.to_string();
        setup.limits.max_memory_mb = self.mib;
        setup.limits.max_seconds = self.seconds;
    }
}

fn reveal(ui: &Ui, b: &Response) {
    if b.gained_focus() && !ui.clip_rect().contains_rect(b.rect.expand(6.)) {
        b.scroll_to_me_animation(Some(Align::Center), style::ScrollAnimation::none());
    }
}

fn option(ui: &mut Ui, name: &str, selected: bool, description: impl Fn() -> String) -> bool {
    let (_, r) = ui.allocate_space(vec2(162., 34.));
    let b = button_response(ui, r, name, None);
    if selected {
        outline(ui, r, 8, MINT);
        ui.painter()
            .circle_filled(r.left_center() + vec2(13., 0.), 4., MINT);
    }
    b.widget_info(|| WidgetInfo::selected(Role::RadioButton, b.enabled(), selected, description()));
    reveal(ui, &b);
    b.clicked() && !repeating(ui)
}

struct Choice {
    name: &'static str,
    rule: &'static str,
    menus: Option<Box<Menus>>,
    quotes: [Result<CompactEstimate, String>; BUDGETS.len()],
    eight: Option<CompactEstimate>,
}

impl Choice {
    fn fits(&self, budget: usize) -> bool {
        self.quotes[budget]
            .as_ref()
            .is_ok_and(CompactEstimate::fits_with_reports)
    }

    fn estimate(&self, budget: usize, use_eight: bool) -> Result<&CompactEstimate, &String> {
        match (&self.eight, budget, use_eight) {
            (Some(q), 0, true) => Ok(q),
            _ => self.quotes[budget].as_ref(),
        }
    }

    fn select(&self, ui: &mut Ui, selected: bool, budget: usize, use_eight: bool) -> bool {
        let (cost, color) = match self.estimate(budget, selected && use_eight) {
            Ok(q) => {
                let (status, color) = if q.fits_with_reports() {
                    ("Fits", MINT)
                } else {
                    ("Over limit", GOLD)
                };
                (
                    format!(
                        "{:.1} MiB   ·   {status}",
                        q.with_reports_bytes as f64 / 1048576.
                    ),
                    color,
                )
            }
            Err(_) => ("Unavailable".to_owned(), GOLD),
        };
        ui.horizontal(|ui| {
            let clicked = option(ui, self.name, selected, || {
                format!("{} · {} · {cost}", self.name, self.rule)
            });
            ui.add_space(6.);
            ui.label(self.rule);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.colored_label(color, cost);
            });
            clicked
        })
        .inner
    }
}

fn preflight(setup: &Setup, stop: &AtomicBool) -> Result<Preflight, String> {
    if stop.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("Cancelled".into());
    }
    let tree = setup.study_tree()?;
    Preflight::new(tree.spot().clone(), setup.limits.sharing(), stop)
}

fn eight_workers(plan: &Preflight, current: &CompactEstimate) -> Option<CompactEstimate> {
    if current.requested != Mode::Physical
        || current.storage != Mode::Physical
        || !current.fits_with_reports()
        || !matches!(
            current.chance,
            ChanceWork::Runouts {
                cards_per_branch: 49,
                betting: 1..,
                parallel: 0,
                ..
            }
        )
    {
        return None;
    }
    let q = plan.estimate_for(current.method, 8).ok()?;
    (q.fits_with_reports()
        && q.fits_live()
        && matches!(q.chance, ChanceWork::Runouts { parallel: 1.., .. }))
    .then_some(q)
}

fn count(n: usize) -> String {
    let mut s = n.to_string();
    let mut end = s.len();
    while end > 3 {
        end -= 3;
        s.insert(end, ',');
    }
    s
}

pub(super) struct Preview {
    setup: Setup,
    counts: [usize; 2],
    starting: [usize; 2],
    board: Vec<u8>,
    probability: f64,
    legal: usize,
    positive: usize,
    choices: [Choice; 3],
    // An explicit menu stays selected even if the next budget cannot fit it.
    selected: Option<usize>,
    budget: usize,
    use_eight: bool,
    large: bool,
    opened: Option<u64>,
    confirmation: Option<u64>,
}

impl Preview {
    pub fn prepare(
        flop: &Flop,
        button: usize,
        report: &Report,
        stop: &AtomicBool,
    ) -> Result<Self, String> {
        let mut reach = flop.reach(report, stop)?;
        // Study always uses OOP, IP. The history keeps its original seat order.
        reach.ranges.swap(1, button);
        let [oop, ip] = reach.ranges;
        let mut setup = Setup {
            board: flop.board.clone(),
            pot: chips(flop.pot_bb),
            stack: chips(flop.stack_bb),
            oop,
            ip,
            bets: "50".into(),
            menus: None,
            threads: String::new(),
            target: "0.1".into(),
            limits: Limits {
                compact: Some(Compact::Stock),
                max_iterations: 500,
                isomorphism: false,
                ..Default::default()
            },
            line: Vec::new(),
        };
        let board = setup.cards()?;
        let offer_workers = cfg!(all(target_os = "macos", target_arch = "aarch64"))
            && reach.counts.iter().all(|&n| n >= 1000)
            && std::thread::available_parallelism().is_ok_and(|n| n.get() >= 8);
        // Keep the exact quoted menus alongside a single copy of both ranges.
        let choices = [
            ("All streets", "Bet on flop, turn and river", 3),
            ("Flop and turn", "River checks through", 2),
            ("Flop only", "Turn and river check through", 1),
        ]
        .map(|(name, rule, streets)| {
            if streets < 3 {
                let mut menus = Menus::new(0, &setup.bets);
                menus.cap = 0;
                for seat in menus.streets[streets..].iter_mut().flatten().flatten() {
                    seat.bets.clear();
                }
                setup.menus = Some(Box::new(menus));
            }
            let mut eight = None;
            let quotes = BUDGETS.map(|budget| {
                budget.apply(&mut setup);
                let plan = preflight(&setup, stop)?;
                let current = plan.estimate(Compact::Stock.schedule())?;
                if offer_workers && current.threads == 1 {
                    eight = eight_workers(&plan, &current);
                }
                Ok(current)
            });
            Choice {
                name,
                rule,
                menus: setup.menus.take(),
                quotes,
                eight,
            }
        });
        BUDGETS[0].apply(&mut setup);
        Ok(Self {
            setup,
            board,
            counts: reach.counts,
            starting: reach.starting,
            probability: reach.probability,
            legal: reach.legal,
            positive: reach.positive,
            choices,
            selected: None,
            budget: 0,
            use_eight: false,
            large: false,
            opened: None,
            confirmation: None,
        })
    }

    fn widest(&self, budget: usize) -> Option<usize> {
        self.choices.iter().position(|choice| choice.fits(budget))
    }

    fn recovery(&self, choice: &Choice) -> String {
        if let Some(i) = (0..BUDGETS.len()).find(|&i| choice.fits(i)) {
            return format!("Choose {} to keep this menu.", BUDGETS[i].name);
        }
        if let Some(i) = self.widest(self.budget) {
            return format!("Choose {} to fit this budget.", self.choices[i].name);
        }
        for (i, b) in BUDGETS.iter().enumerate() {
            if let Some(j) = self.widest(i) {
                return format!("Choose {} and {}.", b.name, self.choices[j].name);
            }
        }
        "No budget has a confirmed fit. Choose Back to price to review the starting ranges.".into()
    }

    pub fn text_size(&mut self, ui: &mut Ui) {
        let (_, r) = ui.allocate_space(vec2(122., 34.));
        let title = if self.large {
            "Normal text"
        } else {
            "Larger text"
        };
        let resize = keyed_button(ui, r, title, None, "flop text size");
        resize.widget_info(|| WidgetInfo::labeled(Role::Button, resize.enabled(), title));
        if resize.clicked() && !repeating(ui) {
            self.large = !self.large;
            self.confirmation = None;
            ui.ctx().request_discard("Resize flop preview");
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        flop: &Flop,
        seats: [u8; 2],
        model: &Model,
        report: &Report,
        busy: bool,
    ) -> Option<Setup> {
        // Keep scroll, details and confirmation IDs local to this visit.
        let opened = *self
            .opened
            .get_or_insert_with(|| ui.ctx().cumulative_pass_nr());
        let ui = &mut ui.new_child(UiBuilder::new().id_salt(("flop draft", opened)));
        let scale = if self.large { 1.25 } else { 1. };
        if self.large {
            ui.spacing_mut().item_spacing.y = 4.;
            for font in ui.style_mut().text_styles.values_mut() {
                font.size *= scale;
            }
        }
        let selected = self
            .selected
            .or_else(|| self.widest(self.budget))
            .unwrap_or(0);
        // Keep the proposed settings and their consequences together, even with details open.
        let changed = ScrollArea::vertical()
            .id_salt("flop options")
            .max_height(ui.available_height() - 108.)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                self.context(ui, flop, seats, model, report, scale);
                self.options(ui, selected, scale)
            })
            .inner;
        // A delayed accessibility click must not survive a round trip to the same settings.
        if changed || busy {
            self.confirmation = None;
        }
        if changed {
            ui.ctx().request_discard("Update the flop draft");
            return None;
        }
        ui.separator();
        self.confirm(ui, selected, busy)
    }

    fn context(
        &self,
        ui: &mut Ui,
        flop: &Flop,
        seats: [u8; 2],
        model: &Model,
        report: &Report,
        scale: f32,
    ) {
        let s = &self.setup;
        let pct = 100. * self.probability;
        let chance = |digits: usize| {
            let min = 10f64.powi(-(digits as i32));
            if pct < min {
                format!("below {min}%")
            } else {
                format!("{pct:.digits$}%")
            }
        };
        let actor = model.tree.node(model.node).unwrap().actor().unwrap();
        let button_seat = model.game.button;
        ui.horizontal(|ui| {
            for &c in &self.board {
                let (_, r) = ui.allocate_space(vec2(34., 44.));
                card(ui, r, c);
            }
            ui.add_space(6.);
            ui.vertical(|ui| {
                ui.label(
                    RichText::new(format!(
                        "{}    ·    Pot {} ({} bb)    ·    Effective stack {} bb",
                        s.board,
                        cash(flop.pot),
                        s.pot,
                        s.stack
                    ))
                    .font(bold(17. * scale))
                    .color(MINT),
                );
                let line = flop
                    .line
                    .iter()
                    .map(|&(_, i, a)| format!("Seat {} {}", seats[i], name(a)))
                    .collect::<Vec<_>>()
                    .join("   /   ");
                ui.label(line);
                ui.colored_label(
                    MINT,
                    format!(
                        "Estimated chance of this line given the flop   ·   {}",
                        chance(3)
                    ),
                );
            });
        });
        ui.add_space(if self.large { 2. } else { 8. });
        ui.columns(2, |columns| {
            for (ui, (i, role)) in columns.iter_mut().zip([
                (1 - button_seat, "Big blind acts first"),
                (button_seat, "Button acts second"),
            ]) {
                let you = if i == actor { "   ·   You" } else { "" };
                ui.label(
                    RichText::new(format!("{role}   ·   Seat {}{you}", seats[i]))
                        .font(bold(15. * scale)),
                );
                ui.label(format!(
                    "{} behind  ·  {} starting hands  ·  {} reached",
                    cash(flop.behind[i].into()),
                    count(self.starting[i]),
                    count(self.counts[i])
                ));
            }
        });
        let details = ui.collapsing("How we weight the hands", |ui| {
            ui.label(format!(
                "{} of {} legal pairs of hands have a nonzero chance of taking this line.",
                count(self.positive), count(self.legal)
            ));
            ui.label(format!(
                "The model estimates a {} chance of this line on this flop. It weights legal pairs by both starting ranges and excludes repeated cards.", chance(6)
            ));
            ui.label("Study multiplies each hand’s starting weight by its action frequencies, then scales each side’s highest weight to 1.");
            ui.add_space(5.);
            for (i, range) in [(1 - button_seat, &s.oop), (button_seat, &s.ip)] {
                let sample = range.split(',').take(2).collect::<Vec<_>>().join("    ");
                ui.colored_label(MUTED, format!("Seat {} sample weights    {sample}", seats[i]));
            }
            ui.add_space(5.);
            ui.colored_label(MUTED, format!(
                "Seed {}   ·   {} updates   ·   {} training deals   ·   All required hands had training support. Rare lines can still be unreliable.",
                report.seed, report.iterations, count(report.accepted as usize)
            ));
        });
        reveal(ui, &details.header_response);
    }

    fn options(&mut self, ui: &mut Ui, selected: usize, scale: f32) -> bool {
        let s = &self.setup;
        ui.separator();
        ui.label(
            RichText::new(format!(
                "Betting in Study  ·  Compact Stock  ·  No rake  ·  {}% gap goal  ·  Up to {} rounds",
                s.target, s.limits.max_iterations
            ))
            .font(bold(16. * scale)),
        );
        ui.label("The preflop price assumes no later bets. Study deals every legal runout, even on streets that check through.");
        ui.label("Half-pot bets only. No raises. Bets reaching 95% of the stack go all-in. Fewer bets can change play.");
        let mut budget = self.budget;
        ui.columns(BUDGETS.len(), |columns| {
            for (i, (ui, b)) in columns.iter_mut().zip(BUDGETS).enumerate() {
                ui.vertical(|ui| {
                    let workers = if i == 0 && self.use_eight {
                        "8 workers".to_string()
                    } else if b.workers == 1 {
                        "1 worker".to_string()
                    } else {
                        format!("{} workers max", b.workers)
                    };
                    let detail = format!("{} MiB · {workers} · {} s", b.mib, b.seconds);
                    if option(ui, b.name, i == self.budget, || {
                        format!("{} · {detail}", b.name)
                    }) {
                        budget = i;
                    }
                    ui.label(detail);
                });
            }
        });
        ui.label("Estimates include reports. Leave room for the app and system. The solve may miss the gap goal.");
        let mut changed = false;
        for (i, choice) in self.choices.iter().enumerate() {
            if choice.select(ui, selected == i, self.budget, self.use_eight) {
                if selected != i {
                    self.use_eight = false;
                }
                self.selected = Some(i);
                changed = true;
            }
        }
        if let Err(reason) = &self.choices[selected].quotes[self.budget] {
            ui.colored_label(GOLD, reason);
        } else if s.limits.max_memory_mb > Limits::STANDARD_MIB {
            ui.colored_label(
                GOLD,
                format!(
                    "Local only. To share a solution, solve again at {} MiB or less.",
                    Limits::STANDARD_MIB
                ),
            );
        }
        if budget != self.budget {
            self.budget = budget;
            self.use_eight = false;
            BUDGETS[budget].apply(&mut self.setup);
            changed = true;
        }
        changed
    }

    fn confirm(&mut self, ui: &mut Ui, selected: usize, busy: bool) -> Option<Setup> {
        let choice = &self.choices[selected];
        let budget = self.budget;
        let limit = BUDGETS[budget].mib;
        let q = match choice.estimate(budget, self.use_eight) {
            Ok(q) if q.fits_with_reports() => q,
            result => {
                let status = if result.is_err() {
                    "Estimate unavailable".into()
                } else {
                    format!("Over the {limit} MiB limit")
                };
                let advice = self.recovery(choice);
                ui.colored_label(GOLD, format!("{}  ·  {status}. {advice}", choice.name));
                return None;
            }
        };
        let summary = format!(
            "Proposed draft  ·  {}  ·  {}\n{} worker{}  ·  {} s  ·  Est. {:.1} of {limit} MiB with reports",
            choice.name,
            choice.rule,
            q.threads,
            if q.threads == 1 { "" } else { "s" },
            BUDGETS[budget].seconds,
            q.with_reports_bytes as f64 / 1048576.
        );
        let since = *self
            .confirmation
            .get_or_insert_with(|| ui.ctx().cumulative_pass_nr());
        let changed = ui.horizontal(|ui| {
            ui.colored_label(
                MINT,
                RichText::new(&summary).font(bold(if self.large { 18. } else { 16. })),
            );
            if busy || budget != 0 || choice.eight.is_none() {
                return false;
            }
            let title = if self.use_eight { "Restore 1 worker" } else { "Use 8 workers" };
            let hint = "Eight workers can split the work across turn cards. Speed varies. Changing the menu or budget resets this choice.";
            ui.add_space(ui.available_width() - 174.);
            let (_, r) = ui.allocate_space(vec2(174., 38.));
            let b = keyed_button(ui, r, title, None, ("flop workers", since));
            b.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
            ui.ctx().accesskit_node_builder(b.id, |node| {
                node.set_description(format!("{summary}. {hint}"));
            });
            let b = b.on_hover_text(hint);
            if !b.clicked() || repeating(ui) {
                return false;
            }
            self.use_eight = !self.use_eight;
            // Expire queued clicks on both buttons, keeping keyboard focus on the toggle.
            let next = ui.ctx().cumulative_pass_nr();
            self.confirmation = Some(next);
            if b.has_focus() {
                let id = ui.make_persistent_id(("flop workers", next));
                ui.memory_mut(|m| m.request_focus(id));
            }
            true
        }).inner;
        if changed {
            ui.ctx().request_discard("Change flop workers");
            return None;
        }
        if busy {
            ui.label("Wait for Study to finish before replacing it.");
            return None;
        }
        let warning =
            "Replacing clears unsaved Study work and ends live analysis. Review keeps your price.";
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(
                vec2(ui.available_width() - 182., 38.),
                Layout::top_down(Align::Min),
                |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.label(warning);
                    let editor = if choice.menus.is_some() {
                        "Advanced sizes"
                    } else {
                        "Study"
                    };
                    ui.colored_label(
                        MUTED,
                        format!(
                            "Edit in {editor}. Solving starts only when you choose Solve spot."
                        ),
                    );
                },
            );
            let (_, b) = ui.allocate_space(vec2(174., 38.));
            let replace =
                keyed_button(ui, b, "Replace Study", Some(MINT), ("Replace Study", since));
            replace.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Replace Study"));
            ui.ctx().accesskit_node_builder(replace.id, |node| {
                node.set_description(format!("{summary}. {warning} No solve starts."));
            });
            (replace.clicked() && !repeating(ui)).then(|| Setup {
                threads: q.threads.to_string(),
                menus: choice.menus.clone(),
                ..self.setup.clone()
            })
        })
        .inner
    }
}
