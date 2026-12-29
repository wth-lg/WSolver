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

pub(super) struct Study {
    spot: Spot,
    seat: Seat,
    job: Option<Job<Report>>,
    plan: Result<Openings, &'static str>,
    progress: Arc<AtomicU64>,
    result: Option<Result<Report, String>>,
}

impl Study {
    pub fn new(spot: Spot) -> Self {
        let has_bet =
            |seat| Openings::new(&spot.game, seat, &SIZES).is_ok_and(|p| p.current() != 0);
        let seat = if !has_bet(Seat::Oop) && has_bet(Seat::Ip) {
            Seat::Ip
        } else {
            Seat::Oop
        };
        Self {
            plan: Openings::new(&spot.game, seat, &SIZES),
            spot,
            seat,
            job: None,
            progress: Default::default(),
            result: None,
        }
    }

    fn run(&mut self, ui: &Ui) {
        let Ok(plan) = Openings::new(&self.spot.game, self.seat, &SIZES) else {
            return;
        };
        let spot = self.spot.clone();
        self.progress = Default::default();
        let progress = self.progress.clone();
        self.result = None;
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

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) -> bool {
        if let Some(result) = self.job.as_ref().and_then(Job::poll) {
            self.result = Some(result);
            self.job = None;
        }
        let top = body.with_max_y(body.top() + 80.);
        let lower = body.with_min_y(top.bottom() + gap);
        let left = lower.with_max_x(lower.left() + (0.30 * lower.width()).clamp(290., 360.));
        let main = lower.with_min_x(left.right() + gap);
        for area in [top, left, main] {
            panel(ui, area);
        }
        if self.header(ui, top.shrink(18.)) {
            return true;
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
            return false;
        }
        match &self.plan {
            Ok(plan) if plan.candidates().len() > 1 => {
                let title = if self.result.is_some() {
                    "Compare again"
                } else {
                    "Run comparison"
                };
                if button(ui, run, title, Some(MINT)) {
                    self.run(ui);
                    return false;
                }
                match &self.result {
                    Some(Ok(report)) => results(ui, r, report),
                    Some(Err(msg)) => warning(ui, r, msg),
                    None => preview(ui, r, plan),
                }
            }
            Ok(_) => warning(
                ui,
                r,
                "No bet reaches the minimum. Check the pot and stacks in the editor.",
            ),
            Err(msg) => warning(ui, r, msg),
        }
        false
    }

    fn header(&self, ui: &Ui, r: Rect) -> bool {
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
        readout(ui, r.with_max_x(r.right() - 175.), "game", || {
            format!("{title}. Board {}. {summary}.", s.board)
        });
        button(
            ui,
            rect(r.right() - 154., r.top() + 2., 154., 40.),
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
                self.result = None;
                self.seat = seat;
                self.plan = Openings::new(&self.spot.game, seat, &SIZES);
                ui.ctx().request_discard("Change Omaha opening");
            }
        }
        let note = "Change just this opening bet. Both players learn a fresh strategy from the start of each game.";
        paragraph(ui, r.with_min_y(at(134.).y), note, TEXT);
        let summary = format!(
            "{}\n{} rounds   ·   {}% goal\nWorkers {}   ·   60 s soft limit total",
            self.spot.training.summary(),
            self.spot.rounds,
            self.spot.target,
            self.spot.threads
        );
        let base = r.bottom() - 155.;
        heading(ui, pos2(r.left(), base), "Training", 16., TEXT);
        paragraph(ui, r.with_min_y(base + 15.), &summary, MUTED);
        readout(
            ui,
            r.with_min_y(at(134.).y).with_max_y(r.bottom() - 50.),
            "choices",
            || format!("{note} {summary}"),
        );
    }
}

fn warning(ui: &Ui, r: Rect, msg: &str) {
    paragraph(ui, r, msg, GOLD);
    announce(ui, r, || msg.to_owned());
}

fn name(c: &Candidate) -> String {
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
        .join(" / ")
}

fn preview(ui: &Ui, r: Rect, p: &Openings) {
    let title = format!("{} ways to play this street", p.candidates().len());
    let intro = "You can always check. Bets that round or cap to the same amount count once.";
    heading(ui, r.min + vec2(0., 13.), &title, 22., TEXT);
    label(ui, r.min + vec2(0., 41.), intro, 14., MUTED);
    readout(ui, r.with_max_y(r.top() + 54.), "intro", || {
        format!("{title}. {intro}")
    });
    let h = ((r.height() - 132.) / p.candidates().len() as f32).min(63.);
    for (i, c) in p.candidates().iter().enumerate() {
        let row = rect(r.left(), r.top() + 64. + i as f32 * h, r.width(), h - 5.);
        ui.painter().rect_filled(row, 8, WELL);
        let value = name(c);
        let pct = percentages(&c.percentages);
        let tag = if i == p.current() { "Current" } else { "" };
        let x = row.left() + 14.;
        let y = row.center().y;
        heading(ui, pos2(x, y), &value, 16., TEXT);
        label(ui, pos2(x + 115., y), &pct, 14., MUTED);
        let bar = rect(row.right() - 263., y - 3., 142., 6.);
        ui.painter().rect_filled(bar, 3, LINE);
        if c.chips > 0 {
            ui.painter().rect_filled(
                bar.with_max_x(bar.left() + bar.width() * c.chips as f32 / c.game.pot as f32),
                3,
                BLUE,
            );
        }
        right(ui, pos2(row.right() - 14., y), tag, 14., MINT);
        readout(ui, row, ("menu", i), || format!("{value}. {pct} {tag}"));
    }
    let foot = if p.omitted().is_empty() {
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

fn results(ui: &Ui, r: Rect, report: &Report) {
    let best = report.verdict();
    let (summary, color) = match best {
        Verdict::Best(i) => (
            format!("{} leads the tested games", name(&report.rows[i].candidate)),
            MINT,
        ),
        Verdict::Overlap => ("Too close to pick one bet".into(), TEXT),
        Verdict::Provisional => ("Goal missed · no recommendation".into(), GOLD),
        Verdict::Incomplete => ("Incomplete · no recommendation".into(), GOLD),
    };
    heading(ui, r.min + vec2(0., 14.), &summary, 21., color);
    let seat = ["OOP", "IP"][report.seat as usize];
    let detail = format!("{seat} expected chips from the start of each game");
    label(ui, r.min + vec2(0., 42.), &detail, 15., MUTED);
    announce(ui, r.with_max_y(r.top() + 57.), || {
        format!("{summary}. {detail}.")
    });
    let x = |f: f32| r.left() + f * r.width();
    let y = r.top() + 77.;
    for (pct, text) in [
        (0.02, "Open"),
        (0.32, "Bet rate"),
        (0.49, "EV (chips)"),
        (0.68, "Gap / pot"),
        (0.85, "Finish"),
    ] {
        label(ui, pos2(x(pct), y), text, 13., MUTED);
    }
    let h = ((r.height() - 157.) / report.rows.len() as f32).min(64.);
    for (i, row) in report.rows.iter().enumerate() {
        let area = rect(r.left(), y + 15. + i as f32 * h, r.width(), h - 4.);
        let y = area.center().y;
        let winner = best == Verdict::Best(i);
        ui.painter()
            .rect_filled(area, 7, if winner { rgb(24, 57, 61) } else { WELL });
        let value = name(&row.candidate);
        let tag = if i == report.current { "Current" } else { "" };
        heading(
            ui,
            pos2(x(0.02), y),
            &value,
            15.,
            if winner { MINT } else { TEXT },
        );
        label(ui, pos2(x(0.19), y), tag, 13., BLUE);
        let metrics = match &row.result {
            Ok(m) => {
                let rate = m
                    .bet_fraction
                    .map_or_else(|| "—".into(), super::super::report::pct);
                let ev = format!("{:.3}", m.seats[report.seat as usize].ev);
                let gap = format!("{}%", decimal(m.gap_pct, 4));
                let (stop, ink) = match m.stopped {
                    Stop::Terminal => ("Fixed", MUTED),
                    Stop::Target => ("Goal met", MINT),
                    Stop::Iterations => ("Rounds", GOLD),
                    Stop::Deadline => ("Time", GOLD),
                };
                label(ui, pos2(x(0.32), y), &rate, 14., TEXT);
                heading(ui, pos2(x(0.49), y), &ev, 15., TEXT);
                label(ui, pos2(x(0.68), y), &gap, 14., MUTED);
                label(ui, pos2(x(0.85), y), stop, 14., ink);
                format!(
                    "Bet rate {rate}. EV {ev} chips. Gap {gap}. {stop}. {} rounds.",
                    m.iterations
                )
            }
            Err(e) => {
                let bounds = area.with_min_x(x(0.32)).shrink(4.);
                paragraph(ui, bounds, e, GOLD);
                ui.interact(area, ui.make_persistent_id(("error", i)), Sense::hover())
                    .on_hover_text(e);
                e.clone()
            }
        };
        readout(ui, area, ("row", i), || format!("{value}. {tag} {metrics}"));
    }
    let foot = if report.seat == Seat::Oop {
        "Bet rate is how often OOP opens. The gap measures how much each player could gain by changing strategy, averaged over both players."
    } else {
        "Bet rate counts only hands after OOP checks. EV includes hands where OOP bets. A dash means there is no bet or the decision is never reached."
    };
    let area = r.with_min_y(r.bottom() - 49.);
    paragraph(ui, area, foot, MUTED);
    readout(ui, area, "explanation", || foot.into());
}
