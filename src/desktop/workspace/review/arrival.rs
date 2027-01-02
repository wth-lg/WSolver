//! The receipt is fixed while the two assumed ranges are edited.
#[path = "arrival/assumed.rs"]
mod assumed;
#[path = "arrival/quote.rs"]
mod quote;

use super::*;
use assumed::Arrival;
use history::review::flop::{Receipt, Start};
use price::Job;
use quote::Preview;

// One extra character makes an oversized paste fail visibly instead of quoting a prefix.
const RANGE_LIMIT: usize = 32 * 1024;

enum Check<T> {
    Running(Job<T>),
    Done(Result<T, String>),
}

impl<T: Send + 'static> Check<T> {
    fn new(job: Result<Job<T>, String>) -> Self {
        match job {
            Ok(job) => Self::Running(job),
            Err(message) => Self::Done(Err(message)),
        }
    }

    fn poll(&mut self) -> Option<&Result<T, String>> {
        if let Self::Running(job) = self {
            *self = Self::Done(job.poll()?);
        }
        match self {
            Self::Done(result) => Some(result),
            Self::Running(_) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, Hash, PartialEq, Eq)]
enum Page {
    Ranges,
    Ledger,
    Assumptions,
}

pub struct Panel {
    start: Check<Arc<Arrival>>,
    ranges: [String; 2],
    preview: Option<Check<Preview>>,
    local_budget: bool,
    page: Page,
    focus: bool,
    revision: u64,
}

impl Panel {
    pub fn open(ctx: &Context, table: &Table) -> Self {
        let job = if table.filter.duplicate(table.selected) {
            Err("Duplicate hand ID. Import a single copy of this hand.".into())
        } else if table.source == Source::Ohh && table.ohh_reader != OhhReader::V3 {
            Err("This saved copy uses older rules. Import the original OHH hand in a separate list.".into())
        } else {
            let records = table.hands.clone();
            let selected = table.selected;
            let text = table.text.clone();
            Job::start(ctx.clone(), move |_| {
                records[selected]
                    .flop_start(&text)
                    .map(Arrival::new)
                    .map(Arc::new)
            })
        };
        Self {
            start: Check::new(job),
            ranges: Default::default(),
            preview: None,
            local_budget: false,
            page: Page::Ranges,
            focus: true,
            revision: ctx.cumulative_pass_nr(),
        }
    }

    pub fn show(&mut self, ctx: &Context, busy: bool) -> (bool, Option<Setup>) {
        ctx.input_mut(|i| i.raw.dropped_files.clear());
        // A held Escape may leave a detail page but must not dismiss the editor too.
        if ctx.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    Event::Key {
                        key: Key::Escape,
                        pressed: true,
                        repeat: true,
                        ..
                    }
                )
            })
        }) {
            ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
            if self.page == Page::Ranges && self.ranges.iter().all(String::is_empty) {
                self.focus = true;
            }
        }
        let mut draft = None;
        let modal = Modal::new(Id::unique("flop ranges"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(14))
            .backdrop_color(BG)
            .show(ctx, |ui| {
                ui.set_width((ui.ctx().content_rect().width() - 96.).clamp(792., 952.));
                ui.set_height(520.);
                ui.spacing_mut().item_spacing.y = 8.;
                let back_label = if self.page != Page::Ranges {
                    "Back to ranges"
                } else {
                    "Back to Review"
                };
                let back = ui
                    .horizontal(|ui| {
                        ui.label(RichText::new("Study flop ranges").font(bold(22.)));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            control(ui, back_label, None)
                        })
                        .inner
                    })
                    .inner;
                ScrollArea::vertical()
                    .id_salt(self.page)
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.start.poll() {
                        None => {
                            ui.label("Checking preflop payments…");
                        }
                        Some(Err(error)) => {
                            ui.colored_label(GOLD, error);
                        }
                        Some(Ok(start)) => {
                            let arrival = start.clone();
                            let receipt = arrival.start.receipt();
                            self.receipt(ui, receipt);
                            match self.page {
                                Page::Ledger => {}
                                Page::Ranges => draft = self.form(ui, arrival, busy),
                                Page::Assumptions => {
                                    if let Ok(offer) = &arrival.offer
                                        && offer.show(ui, receipt, std::mem::take(&mut self.focus))
                                    {
                                        self.ranges = offer.ranges.clone();
                                        self.preview = None;
                                        self.focus = true;
                                        self.page = Page::Ranges;
                                        ctx.request_discard("Fill assumed ranges");
                                    }
                                }
                            }
                        }
                    });
                back
            });
        if modal.inner || (!modal.backdrop_response.clicked() && modal.should_close()) {
            if self.page != Page::Ranges {
                if self.page == Page::Assumptions {
                    self.focus = true;
                }
                self.page = Page::Ranges;
                ctx.request_discard("Return to flop ranges");
            } else {
                return (true, None);
            }
        }
        (false, draft)
    }

    fn receipt(&mut self, ui: &mut Ui, r: &Receipt) {
        ui.horizontal(|ui| {
            for (i, name) in r.board.iter().enumerate() {
                let (_, b) = ui.allocate_space(vec2(43., 55.));
                if let Ok(c) = parse_card(name) {
                    card(ui, b, c);
                    readout(ui, b, ("flop", i), || card_names(&[c]));
                }
            }
            ui.add_space(10.);
            ui.allocate_ui_with_layout(vec2(440., 55.), Layout::top_down(Align::Min), |ui| {
                ui.label(
                    RichText::new(format!(
                        "Pot {} bb    ·    Shorter stack {} bb",
                        r.pot_bb, r.stack_bb
                    ))
                    .font(bold(18.)),
                );
                let dead = r.pot - r.oop.paid - r.ip.paid;
                ui.colored_label(
                    MUTED,
                    format!(
                        "{} total includes {} from folded seats.  1 bb = {}",
                        cash(r.pot),
                        cash(dead),
                        cash(r.big_blind)
                    ),
                );
            });
            if self.page == Page::Ranges {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if control(ui, "Preflop ledger", None) {
                        self.page = Page::Ledger;
                        ui.ctx().request_discard("Show preflop ledger");
                    }
                });
            }
        });
        ui.separator();
        if self.page == Page::Ledger {
            for (key, dy) in [(Key::PageDown, -300.), (Key::PageUp, 300.)] {
                if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                    ui.scroll_with_delta(vec2(0., dy));
                }
            }
            Grid::new("payments")
                .min_row_height(16.)
                .spacing([46., 2.])
                .show(ui, |ui| {
                    for label in ["Seat", "Preflop action", "Paid now", "Pot after"] {
                        ui.strong(label);
                    }
                    ui.end_row();
                    for a in &r.actions {
                        ui.label(a.seat.to_string());
                        ui.label(recorded(a));
                        ui.label(cash(a.amount));
                        ui.label(cash(a.pot_after));
                        ui.end_row();
                    }
                });
            ui.separator();
            Grid::new("balances")
                .min_row_height(16.)
                .spacing([46., 2.])
                .show(ui, |ui| {
                    for label in ["Position", "Start", "Paid", "Behind", "At flop"] {
                        ui.strong(label);
                    }
                    ui.end_row();
                    for p in &r.seats {
                        ui.label(seat(r, p.seat));
                        ui.label(cash(p.stack));
                        ui.label(cash(p.paid));
                        ui.label(cash(p.behind()));
                        ui.colored_label(
                            if p.folded { MUTED } else { MINT },
                            if p.folded {
                                "Folded"
                            } else if *p == r.oop {
                                "Acts first"
                            } else {
                                "Acts second"
                            },
                        );
                        ui.end_row();
                    }
                });
        }
    }

    fn form(&mut self, ui: &mut Ui, arrival: Arc<Arrival>, busy: bool) -> Option<Setup> {
        let r = arrival.start.receipt();
        let empty = self.ranges.iter().all(String::is_empty);
        let show_offer = empty && arrival.offer.is_ok();
        // Keep the activation key out of the newly focused range.
        let focus = !ui.input(|i| i.key_down(Key::Enter) || i.key_down(Key::Space))
            && std::mem::take(&mut self.focus);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Which hands do you think reached this flop?").font(bold(17.)));
            if show_offer {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let open = control(ui, "100 bb ranges", Some(GOLD));
                    if focus {
                        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("100 bb ranges")));
                    }
                    if open {
                        self.focus = true;
                        self.page = Page::Assumptions;
                        ui.ctx().request_discard("Review assumed ranges");
                    }
                });
            }
        });
        match &arrival.offer {
            Ok(_) if empty => {
                ui.colored_label(MUTED, "Your line matches a 100 bb example. Inspect the assumed ranges or enter your own.");
            }
            Err(why) if empty => {
                ui.colored_label(
                    MUTED,
                    format!("{why} Enter ranges manually or try an example."),
                );
            }
            Ok(offer) if self.ranges == offer.ranges => {
                ui.colored_label(
                    MINT,
                    "100 bb assumptions   ·   You can edit either range. No hand is graded.",
                );
            }
            _ => {
                ui.colored_label(MUTED, "Study uses your estimates. It ignores recorded hole cards, folded cards and later play. No hand is graded.");
            }
        }
        ui.add_space(3.);
        ui.columns(2, |cols| {
            for (i, (role, p)) in [("OOP · acts first", r.oop), ("IP · acts second", r.ip)]
                .into_iter()
                .enumerate()
            {
                let ui = &mut cols[i];
                let name = format!("{role}    ·    {}", seat(r, p.seat));
                ui.strong(&name);
                ui.colored_label(
                    MUTED,
                    format!("Paid {}    ·    {} behind", cash(p.paid), cash(p.behind())),
                );
                let id = ui.make_persistent_id(("arrival range", i));
                if focus {
                    TextEdit::store_state(ui.ctx(), id, Default::default());
                }
                let field = ui.add(
                    TextEdit::singleline(&mut self.ranges[i])
                        .id(id)
                        .desired_width(f32::INFINITY)
                        .font(FontId::proportional(16.))
                        .margin(Margin::symmetric(9, 8))
                        .char_limit(RANGE_LIMIT + 1)
                        .hint_text("Enter hands and weights"),
                );
                ui.ctx()
                    .accesskit_node_builder(field.id, |n| n.set_label(format!("{name} range")));
                if focus && !show_offer && i == 0 {
                    field.request_focus();
                }
                if field.changed() {
                    self.preview = None;
                }
            }
        });
        ui.horizontal(|ui| {
            let tip = "In AA,AKs:0.5 each suited AK has half the weight of each AA. Use weights from 0 to 1.";
            ui.colored_label(MUTED, tip);
            if self.ranges.iter().all(String::is_empty) && control(ui, "Try an example", None) {
                // The three board cards can block at most three of these five pairs.
                let examples = ["AcAd", "QcQd", "KcKd", "JcJd", "TcTd"].into_iter()
                    .filter(|pair| !r.board.iter().any(|card| pair.contains(card)));
                for (field, pair) in self.ranges.iter_mut().zip(examples) {
                    *field = pair.into();
                }
                self.focus = true;
                self.preview = None;
                ui.ctx().request_discard("Use illustrative ranges");
            }
        });
        ui.separator();
        ui.label("Either seat can bet half pot. Bets at 95% of the shorter stack or more go all-in. No raises or rake.");
        ui.colored_label(MUTED, "Turn and river check through. Study multiplies the weights of hands that share no cards with each other or the flop.");
        if self.ranges.iter().any(|s| s.len() > RANGE_LIMIT) {
            ui.colored_label(
                GOLD,
                "A range is too long. Clear it and paste up to 32 KiB.",
            );
            return None;
        }
        if let Some(check) = &mut self.preview {
            match check.poll() {
                None => {
                    if control(ui, "Cancel preview", None) {
                        self.preview = None;
                    }
                    return None;
                }
                Some(Ok(p)) => return confirm(ui, p, self.revision, busy),
                Some(Err(e)) => {
                    ui.colored_label(
                        GOLD,
                        if e.len() > 180 {
                            "Check each hand and weight in both ranges."
                        } else {
                            e
                        },
                    );
                }
            }
        }
        let preview = ui
            .horizontal(|ui| {
                let preview = control(ui, "Preview Study", Some(MINT));
                ui.add_space(14.);
                ui.label("Study memory limit");
                if control(ui, "128 MiB", (!self.local_budget).then_some(MINT)) {
                    self.local_budget = false;
                    ui.ctx().request_discard("Use the standard budget");
                }
                if control(ui, "8 GiB local", self.local_budget.then_some(MINT)) {
                    self.local_budget = true;
                    ui.ctx().request_discard("Increase the local budget");
                }
                preview
            })
            .inner;
        if preview {
            let memory = if self.local_budget {
                wsolver::MAX_SOLVE_MIB
            } else {
                128
            };
            let ranges = self.ranges.clone();
            self.revision = ui.ctx().cumulative_pass_nr();
            self.preview = Some(Check::new(Job::start(ui.ctx().clone(), move |stop| {
                quote::prepare(&arrival.start, ranges, memory, stop)
            })));
        }
        None
    }
}

fn seat(r: &Receipt, id: u8) -> String {
    let role = if id == r.button {
        "Button"
    } else if id == r.actions[0].seat {
        "Small blind"
    } else if id == r.actions[1].seat {
        "Big blind"
    } else {
        return format!("Seat {id}");
    };
    format!("Seat {id} · {role}")
}

fn control(ui: &mut Ui, title: &str, color: Option<Color32>) -> bool {
    let (_, b) = ui.allocate_space(vec2(142., 34.));
    button(ui, b, title, color) && !repeating(ui)
}

fn confirm(ui: &mut Ui, p: &Preview, revision: u64, busy: bool) -> Option<Setup> {
    let [first, second] = p.blocked;
    ui.add_space(4.);
    ui.label(format!(
        "Compatible hand pairs   {}     ·     Hands blocked by the flop   {first} OOP, {second} IP",
        p.pairs
    ));
    let limits = &p.setup.limits;
    let summary = format!(
        "{} bb   ·   Compact Stock   ·   {} worker   ·   {} s   ·   Est. {:.2} of {} MiB with reports",
        p.opening,
        p.setup.threads,
        limits.max_seconds,
        p.bytes as f64 / 1048576.,
        limits.max_memory_mb
    );
    ui.colored_label(MINT, RichText::new(&summary).font(bold(16.)));
    if busy {
        ui.label("Wait for Study to finish before replacing it.");
        return None;
    }
    ui.horizontal(|ui| {
        let warning = "Replacing clears unsaved Study work and ends live analysis.";
        ui.allocate_ui_with_layout(vec2(595., 40.), Layout::top_down(Align::Min), |ui| {
            ui.label(warning);
            ui.colored_label(
                MUTED,
                "Edit the draft in Study. Only Solve spot starts a solve.",
            );
        });
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let (_, b) = ui.allocate_space(vec2(154., 38.));
            let replace = keyed_button(
                ui,
                b,
                "Replace Study",
                Some(MINT),
                ("replace ranges", revision),
            );
            replace.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Replace Study"));
            ui.ctx().accesskit_node_builder(replace.id, |n| {
                n.set_description(format!("{summary}. {warning} No solve starts."))
            });
            (replace.clicked() && !repeating(ui)).then(|| p.setup.clone())
        })
        .inner
    })
    .inner
}
