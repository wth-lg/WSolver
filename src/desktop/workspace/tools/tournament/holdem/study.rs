//! Copy only the public setup. A running worker owns an immutable copy of both inputs.
use super::*;
use crate::desktop::model::{Compact, Storage, schedule_name};
use std::sync::{Arc, atomic::Ordering::Relaxed};

#[derive(Clone)]
struct Ledger {
    stacks: String,
    paid: String,
    payouts: String,
    ticks: String,
    target: String,
    odd: OddTick,
}

impl Default for Ledger {
    fn default() -> Self {
        Self {
            stacks: "35,40,20".into(),
            paid: "5,5,0".into(),
            payouts: "60,40".into(),
            ticks: "1".into(),
            target: "0.00001".into(),
            odd: OddTick::Oop,
        }
    }
}

fn snapshot(study: &Setup) -> Result<Setup, String> {
    study.check_size()?;
    study.cards()?;
    if study.limits.storage != Storage::F32 {
        return Err("Select f32 in Study’s Solve settings, then copy again.".into());
    }
    if [&study.pot, &study.stack, &study.target, &study.threads]
        .iter()
        .any(|v| v.len() > 24)
    {
        return Err(
            "Shorten the pot, stack, target or thread count in Study and copy again.".into(),
        );
    }
    Ok(study.clone())
}

fn decimal(s: &str) -> Result<f64, String> {
    let s = s.trim();
    if s.bytes().all(|c| c.is_ascii_digit() || c == b'.')
        && let Ok(value) = s.parse::<f64>()
    {
        return Ok(value);
    }
    Err("Use nonnegative decimal amounts for prizes and the prize target.".into())
}

fn ticks(s: &str) -> Result<Vec<u32>, String> {
    s.split(',')
        .map(|v| {
            v.trim().parse().map_err(|_| {
                "Enter whole ticks for each seat, separated by commas. Include zeros.".into()
            })
        })
        .collect()
}

impl Ledger {
    fn totals(&self) -> Option<String> {
        let stacks = ticks(&self.stacks).ok()?;
        let paid = ticks(&self.paid).ok()?;
        if stacks.len() != paid.len() || paid.len() < 2 {
            return None;
        }
        let pot = paid.iter().copied().try_fold(0u32, u32::checked_add)?;
        let behind = stacks[0]
            .checked_sub(paid[0])?
            .min(stacks[1].checked_sub(paid[1])?);
        Some(format!("Pot {pot} ticks   ·   Effective {behind} ticks"))
    }

    fn solve(&self, setup: &Setup, cancel: &AtomicBool) -> Result<inspect::Report, String> {
        let stacks = ticks(&self.stacks)?;
        let paid = ticks(&self.paid)?;
        let payouts = self
            .payouts
            .split(',')
            .map(decimal)
            .collect::<Result<Vec<_>, _>>()?;
        let grid = Grid {
            ticks_per_bb: self
                .ticks
                .trim()
                .parse()
                .map_err(|_| "Use 1–1000 whole ticks per bb.")?,
            odd_tick: self.odd,
        };
        let options = prizes::Options {
            method: setup.limits.compact.unwrap_or(Compact::Stock).schedule(),
            sharing: setup.limits.sharing(),
            target: decimal(&self.target)?,
        };
        let tree = setup.tree()?;
        let decision = tree.decision(&setup.line).map_err(|_| {
            "The copied line is unavailable. Return to the street start in Study and copy again."
        })?;
        let entry = decision.index;
        let spot = tree.spot().clone();
        drop(tree);
        let pair = train(spot, stacks, paid, &payouts, grid, options, cancel)
            .map_err(|error| error.replace("max_memory_mb", "your Study memory limit"))?;
        Ok(inspect::Report::new(pair, entry))
    }

    fn fields(&mut self, ui: &mut Ui, r: Rect) -> Result<bool, ()> {
        let x = r.left();
        let y = r.top();
        let w = r.width();
        let stride = ((r.height() - 109.) / 5.).min(82.);
        let mut changed = false;
        for (i, (title, hint, text)) in [
            (
                "Pre-hand stacks",
                "2–10 seats · whole ticks",
                &mut self.stacks,
            ),
            (
                "Paid into pot",
                "Include inactive seats and zeros",
                &mut self.paid,
            ),
            (
                "Payouts",
                "Highest first · rest pay zero",
                &mut self.payouts,
            ),
        ]
        .into_iter()
        .enumerate()
        {
            changed |= edit(
                ui,
                rect(x, y + stride * i as f32, w, 58.),
                title,
                hint,
                text,
            )?;
        }
        let row = y + 3. * stride;
        changed |= edit(
            ui,
            rect(x, row, w * 0.36, 58.),
            "Ticks per bb",
            "1–1000",
            &mut self.ticks,
        )?;
        changed |= edit(
            ui,
            rect(x + w * 0.36 + 16., row, w * 0.64 - 16., 58.),
            "Mean gain target",
            "Prize units",
            &mut self.target,
        )?;
        let cy = y + 4. * stride;
        label(ui, pos2(x, cy + 17.), "Extra tick on a tied pot", 15., TEXT);
        for (i, (name, seat)) in [("OOP", OddTick::Oop), ("IP", OddTick::Ip)]
            .into_iter()
            .enumerate()
        {
            if button(
                ui,
                rect(r.right() - 176. + 92. * i as f32, cy, 84., 34.),
                name,
                (self.odd == seat).then_some(GOLD),
            ) {
                self.odd = seat;
                changed = true;
                ui.ctx().request_discard("Change odd tick");
            }
        }
        Ok(changed)
    }
}

pub(super) struct Custom {
    copy: Result<Setup, String>,
    ledger: Ledger,
    job: Option<JoinHandle<Result<inspect::Report, String>>>,
    cancel: Arc<AtomicBool>,
    report: Option<inspect::Report>,
    message: String,
}

impl Drop for Custom {
    fn drop(&mut self) {
        self.cancel.store(true, Relaxed);
    }
}

impl Custom {
    pub fn new(study: &Setup) -> Self {
        Self {
            copy: snapshot(study),
            ledger: Ledger::default(),
            job: None,
            cancel: Arc::default(),
            report: None,
            message: String::new(),
        }
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32, study: &Setup) -> bool {
        if let Some(done) = finished(&mut self.job, ui) {
            if self.cancel.load(Relaxed) {
                self.message = "Cancelled. Your copy and funding are unchanged.".into();
            } else {
                match done {
                    Ok(report) => self.report = Some(report),
                    Err(error) => self.message = error,
                }
            }
        }
        let x = body.left();
        let y = body.top();
        let area = body.with_min_y(y + 36. + gap);
        heading(ui, pos2(x + 4., y + 18.), "From Study", 23., TEXT);
        if self.job.is_some() {
            panel(ui, area);
            let stopping = self.cancel.load(Relaxed);
            heading(
                ui,
                area.min + vec2(20., 38.),
                if stopping {
                    "Stopping…"
                } else {
                    "Comparing prize and chip strategies…"
                },
                20.,
                TEXT,
            );
            if !stopping {
                label(ui, area.min + vec2(158., 94.), "X to cancel", 14., MUTED);
            }
            if !stopping
                && (button(
                    ui,
                    rect(area.left() + 20., area.top() + 76., 112., 36.),
                    "Cancel",
                    None,
                ) || key(ui, Key::X))
            {
                self.cancel.store(true, Relaxed);
            }
            return false;
        }
        if button(ui, rect(body.right() - 105., y, 105., 36.), "Lessons", None) {
            return true;
        }
        let ladder;
        let (hint, color) = match &self.copy {
            Ok(copy) if copy != study => (
                "Study changed. This copy still uses the previous setup.",
                GOLD,
            ),
            Ok(_) if self.report.is_some() && self.ledger.payouts.len() <= 28 => {
                ladder = format!("Payouts {}   ·   E to edit funding", self.ledger.payouts);
                (ladder.as_str(), MUTED)
            }
            Ok(_) if self.report.is_some() => {
                ("E to edit funding or review the copied setup.", MUTED)
            }
            Ok(_) => ("Only the setup carries over. Press C to compare.", MUTED),
            Err(_) => ("Correct the setup in Study, then copy again.", MUTED),
        };
        label(ui, pos2(x + 151., y + 18.), hint, 15., color);
        if let Some(report) = &mut self.report {
            if button(
                ui,
                rect(body.right() - 239., y, 124., 36.),
                "Edit funding",
                None,
            ) || key(ui, Key::E)
            {
                self.report = None;
                ui.ctx().request_discard("Edit funding");
            } else {
                report.show(ui, area, gap);
            }
            return false;
        }
        if button(
            ui,
            rect(body.right() - 239., y, 124., 36.),
            "Copy Study",
            None,
        ) {
            self.copy = snapshot(study);
            self.message.clear();
            ui.ctx().request_discard("Replace copied setup");
        }
        self.form(ui, area, gap);
        false
    }

    fn form(&mut self, ui: &mut Ui, area: Rect, gap: f32) {
        let left = area.with_max_x(area.left() + area.width() * 0.55);
        let right_panel = area.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right_panel);
        let r = left.shrink(16.);
        let start = r.top();
        heading(
            ui,
            pos2(r.left(), start + 14.),
            "Tournament funding",
            18.,
            TEXT,
        );
        if button(
            ui,
            rect(r.right() - 156., start, 156., 30.),
            "Catch a bluff ledger",
            None,
        ) {
            self.ledger = Ledger::default();
            self.message.clear();
        }
        label(
            ui,
            pos2(r.left(), start + 46.),
            "Seat order   ·   OOP (acts first), IP (acts second), then inactive players",
            14.,
            MUTED,
        );
        match self.ledger.fields(ui, r.with_min_y(start + 66.)) {
            Err(()) => self.message = "Field cleared. Paste one line up to 100 bytes.".into(),
            Ok(true) => self.message.clear(),
            _ => {}
        }
        if let Some(totals) = self.ledger.totals() {
            right(ui, pos2(r.right(), r.bottom() - 19.), totals, 14., MUTED);
        }
        let preview = right_panel.shrink(16.);
        match &self.copy {
            Err(error) => paragraph(ui, preview, format!("Copy unavailable. {error}"), CORAL),
            Ok(setup) => {
                preview_setup(ui, preview, setup);
                if button(
                    ui,
                    rect(r.left(), r.bottom() - 38., 146., 38.),
                    "Compare",
                    Some(MINT),
                ) || key(ui, Key::C)
                {
                    self.message.clear();
                    self.cancel.store(false, Relaxed);
                    let flag = self.cancel.clone();
                    let draft = self.ledger.clone();
                    let setup = setup.clone();
                    match thread::Builder::new()
                        .name("Study prizes".into())
                        .spawn(move || draft.solve(&setup, &flag))
                    {
                        Ok(job) => self.job = Some(job),
                        Err(_) => {
                            self.message = "Could not start the comparison. Try again.".into()
                        }
                    }
                    ui.ctx().request_repaint();
                }
            }
        }
        let note = r.with_min_y(r.bottom() - 92.).with_max_y(r.bottom() - 41.);
        if self.message.is_empty() {
            paragraph(
                ui,
                note,
                "Start Catch a bluff on Home and choose Solve in Study. Then use Copy Study and the example ledger here.",
                MUTED,
            );
        } else {
            paragraph(ui, note, &self.message, CORAL);
        }
    }
}

fn preview_setup(ui: &mut Ui, r: Rect, s: &Setup) {
    let x = r.left();
    let y = r.top();
    let cards = s.cards().expect("checked copy");
    let street = ["Flop", "Turn", "River"][cards.len() - 3];
    heading(ui, pos2(x, y + 12.), format!("{street} copy"), 19., TEXT);
    let method = s
        .limits
        .compact
        .map_or("Native to Compact Stock", |m| schedule_name(m.schedule()));
    right(ui, pos2(r.right(), y + 12.), method, 15., MINT);
    for (i, c) in cards.into_iter().enumerate() {
        card(ui, rect(x + i as f32 * 53., y + 40., 46., 62.), c);
    }
    let terms = format!(
        "Pot {} bb   ·   Effective stack {} bb",
        s.pot.trim(),
        s.stack.trim()
    );
    paragraph(ui, rect(x, y + 113., r.width(), 37.), terms, TEXT);
    let line = if s.line.is_empty() {
        "Street start".to_owned()
    } else {
        s.line.join(" / ")
    };
    let details = r.with_min_y(y + 150.).with_max_y(r.bottom() - 161.);
    let mut child = ui.new_child(UiBuilder::new().id_salt("prize copy").max_rect(details));
    child.spacing_mut().item_spacing.y = 4.;
    ScrollArea::vertical().show(&mut child, |ui| {
        let bets = if s.menus.is_some() {
            "Advanced sizes · review in Study"
        } else {
            &s.bets
        };
        for (title, v) in [
            ("Study line", line.as_str()),
            ("OOP", &s.oop),
            ("IP", &s.ip),
            ("Opening bets (% pot)", bets),
        ] {
            let text = if v.len() > 4096 {
                "Large input · review in Study"
            } else {
                v
            };
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(MINT, title);
                ui.add(Label::new(RichText::new(text).size(15.)).wrap());
            });
        }
    });
    let limits = s.limits;
    let note = format!(
        "Per solve · {} rounds · {} s · {} MiB · {} threads\nChip target {}% of pot. Both solves use Study sizes.\n\nContributions must fund the pot. The shorter active stack left must equal the effective stack. Every action must fit the tick grid.\n\nEqual-skill ICM for one table. No locks, rake, side pots or bounties. Chip ties split evenly.",
        limits.max_iterations,
        limits.max_seconds,
        limits.max_memory_mb,
        s.threads.trim(),
        s.target.trim()
    );
    paragraph(ui, r.with_min_y(r.bottom() - 158.), note, MUTED);
}
