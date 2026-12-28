//! The record stays in cash. Only an explicit request opens the no-rake model.
#[path = "arrival.rs"]
pub(super) mod arrival;
mod flop;
mod price;

use super::*;
use history::review::preflop::{Flop, Model};
use wsolver::table::Action;
use wsolver::table::sampled::chart::{Conditional, Estimate};

fn cash(cents: i64) -> String {
    format!("${}.{:02}", cents / 100, cents % 100)
}

fn recorded(a: &history::Action) -> String {
    replay::describe_in(a, cash)
}

pub(super) fn receipt(
    ui: &mut Ui,
    r: Rect,
    hand: &Hand,
    index: usize,
    duplicate: bool,
    busy: bool,
) -> Option<Panel> {
    let actions = &hand.streets[0].actions;
    let a = &actions[index];
    let can_page = ui.memory(|m| {
        m.allows_interaction(ui.layer_id())
            && m.focused().is_none_or(|id| {
                ["Step forward", "Back", "Preflop", "Reveal result"]
                    .iter()
                    .any(|key| id == ui.make_persistent_id(key))
            })
    });
    let ui = &mut ui.new_child(
        UiBuilder::new()
            .id_salt("preflop receipt")
            .max_rect(r)
            .layout(Layout::top_down(Align::Min)),
    );
    ui.shrink_clip_rect(r);
    let paid_before = |seat| {
        actions[..index]
            .iter()
            .filter(|b| b.seat == seat)
            .map(|b| b.amount)
            .sum::<i64>()
    };
    let actor = hand.players.iter().find(|p| p.seat == a.seat)?;
    let behind = actor.stack - paid_before(actor.seat);
    let mut open = None;
    ui.vertical(|ui| {
        ui.label(RichText::new("Preflop receipt").font(bold(18.)));
        ui.colored_label(
            MUTED,
            format!(
                "Blinds {} / {}   ·   No ante   ·   Button {}",
                cash(hand.small_blind),
                cash(hand.big_blind),
                hand.button
            ),
        );

        ui.add_space(10.);
        let who = if hand.hero == Some(a.seat) {
            "You".into()
        } else {
            format!("Seat {}", a.seat)
        };
        ui.label(
            RichText::new(format!("{who}    ·    {}", recorded(a)))
                .font(bold(17.))
                .color(MINT),
        );
        ui.add_space(6.);
        Grid::new("cash record").spacing([42., 4.]).show(ui, |ui| {
            let mut row = |what, value| {
                ui.colored_label(MUTED, what);
                ui.label(cash(value));
                ui.end_row();
            };
            row("Pot before", a.pot_before);
            if let Some(price) = a.to_call {
                row("To call", price);
            }
            row(
                if a.amount < 0 { "Returned" } else { "Paid now" },
                a.amount.abs(),
            );
            row("Pot after", a.pot_after);
            row("Left behind", behind - a.amount);
        });
        ui.add_space(6.);
        let help = if duplicate {
            "Duplicate hand ID. To use the preflop model, import one copy of a hand dealt to two players."
        } else if hand.players.len() != 2 {
            "The preflop model needs two starting seats. Use Study flop ranges above the board to enter your own."
        } else if hand.hero.is_none() {
            "No hole cards dealt to you in this record."
        } else if hand.hero != Some(a.seat) || a.to_call.is_none() {
            "Use Step forward to find your action. Next skips to a postflop decision if available."
        } else if busy {
            "Wait for Review to finish."
        } else {
            let (_, b) = ui.allocate_space(vec2(ui.available_width(), 38.));
            if button(ui, b, "Preflop model", Some(MINT))
                && !repeating(ui)
                && ui.input(|i| i.raw.dropped_files.is_empty())
                && let Some(cards) = hero_cards(hand)
            {
                open = Some(Panel::new(hand, index, cards));
                ui.ctx().request_discard("Inspect preflop assumptions");
            }
            "Inspect the choices and ranges before sampling. No grade or change to Study."
        };
        ui.add_space(5.);
        ui.colored_label(if duplicate { GOLD } else { MUTED }, help);
    });
    ui.add_space(6.);
    ui.separator();
    ui.strong("Stacks before this action");
    ui.spacing_mut().scroll.dormant_handle_opacity = 0.65;
    let height = ui.available_height();
    ScrollArea::vertical().show(ui, |ui| {
        if can_page {
            for (key, step) in [(Key::PageDown, -1.), (Key::PageUp, 1.)] {
                if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                    ui.scroll_with_delta_animation(
                        vec2(0., step * height * 0.9),
                        style::ScrollAnimation::none(),
                    );
                }
            }
        }
        for p in &hand.players {
            let paid = paid_before(p.seat);
            let mine = Some(p.seat) == hand.hero;
            let name = if mine { "You" } else { &p.name };
            let post = actions[..index.min(2)].iter().find(|b| b.seat == p.seat);
            let blind = post.map_or(String::new(), |b| format!("  ·  {}", recorded(b)));
            ui.add_space(3.);
            ui.add(
                Label::new(
                    RichText::new(format!("Seat {}{blind}  ·  {name}", p.seat)).color(if mine {
                        MINT
                    } else {
                        TEXT
                    }),
                )
                .truncate(),
            );
            ui.colored_label(
                MUTED,
                format!(
                    "Start {} · Paid {} · Left {}",
                    cash(p.stack),
                    cash(paid),
                    cash(p.stack - paid)
                ),
            );
        }
        ui.add_space(6.);
    });
    open
}

pub(super) struct Panel {
    model: Result<Arc<Model>, &'static str>,
    cards: [u8; 2],
    seats: [u8; 2],
    line: String,
    ranges: [String; 2],
    reset: bool,
    job: Option<price::Job<price::Price>>,
    result: Option<Result<price::Price, String>>,
    flop: Result<Flop, &'static str>,
    preparing: Option<price::Job<flop::Preview>>,
    preview: Option<Result<flop::Preview, String>>,
}

impl Panel {
    fn new(hand: &Hand, index: usize, cards: [u8; 2]) -> Self {
        let model = Model::new(hand, index).map(Arc::new);
        let line = model
            .as_ref()
            .into_iter()
            .flat_map(|_| &hand.streets[0].actions[2..index])
            .map(|a| format!("Seat {} {}", a.seat, recorded(a)))
            .collect::<Vec<_>>()
            .join("   /   ");
        Self {
            flop: model.as_ref().map_err(|e| *e).and_then(|m| m.flop(hand)),
            preparing: None,
            preview: None,
            model,
            cards,
            seats: [hand.players[0].seat, hand.players[1].seat],
            line,
            ranges: ["*".into(), "*".into()],
            reset: true,
            job: None,
            result: None,
        }
    }

    pub fn show(&mut self, ctx: &Context, busy: bool) -> (bool, Option<Setup>) {
        if let Some(result) = self.preparing.as_ref().and_then(price::Job::poll) {
            self.preparing = None;
            self.preview = Some(result);
        }
        let mut draft = None;
        let previewing = self.preview.is_some();
        if let Some(result) = self.job.as_ref().and_then(price::Job::poll) {
            self.job = None;
            self.result = Some(result);
        }
        ctx.input_mut(|i| i.raw.dropped_files.clear());
        let modal = Modal::new(Id::unique("review preflop model"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(14))
            .backdrop_color(BG)
            .show(ctx, |ui| {
                ui.set_width(840.);
                ui.set_height(if previewing { 582. } else { 534. });
                ui.spacing_mut().item_spacing.y = 6.;
                let back = ui
                    .horizontal(|ui| {
                        ui.label(
                            RichText::new(if previewing {
                                "Study this flop"
                            } else {
                                "Preflop model"
                            })
                            .font(bold(22.)),
                        );
                        ui.add_space(12.);
                        ui.colored_label(MINT, format!("You hold {}", card_names(&self.cards)));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let (_, b) = ui.allocate_space(vec2(150., 34.));
                            let title = if previewing {
                                "Back to price"
                            } else if self.job.is_some() || self.preparing.is_some() {
                                "Cancel"
                            } else {
                                "Back to Review"
                            };
                            let back = button(ui, b, title, None) && !repeating(ui);
                            if let Some(Ok(page)) = &mut self.preview {
                                page.text_size(ui);
                            }
                            back
                        })
                        .inner
                    })
                    .inner;
                match (
                    &mut self.preview,
                    &self.flop,
                    &self.result,
                    self.model.clone(),
                ) {
                    (Some(Ok(page)), Ok(flop), Some(Ok(price)), Ok(model)) => {
                        draft = page.show(ui, flop, self.seats, &model, &price.report, busy);
                    }
                    (Some(Err(reason)), ..) => {
                        ui.colored_label(GOLD, reason);
                    }
                    (_, _, _, Err(reason)) => {
                        ui.colored_label(GOLD, reason);
                    }
                    (_, _, _, Ok(model)) => {
                        ScrollArea::vertical()
                            .id_salt("preflop price")
                            .auto_shrink([false, false])
                            .show(ui, |ui| self.contents(ui, &model));
                    }
                }
                back
            });
        if modal.inner || modal.should_close() {
            if previewing || self.preparing.is_some() {
                self.preview = None;
                self.preparing = None;
                ctx.request_discard("Back to the original price");
                return (false, None);
            }
            return (true, None);
        }
        if draft.is_some() {
            self.preview = None;
            ctx.request_discard("Edit the flop in Study");
        }
        (false, draft)
    }

    fn contents(&mut self, ui: &mut Ui, model: &Arc<Model>) {
        let current = model.tree.node(model.node).unwrap();
        let actor = current.actor().unwrap();
        let g = &model.game;
        ui.label(format!(
            "Blinds {} / {}   ·   No ante   ·   {}",
            cash(g.small_blind.into()),
            cash(g.big_blind.into()),
            if self.line.is_empty() {
                "First to act"
            } else {
                &self.line
            }
        ));
        let paid = current.bets();
        ui.label(
            RichText::new(format!(
                "Pot {}     ·     To call {}     ·     You have {} behind",
                cash(i64::from(paid[0]) + i64::from(paid[1])),
                cash(model.to_call.into()),
                cash((g.stacks[actor] - paid[actor]).into())
            ))
            .font(bold(16.))
            .color(MINT),
        );
        let targets = g
            .raises
            .iter()
            .map(|m| {
                m.to.first()
                    .map_or("shove only".into(), |&to| cash(to.into()))
            })
            .collect::<Vec<_>>()
            .join("   /   ");
        ui.label(format!(
            "Limps allowed. Up to three raises. Targets in order   ·   {targets}   ·   Only legal sizes and shoves apply."
        ));
        ui.colored_label(MUTED, "We keep raises through this action. Missing first or second raises use 3× the prior price. We sample unseen cards and check down after preflop. No rake or later history.");
        ui.separator();
        ui.strong(
            "Starting ranges    ·    * means all hands    ·    Try JJ+,AKs or specific cards",
        );
        let reset = std::mem::take(&mut self.reset);
        ui.columns(2, |columns| {
            for (i, ui) in columns.iter_mut().enumerate() {
                let role = if i == g.button { "Button / SB" } else { "BB" };
                let who = if i == actor { "You" } else { "Opponent" };
                ui.label(format!(
                    "{who}   ·   Seat {}   ·   {role}   ·   Start {}   ·   Paid {}",
                    self.seats[i],
                    cash(g.stacks[i].into()),
                    cash(current.bets()[i].into())
                ));
                let (_, field) = ui.allocate_space(vec2(ui.available_width(), 32.));
                let id = ui.make_persistent_id(("starting range", i));
                if grading::range_input(ui, field, id, reset, &mut self.ranges[i]) != Ok(false) {
                    self.job = None;
                    self.preparing = None;
                    self.result = None;
                }
            }
        });
        ui.separator();
        let values = match &self.result {
            Some(Ok(price)) => price::support(ui, &price.row),
            Some(Err(reason)) => {
                ui.colored_label(GOLD, reason);
                None
            }
            None => None,
        };
        choices(ui, model, values);
        if self.job.is_some() {
            ui.colored_label(MINT, "Sampling hands and boards on this Mac…");
        } else if self.result.as_ref().is_none_or(Result::is_err) {
            ui.horizontal(|ui| {
                let (_, b) = ui.allocate_space(vec2(166., 38.));
                if button(ui, b, "Price decision", Some(MINT)) && !repeating(ui) {
                    let ctx = ui.ctx().clone();
                    let (model, cards, ranges) = (model.clone(), self.cards, self.ranges.clone());
                    match price::Job::start(ctx, move |stop| price::sample(&model, cards, &ranges, stop)) {
                        Ok(job) => self.job = Some(job),
                        Err(reason) => self.result = Some(Err(reason)),
                    }
                    ui.ctx().request_discard("Show sampling progress");
                }
                ui.colored_label(MUTED, "Seed 42   ·   64 batches of 8,192 tries, then 524,288 fresh tries   ·   No grade");
            });
        } else if values.is_some()
            && let Some(Ok(price)) = &self.result
        {
            if self.preparing.is_some() {
                ui.colored_label(MINT, "Checking reached ranges and Study memory…");
            } else if let Ok(flop) = &self.flop {
                ui.horizontal(|ui| {
                    let (_, b) = ui.allocate_space(vec2(164., 38.));
                    if button(ui, b, "Study this flop", Some(MINT)) && !repeating(ui) {
                        let (flop, button, report) = (flop.clone(), g.button, price.report.clone());
                        match price::Job::start(ui.ctx().clone(), move |stop| {
                            flop::Preview::prepare(&flop, button, &report, stop)
                        }) {
                            Ok(job) => self.preparing = Some(job),
                            Err(reason) => self.preview = Some(Err(reason)),
                        }
                        ui.ctx().request_discard("Check flop ranges");
                    }
                    ui.colored_label(
                        MUTED,
                        "Preview both ranges after the full preflop line. Nothing changes yet.",
                    );
                });
            } else if let Err(reason) = self.flop {
                ui.colored_label(MUTED, reason);
            }
        }
    }
}

fn choices(ui: &mut Ui, model: &Model, values: Option<&Conditional>) {
    let current = model.tree.node(model.node).unwrap();
    let actor = current.actor().unwrap();
    let recorded = current
        .choices()
        .position(|(a, _)| a == model.recorded)
        .unwrap();
    let bb = f64::from(model.game.big_blind);
    Grid::new("preflop choices")
        .striped(true)
        .spacing([20., 6.])
        .show(ui, |ui| {
            ui.strong("Choice");
            ui.strong("Pay now");
            if values.is_some() {
                ui.strong("Net cents");
                ui.strong("Net bb ± SE");
                ui.strong("vs recorded bb ± SE");
            }
            ui.end_row();
            for (i, (action, child)) in current.choices().enumerate() {
                let pay = child.bets()[actor] - current.bets()[actor];
                let played = if i == recorded {
                    "   ·   Recorded"
                } else {
                    ""
                };
                let all_in = if child.bets()[actor] == model.game.stacks[actor] {
                    " · All-in"
                } else {
                    ""
                };
                ui.colored_label(
                    if i == recorded { MINT } else { TEXT },
                    format!("{}{all_in}{played}", name(action)),
                );
                ui.label(cash(pay.into()));
                if let Some(v) = values {
                    let ev = v.values[i];
                    ui.label(format!("{:+.2}", ev.ticks));
                    ui.label(estimate(ev, bb));
                    if i == recorded {
                        ui.label("Baseline");
                    } else if let Some(diff) = v.difference(i, recorded) {
                        ui.label(estimate(diff, bb));
                    }
                }
                ui.end_row();
            }
        });
    if model.recorded == Action::Fold
        && let Ok(child) = current.play(actor, Action::Fold)
        && let Ok(end) = child.settle(&[0; 2])
    {
        let returned = end.uncalled.map_or(0, |(_, v)| i64::from(v));
        let pot = child.bets().iter().copied().map(i64::from).sum::<i64>() - returned;
        ui.colored_label(
            MUTED,
            format!(
                "Fold ends play. {} returned. Pot {}. Your net −{}.",
                cash(returned),
                cash(pot),
                cash(-end.net[actor])
            ),
        );
    }
    if model.recorded == Action::Call {
        let total = current.bets()[actor] + model.to_call;
        let excess = current.bets()[1 - actor] - total;
        if excess > 0 {
            ui.colored_label(
                MUTED,
                format!(
                    "Short call. {} goes back to the opponent. Pot {}.",
                    cash(excess.into()),
                    cash(2 * i64::from(total))
                ),
            );
        }
    }
    if values.is_some() {
        ui.colored_label(MUTED, "Sampled net EV starts before the blinds. Each difference compares that choice with yours on the same deals. One standard error (SE) covers sampling only. Training and model error can be larger. No grade.");
    }
}

fn estimate(v: Estimate, bb: f64) -> String {
    v.standard_error.map_or("Unavailable".into(), |se| {
        format!("{:+.3} ± {:.3}", v.ticks / bb, se / bb)
    })
}

fn name(action: Action) -> String {
    match action {
        Action::RaiseTo(to) => format!("Raise to {}", cash(to.into())),
        Action::Call => "Call".into(),
        Action::Fold => "Fold".into(),
        Action::Check => "Check".into(),
    }
}
