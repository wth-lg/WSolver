mod guide;
mod menus;
mod requests;
mod summary;
mod table;
use super::{Draft, Street};
use super::{Job, Spot, announce, cards, decimal, spots::NODES};
use crate::desktop::paint::*;
use chop_solver::cards::parse_board;
use eframe::egui::*;
use std::{
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use wsolver::equity::omaha::{
    deals::Seat,
    postflop::{
        Stop,
        sizing::{Candidate, Openings, Options, Report, Verdict},
    },
};

const SIZES: [u8; 4] = [25, 50, 75, 100];

pub(super) enum Action {
    Stay,
    Back,
    Use(Box<Draft>, Option<Box<Spot>>),
}

fn transfer(draft: &Draft, report: &Report, i: usize, solve: bool) -> Result<Action, String> {
    // Keep the user's original strings, including fields for earlier streets.
    let c = &report.rows[i].candidate;
    let street = match c.game.start {
        Street::Flop => 0,
        Street::Turn => 1,
        Street::River => 2,
    };
    let mut next = Box::new(draft.clone());
    if c.amounts.len() > 3 {
        return Err("Only menus with up to three bets can be edited.".into());
    }
    if i != report.current {
        next.sizes[street][report.seat as usize] = match c.amounts.len() {
            0 => "0".into(),
            1 => c.percentages[0].to_string(),
            _ => super::menus::percentages(&c.percentages),
        };
    }
    let (spot, _) = next.spot()?;
    spot.checked_betting()?;
    Ok(Action::Use(next, solve.then(|| Box::new(spot))))
}

fn actions(ui: &Ui, run: Rect, report: &Report, i: usize, draft: &Draft) -> Result<Action, String> {
    let row = &report.rows[i];
    let choose = run.with_min_y(run.top() - 34.).with_max_y(run.top() - 4.);
    if row.result.is_err() {
        label(
            ui,
            choose.left_center(),
            "Select a completed game",
            14.,
            GOLD,
        );
        readout(ui, choose, "failed choice", || {
            "Select a completed game".into()
        });
        return Ok(Action::Stay);
    }
    if row.candidate.amounts.len() > 3 {
        let bounds = run.with_min_y(choose.top());
        let note = "Four bets are for comparison only. Select up to three bets to study or edit.";
        paragraph(ui, bounds, note, GOLD);
        readout(ui, bounds, "reference", || note.into());
        return Ok(Action::Stay);
    }
    let seat = ["OOP", "IP"][report.seat as usize];
    let mut selection = format!("{seat}   ·   {}", name(&row.candidate, false));
    if row.candidate.amounts.len() > 1 {
        selection = format!("{seat}   ·   Bet {}", prices(&row.candidate));
    } else if i == report.current && row.candidate.percentages.len() > 1 {
        selection.push_str(&format!(
            "   ·   {} inputs",
            row.candidate.percentages.len()
        ));
    } else if let Some(pct) = row.candidate.percentages.first() {
        selection.push_str(&format!("   ·   from {pct}%"));
    }
    heading(ui, choose.left_center(), &selection, 15., TEXT);
    readout(ui, choose, "choice", || format!("Selected {selection}"));
    let edit = run.with_max_x(run.center().x - 4.);
    let open = run.with_min_x(run.center().x + 4.);
    let apply = button(ui, edit, "Use in editor", None);
    let explore = button(ui, open, "Solve & explore", Some(MINT));
    if (apply || explore) && !super::practice::repeated(ui) {
        transfer(draft, report, i, explore)
    } else {
        Ok(Action::Stay)
    }
}

pub(super) struct Study {
    spot: Spot,
    seat: Seat,
    teaching: bool,
    all: bool,
    summary: Option<summary::Summary>,
    guide: Option<guide::Guide>,
    sizes: Vec<u8>,
    editor: Option<requests::Editor>,
    selected: usize,
    transfer_error: Option<String>,
    job: Option<Job<Report>>,
    plan: Result<Openings, &'static str>,
    progress: Arc<AtomicU64>,
    result: Option<Result<Report, String>>,
}

impl Study {
    pub fn new(spot: Spot) -> Self {
        let has_bet = |seat| {
            Openings::including_menu(&spot.game, seat, &SIZES).is_ok_and(|p| p.current() != 0)
        };
        let seat = if !has_bet(Seat::Oop) && has_bet(Seat::Ip) {
            Seat::Ip
        } else {
            Seat::Oop
        };
        let teaching = Draft::is_sizing_example(&spot);
        Self {
            teaching,
            all: false,
            summary: None,
            guide: None,
            plan: Openings::including_menu(&spot.game, seat, &SIZES),
            spot,
            seat,
            sizes: SIZES.to_vec(),
            editor: None,
            selected: 0,
            transfer_error: None,
            job: None,
            progress: Default::default(),
            result: None,
        }
    }

    fn run(&mut self, ui: &Ui) {
        let Ok(plan) = menus::plan(&self.spot, self.seat, &self.sizes, self.all) else {
            return;
        };
        let spot = self.spot.clone();
        self.progress = Default::default();
        let progress = self.progress.clone();
        self.summary = None;
        self.result = None;
        self.transfer_error = None;
        match Job::spawn(ui.ctx().clone(), move |cancel| {
            let deals = spot.plan(cancel)?;
            let options = Options {
                order: spot.training.order,
                layout: spot.limits(),
                max_nodes: NODES,
                training: spot.train_options(),
                total_time: Duration::from_secs(60),
            };
            plan.compare(&deals, options, cancel, |i, rounds| {
                progress.store(
                    ((i as u64 + 1) << 32) | u64::from(rounds),
                    Ordering::Relaxed,
                )
            })
            .ok_or_else(|| "Stopped".to_owned())
        }) {
            Ok(job) => self.job = Some(job),
            Err(e) => self.result = Some(Err(e)),
        }
        ui.ctx().request_discard("Run size comparison");
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32, draft: &Draft) -> Action {
        if let Some(result) = self.job.as_ref().and_then(Job::poll) {
            if let Ok(report) = &result {
                self.selected = match report.verdict() {
                    Verdict::Best(i) => i,
                    _ => report.current,
                };
                if self.all {
                    self.summary = summary::Summary::new(report, &mut self.selected);
                }
            }
            self.result = Some(result);
            self.job = None;
        }
        self.show_guide(ui);
        self.dialog(ui);
        let top = body.with_max_y(body.top() + 80.);
        let lower = body.with_min_y(top.bottom() + gap);
        let left = lower.with_max_x(lower.left() + (0.30 * lower.width()).clamp(290., 360.));
        let main = lower.with_min_x(left.right() + gap);
        for area in [top, left, main] {
            panel(ui, area);
        }
        if self.header(ui, top.shrink(18.)) {
            return Action::Back;
        }
        let left = left.shrink(18.);
        self.settings(ui, left);
        let r = main.shrink(18.);
        let run = left.with_min_y(left.bottom() - 42.);
        if self.job.is_some() {
            let value = self.progress.load(Ordering::Relaxed);
            let (game, round) = (value >> 32, value as u32);
            let title = if game == 0 {
                "Preparing deals".into()
            } else {
                let count = self.plan.as_ref().map_or(0, |p| p.candidates().len());
                format!("Solving game {game} of {count}")
            };
            heading(ui, r.left_center() + vec2(50., -13.), &title, 21., TEXT);
            Spinner::new().color(MINT).paint_at(
                ui,
                Rect::from_center_size(r.left_center() + vec2(16., 0.), vec2(28., 28.)),
            );
            label(
                ui,
                r.left_center() + vec2(50., 16.),
                format!("Round {round} of {}", self.spot.rounds),
                15.,
                MUTED,
            );
            announce(ui, r, || title.clone());
            ui.ctx().request_repaint_after(Duration::from_millis(100));
            if button(ui, run, "Stop comparison", Some(GOLD)) {
                self.job = None;
                ui.ctx().request_discard("Stop size comparison");
            }
            return Action::Stay;
        }
        match &self.plan {
            Ok(plan) if plan.candidates().len() > 1 => {
                let title = if self.result.is_some() {
                    "Compare again"
                } else {
                    "Run comparison"
                };
                let ready = matches!(self.result, Some(Ok(_)));
                let start = if ready {
                    rect(left.right() - 128., left.bottom() - 204., 128., 32.)
                } else {
                    run
                };
                if button(ui, start, title, (!ready).then_some(MINT)) {
                    self.run(ui);
                    return Action::Stay;
                }
                match &self.result {
                    Some(Ok(report)) => {
                        let previous = self.selected;
                        if let Some(summary) = &mut self.summary
                            && summary.open
                        {
                            summary.show(ui, r, report, &mut self.selected);
                        } else {
                            table::results(ui, r, report, &mut self.selected, self.all);
                        }
                        if self.selected != previous {
                            self.transfer_error = None;
                            ui.ctx().request_discard("Change selection");
                        }
                        match actions(ui, run, report, self.selected, draft) {
                            Ok(action) => return action,
                            Err(e) => {
                                self.transfer_error = Some(e);
                                ui.ctx().request_discard("Explain unavailable size");
                            }
                        }
                    }
                    Some(Err(msg)) => warning(ui, r, msg),
                    None if self.all => menus::preview(ui, r, plan),
                    None => preview(ui, r, plan, self.teaching),
                }
            }
            Ok(_) => warning(
                ui,
                r,
                "No bet reaches the minimum. Check the pot and stacks in the editor.",
            ),
            Err(msg) if self.all => {
                if let Some(sizes) = menus::recover(ui, r, &self.spot, self.seat, &self.sizes, msg)
                {
                    self.plan = menus::plan(&self.spot, self.seat, &sizes, true);
                    self.sizes = sizes;
                    ui.ctx().request_discard("Fit menu search");
                }
            }
            Err(msg) => warning(ui, r, msg),
        }
        Action::Stay
    }

    fn header(&mut self, ui: &Ui, r: Rect) -> bool {
        let s = &self.spot;
        let title = format!("Compare bets  ·  {:?}", s.game.start);
        let summary = format!(
            "Pot {}     OOP {}     IP {}    ·    Chips",
            s.game.pot, s.game.stacks[0], s.game.stacks[1]
        );
        heading(ui, r.min + vec2(0., 9.), &title, 22., TEXT);
        label(ui, r.min + vec2(0., 36.), &summary, 14., MUTED);
        if let Ok(board) = parse_board(&s.board) {
            let width = 36.;
            cards(
                ui,
                r.center() - vec2(21.5 * board.len() as f32 - 3.5, 24.5),
                width,
                &board,
                &[],
            );
        }
        readout(ui, r.with_max_x(r.right() - 320.), "game", || {
            format!("{title}. Board {}. {summary}.", s.board)
        });
        let y = r.top() + 2.;
        let back = if let Some(sheet) = &mut self.summary {
            let label = if sheet.open { "All games" } else { "How many?" };
            if button(ui, rect(r.right() - 357., y, 111., 40.), label, Some(BLUE)) {
                sheet.toggle(&mut self.selected);
                self.transfer_error = None;
                ui.ctx().request_discard("Switch size results");
            }
            self.edit(ui, rect(r.right() - 238., y, 100., 40.));
            130.
        } else {
            self.edit(ui, rect(r.right() - 300., y, 136., 40.));
            154.
        };
        button(
            ui,
            rect(r.right() - back, y, back, 40.),
            "Back to editor",
            None,
        )
    }

    fn settings(&mut self, ui: &mut Ui, r: Rect) {
        let at = |y| r.min + vec2(0., y);
        heading(ui, at(10.), "Whose bet changes?", 18., TEXT);
        let seats = [
            (Seat::Oop, "OOP acts first"),
            (Seat::Ip, "IP after a check"),
        ];
        let mut controls = ui.new_child(UiBuilder::new().max_rect(r));
        if self.job.is_some() {
            controls.disable();
        }
        for (i, (seat, title)) in seats.into_iter().enumerate() {
            let row = Rect::from_min_size(at(34. + i as f32 * 45.), vec2(r.width(), 38.));
            let current = self.seat == seat;
            let b = button_response(&controls, row, title, current.then_some(BLUE));
            b.widget_info(|| WidgetInfo::selected(Role::RadioButton, b.enabled(), current, title));
            if b.clicked() && !current {
                self.summary = None;
                self.result = None;
                self.seat = seat;
                self.transfer_error = None;
                self.plan = menus::plan(&self.spot, seat, &self.sizes, self.all);
                ui.ctx().request_discard("Change Omaha opening");
            }
        }
        self.offer_guide(ui, rect(r.left(), r.top() + 187., 137., 30.));
        let switch = rect(r.left() + 144., r.top() + 187., r.width() - 144., 30.);
        if button(
            &controls,
            switch,
            if self.all { "Single bets" } else { "All menus" },
            None,
        ) {
            self.all = !self.all;
            self.summary = None;
            self.result = None;
            self.transfer_error = None;
            self.plan = menus::plan(&self.spot, self.seat, &self.sizes, self.all);
            ui.ctx().request_discard("Change the tested menus");
        }
        let joint = self
            .plan
            .as_ref()
            .is_ok_and(|p| p.candidates()[p.current()].amounts.len() > 1);
        let note = self.transfer_error.as_deref().unwrap_or(if self.all {
            "Test every combination of up to four chip prices. Use Test sizes to change the list."
        } else if joint {
            "Full menu offers your sizes together. Its bet rate counts all bets. Other rows allow one size or no bet."
        } else if self.teaching {
            "OOP has three kings or a missed draw, equally often. IP holds a pair of queens."
        } else {
            "Change just this opening bet. Both players learn a fresh strategy from the start of each game."
        });
        paragraph(
            ui,
            r.with_min_y(at(134.).y),
            note,
            if self.transfer_error.is_some() {
                GOLD
            } else {
                TEXT
            },
        );
        let summary = format!(
            "{}\n{} rounds   ·   {}% goal\nWorkers {}   ·   60 s soft limit total",
            self.spot.training.summary(),
            self.spot.rounds,
            self.spot.target,
            self.spot.threads
        );
        let base = r.bottom() - 188.;
        heading(ui, pos2(r.left(), base), "Training", 16., TEXT);
        paragraph(ui, r.with_min_y(base + 15.), &summary, MUTED);
        readout(
            ui,
            r.with_min_y(at(134.).y).with_max_y(r.bottom() - 80.),
            "choices",
            || format!("{note} {summary}"),
        );
    }
}

fn warning(ui: &Ui, r: Rect, msg: &str) {
    paragraph(ui, r, msg, GOLD);
    announce(ui, r, || msg.to_owned());
}

fn prices(c: &Candidate) -> String {
    let mut chips = c.amounts.iter().map(u32::to_string).collect::<Vec<_>>();
    let Some(last) = chips.pop() else {
        return "Check only".into();
    };
    if chips.is_empty() {
        return last;
    }
    format!("{} or {last}", chips.join(", "))
}

fn name(c: &Candidate, all: bool) -> String {
    if all && c.amounts.len() > 1 {
        if c.amounts.len() == 4 {
            return "All four".into();
        }
        return c
            .amounts
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join("/");
    }
    if c.amounts.len() > 1 {
        return "Full menu".into();
    }
    match c.chips {
        0 => "Check only".to_owned(),
        chips => format!("Bet {chips}"),
    }
}

fn percentages(items: &[u8]) -> String {
    items
        .iter()
        .map(|n| format!("{n}%"))
        .collect::<Vec<_>>()
        .join(if items.len() <= 4 { " / " } else { ", " })
}

fn preview(ui: &Ui, r: Rect, p: &Openings, teaching: bool) {
    let title = format!("{} ways to play this street", p.candidates().len());
    let intro = "You can always check. Bets that round or cap to the same amount count once.";
    heading(ui, r.min + vec2(0., 13.), &title, 22., TEXT);
    label(ui, r.min + vec2(0., 41.), intro, 14., MUTED);
    readout(ui, r.with_max_y(r.top() + 54.), "intro", || {
        format!("{title}. {intro}")
    });
    let h = ((r.height() - 132.) / p.candidates().len() as f32).min(63.);
    let width = if p.candidates().iter().any(|c| c.percentages.len() > 6) {
        72.
    } else {
        142.
    };
    for (i, c) in p.candidates().iter().enumerate() {
        let row = rect(r.left(), r.top() + 64. + i as f32 * h, r.width(), h - 5.);
        ui.painter().rect_filled(row, 8, WELL);
        let value = name(c, false);
        let together = c.amounts.len() > 1;
        let pct = if together {
            format!("Bet {} chips", prices(c))
        } else {
            percentages(&c.percentages)
        };
        let tag = if i == p.current() { "Current" } else { "" };
        let x = row.left() + 14.;
        let y = row.center().y;
        heading(ui, pos2(x, y), &value, 16., TEXT);
        if !pct.is_empty() {
            label(ui, pos2(x + 103., y), &pct, 14., MUTED);
        }
        let bar = rect(row.right() - 121. - width, y - 3., width, 6.);
        let meter = !together && c.percentages.len() <= 8;
        if meter {
            ui.painter().rect_filled(bar, 3, LINE);
        }
        if meter && c.chips > 0 {
            ui.painter().rect_filled(
                bar.with_max_x(bar.left() + bar.width() * c.chips as f32 / c.game.pot as f32),
                3,
                BLUE,
            );
        }
        if !tag.is_empty() {
            right(ui, pos2(row.right() - 14., y), tag, 14., MINT);
        }
        readout(ui, row, ("menu", i), || format!("{value}. {pct} {tag}"));
    }
    let foot = if teaching && p.seat() == Seat::Oop && p.omitted().is_empty() {
        "Kings win at showdown. The missed draw can only win if the queens fold. See what a bigger bet does for the two hands together.".to_owned()
    } else if p.omitted().is_empty() {
        "Compare expected chips for the entire range. The check-only game shows what happens when this player cannot open.".to_owned()
    } else {
        format!(
            "Below minimum or rounded to zero and skipped · {}",
            percentages(p.omitted())
        )
    };
    let area = r.with_min_y(r.bottom() - 48.);
    paragraph(ui, area, &foot, MUTED);
    readout(ui, area, "baseline", || foot.clone());
}
