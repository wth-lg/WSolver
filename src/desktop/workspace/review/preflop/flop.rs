//! Prepare an editable draft from the full reached ranges, without training.
use super::*;
use crate::desktop::model::{Compact, Limits, menus::Menus};
use std::sync::atomic::AtomicBool;
use wsolver::{
    postflop::{CompactEstimate, Preflight},
    table::sampled::Report,
};

#[derive(Clone, Copy)]
struct Budget {
    name: &'static str,
    mib: u32,
    workers: usize,
    seconds: u32,
}

const BUDGETS: [Budget; 2] = [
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
];

impl Budget {
    fn apply(self, setup: &mut Setup) {
        setup.threads = self.workers.to_string();
        setup.limits.max_memory_mb = self.mib;
        setup.limits.max_seconds = self.seconds;
    }
}

fn option(ui: &mut Ui, name: &str, selected: bool, description: impl Fn() -> String) -> bool {
    let (_, r) = ui.allocate_space(vec2(162., 34.));
    let b = button_response(ui, r, name, selected.then_some(MINT));
    b.widget_info(|| WidgetInfo::selected(Role::RadioButton, b.enabled(), selected, description()));
    if b.gained_focus() && !ui.clip_rect().contains_rect(r) {
        b.scroll_to_me_animation(Some(Align::Center), style::ScrollAnimation::none());
    }
    b.clicked() && !repeating(ui)
}

struct Choice {
    name: &'static str,
    rule: &'static str,
    menus: Option<Box<Menus>>,
    quotes: [Result<CompactEstimate, String>; BUDGETS.len()],
}

impl Choice {
    fn fits(&self, budget: usize) -> bool {
        self.quotes[budget]
            .as_ref()
            .is_ok_and(CompactEstimate::fits_with_reports)
    }

    fn select(&self, ui: &mut Ui, selected: bool, budget: usize) -> bool {
        let (cost, color) = match &self.quotes[budget] {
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

fn quote(setup: &Setup, stop: &AtomicBool) -> Result<CompactEstimate, String> {
    if stop.load(std::sync::atomic::Ordering::Relaxed) {
        return Err("Cancelled".into());
    }
    let tree = setup.study_tree()?;
    Preflight::new(tree.spot().clone(), setup.limits.sharing(), stop)?
        .estimate(Compact::Stock.schedule())
        .map_err(String::from)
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
    large: bool,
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
            let quotes = BUDGETS.map(|budget| {
                budget.apply(&mut setup);
                quote(&setup, stop)
            });
            Choice {
                name,
                rule,
                menus: setup.menus.take(),
                quotes,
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
            large: false,
        })
    }

    fn widest(&self, budget: usize) -> Option<usize> {
        self.choices.iter().position(|choice| choice.fits(budget))
    }

    fn recovery(&self, choice: &Choice) -> String {
        let other = 1 - self.budget;
        if choice.fits(other) {
            format!("Choose {} to keep {}.", BUDGETS[other].name, choice.name)
        } else if let Some(i) = self.widest(self.budget) {
            format!("Choose {} to fit this budget.", self.choices[i].name)
        } else if let Some(i) = self.widest(other) {
            format!(
                "Choose {} and {}.",
                BUDGETS[other].name, self.choices[i].name
            )
        } else {
            "No menu fits either budget with an available estimate. Go back to review the starting ranges.".into()
        }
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
        let s = &self.setup;
        let scale = if self.large { 1.25 } else { 1. };
        if self.large {
            ui.spacing_mut().item_spacing.y = 4.;
            for font in ui.style_mut().text_styles.values_mut() {
                font.size *= scale;
            }
        }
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
            });
        });
        ui.add_space(3.);
        ui.separator();
        ui.columns(2, |columns| {
            for (ui, (i, role, range)) in columns.iter_mut().zip([
                (1 - button_seat, "Out of position · BB", &s.oop),
                (button_seat, "In position · Button", &s.ip),
            ]) {
                let you = if i == actor { "   ·   You" } else { "" };
                ui.label(
                    RichText::new(format!("{role}   ·   Seat {}{you}", seats[i]))
                        .font(bold(15. * scale)),
                );
                let n = self.counts[i];
                let start = self.starting[i];
                ui.label(format!(
                    "{} behind   ·   {start} starting hands   ·   {n} reached",
                    cash(flop.behind[i].into())
                ));
                let mut sample = range.split(',').take(2).collect::<Vec<_>>().join("    ");
                if n > 2 {
                    sample.push_str(&format!("    + {} more", n - 2));
                }
                ui.colored_label(MUTED, sample);
            }
        });
        ui.add_space(4.);
        let pct = 100. * self.probability;
        let chance = if pct < 0.000001 {
            "below 0.000001%".into()
        } else {
            format!("{pct:.6}%")
        };
        ui.colored_label(MINT, format!(
            "Chance of this line given the flop   {chance}     ·     {} of {} compatible deals reach it",
            self.positive, self.legal
        ));
        ui.collapsing("How we weight the hands", |ui| {
            ui.label("Multiply each starting weight by that player’s action frequencies. We scale each side’s largest weight to 1. Study pairs hands without reusing cards.");
            ui.colored_label(MUTED, format!(
                "Seed {}   ·   {} updates   ·   {} training deals   ·   All required hands had training support. Rare lines can still be unreliable.",
                report.seed, report.iterations, report.accepted
            ));
        });
        ui.separator();
        ui.label(
            RichText::new(format!(
                "Compact Stock   ·   No rake   ·   {}% gap goal   ·   Up to {} rounds   ·   {} MiB limit",
                s.target, s.limits.max_iterations, s.limits.max_memory_mb
            ))
            .font(bold(16. * scale)),
        );
        ui.label("The sampled price assumes no later bets. Study deals every runout. Fewer bets can change flop play.");
        ui.label("Half-pot bets only, no raises. Bets reaching 95% of the stack go all-in.");
        let mut budget = self.budget;
        ui.columns(2, |columns| {
            for (i, (ui, b)) in columns.iter_mut().zip(BUDGETS).enumerate() {
                ui.horizontal(|ui| {
                    let workers = if b.workers == 1 {
                        "1 worker".to_string()
                    } else {
                        format!("up to {} workers", b.workers)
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
        if budget != self.budget {
            self.budget = budget;
            BUDGETS[budget].apply(&mut self.setup);
            ui.ctx().request_discard("Update flop estimates");
            return None;
        }
        ui.label("Estimates include reports. Allow extra RAM for the app and system. All streets can take longer and miss the goal.");
        let selected = self.selected.or_else(|| self.widest(budget)).unwrap_or(0);
        for (i, choice) in self.choices.iter().enumerate() {
            if choice.select(ui, selected == i, budget) {
                self.selected = Some(i);
                ui.ctx().request_discard("Select betting streets");
                return None;
            }
        }
        if s.limits.max_memory_mb > Limits::STANDARD_MIB {
            ui.colored_label(
                GOLD,
                format!(
                    "Local only. To share a solution, solve again at {} MiB or less.",
                    Limits::STANDARD_MIB
                ),
            );
        }
        let choice = &self.choices[selected];
        if !choice.fits(budget) {
            if let Err(reason) = &choice.quotes[budget] {
                ui.colored_label(GOLD, reason);
            }
            ui.colored_label(GOLD, self.recovery(choice));
            return None;
        }
        if busy {
            ui.label("Wait for Study to finish.");
            return None;
        }
        ui.horizontal(|ui| {
                    let (_, b) = ui.allocate_space(vec2(174., 38.));
                    let replace = keyed_button(ui, b, "Replace Study", Some(MINT), ("Replace Study", budget, selected));
                    replace.widget_info(|| WidgetInfo::labeled(Role::Button, replace.enabled(), "Replace Study"));
                    ui.add_space(6.);
                    ui.vertical(|ui| {
                        if choice.menus.is_some() {
                            ui.label(format!("{}   ·   Edit in Advanced sizes, then choose Solve spot.", choice.name));
                        } else {
                            ui.label("All streets   ·   Edit in Study, then choose Solve spot.");
                        }
                        ui.colored_label(
                            MUTED,
                            "Replacing ends live analysis and clears unsaved work. Review keeps your price.",
                        );
                        if choice.menus.is_some() {
                            ui.label("Practice shows which streets check through.");
                        }
                    });
                    // Show the warning with the confirmation even when the range details are open.
                    if replace.gained_focus() {
                        ui.scroll_to_rect_animation(ui.min_rect(), None, style::ScrollAnimation::none());
                    }
                    (replace.clicked() && !repeating(ui)).then(|| Setup {
                        menus: choice.menus.clone(),
                        ..s.clone()
                    })
                })
                .inner
    }
}
