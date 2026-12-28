//! The receipt is fixed while the two assumed ranges are edited.
#[path = "arrival/quote.rs"]
mod quote;

use super::*;
use history::review::flop::{Receipt, Start};
use price::Job;
use quote::Preview;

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

pub struct Panel {
    start: Check<Arc<Start>>,
    ranges: [String; 2],
    preview: Option<Check<Preview>>,
    ledger: bool,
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
                records[selected].flop_start(&text).map(Arc::new)
            })
        };
        Self {
            start: Check::new(job),
            ranges: Default::default(),
            preview: None,
            ledger: false,
            focus: true,
            revision: ctx.cumulative_pass_nr(),
        }
    }

    pub fn show(&mut self, ctx: &Context, busy: bool) -> (bool, Option<Setup>) {
        ctx.input_mut(|i| i.raw.dropped_files.clear());
        let mut draft = None;
        let modal = Modal::new(Id::unique("flop ranges"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(14))
            .backdrop_color(BG)
            .show(ctx, |ui| {
                ui.set_width(792.);
                ui.set_height(490.);
                ui.spacing_mut().item_spacing.y = 8.;
                let back = ui
                    .horizontal(|ui| {
                        ui.label(RichText::new("Study flop ranges").font(bold(22.)));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            control(ui, "Back to Review", None)
                        })
                        .inner
                    })
                    .inner;
                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.start.poll() {
                        None => {
                            ui.label("Checking preflop payments…");
                        }
                        Some(Err(error)) => {
                            ui.colored_label(GOLD, error);
                        }
                        Some(Ok(start)) => {
                            let start = start.clone();
                            self.receipt(ui, start.receipt());
                            if !self.ledger {
                                draft = self.form(ui, start, busy);
                            }
                        }
                    });
                back
            });
        if modal.inner || modal.should_close() {
            if self.ledger {
                self.ledger = false;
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
            ui.vertical(|ui| {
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
                        "{} in the pot includes {} from folded seats.  1 bb = {}",
                        cash(r.pot),
                        cash(dead),
                        cash(r.big_blind)
                    ),
                );
            });
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if control(
                    ui,
                    if self.ledger {
                        "Back to ranges"
                    } else {
                        "Preflop ledger"
                    },
                    None,
                ) {
                    self.ledger = !self.ledger;
                    ui.ctx().request_discard("Toggle payment details");
                }
            });
        });
        ui.separator();
        if self.ledger {
            ui.label(
                "Recorded actions in order   ·   USD   ·   Raises show the total on this street",
            );
            for a in &r.actions {
                ui.label(format!(
                    "{}     {}     ·     Pot {}",
                    seat(r, a.seat),
                    recorded(a),
                    cash(a.pot_after)
                ));
            }
            ui.separator();
            for p in &r.seats {
                ui.label(format!(
                    "{}    ·    Started {}    ·    Paid {}    ·    Left {}    {}",
                    seat(r, p.seat),
                    cash(p.stack),
                    cash(p.paid),
                    cash(p.behind()),
                    if p.folded { "Folded" } else { "" }
                ));
            }
        }
    }

    fn form(&mut self, ui: &mut Ui, start: Arc<Start>, busy: bool) -> Option<Setup> {
        let r = start.receipt();
        ui.label(RichText::new("Which hands do you think reached this flop?").font(bold(17.)));
        ui.colored_label(MUTED,"Supply both ranges yourself. We use no hole cards, later actions or reads on folded hands. This won’t grade the hand.");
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
                if self.focus {
                    TextEdit::store_state(ui.ctx(), id, Default::default());
                }
                let field = ui.add(
                    TextEdit::singleline(&mut self.ranges[i])
                        .id(id)
                        .desired_width(f32::INFINITY)
                        .font(FontId::proportional(16.))
                        .margin(Margin::symmetric(9, 8))
                        .char_limit(32769)
                        .hint_text("Enter hands and weights"),
                );
                ui.ctx()
                    .accesskit_node_builder(field.id, |n| n.set_label(format!("{name} range")));
                if self.focus && i == 0 {
                    field.request_focus();
                }
                if field.changed() {
                    self.preview = None;
                }
            }
        });
        self.focus = false;
        ui.horizontal(|ui| {
            ui.colored_label(MUTED, "Separate hands with commas. In AA,AKs:0.5 each suited AK has half the weight of each AA.");
            if self.ranges.iter().all(String::is_empty) && control(ui,"Try an example",None) {
                self.ranges = ["AcAd".into(),"QcQd".into()];
                self.focus = true;
                self.preview = None;
                ui.ctx().request_discard("Use illustrative ranges");
            }
        });
        ui.separator();
        ui.label("Either player can bet half pot on the flop. At 95% of the stack it becomes all-in. No raises or rake.");
        ui.colored_label(MUTED,"Turn and river check through. Study multiplies your weights for hands that can be dealt together.");
        if self.ranges.iter().any(|s| s.len() > 32768) {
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
        if control(ui, "Preview Study", Some(MINT)) {
            let ranges = self.ranges.clone();
            self.revision = ui.ctx().cumulative_pass_nr();
            self.preview = Some(Check::new(Job::start(ui.ctx().clone(), move |stop| {
                quote::prepare(&start, ranges, stop)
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
    ui.label(format!(
        "{} compatible hand pairs    ·    Flop blocks {first} OOP and {second} IP combinations",
        p.pairs
    ));
    ui.colored_label(MINT, format!("{} bb    ·    Compact Stock    ·    1 worker    ·    10 s    ·    {:.2} of 128 MiB with reports", p.opening, p.bytes as f64 / 1048576.));
    if busy {
        ui.label("Wait for Study to finish before replacing it.");
        return None;
    }
    ui.horizontal(|ui| {
        ui.label(
            "Replacing clears unsaved Study work and ends live analysis. You choose when to solve.",
        );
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
            (replace.clicked() && !repeating(ui)).then(|| p.setup.clone())
        })
        .inner
    })
    .inner
}
