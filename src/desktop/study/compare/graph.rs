//! The comparison owns one job for its solve and decision. Closing it drops
//! the receiver, so a late reply cannot populate a later comparison.
mod list;
mod plot;
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, TryRecvError},
};
use wsolver::equity::{Options, Outcome, Player};

pub(super) struct Graph {
    cancel: Arc<AtomicBool>,
    rx: Receiver<Result<Box<Chart>, String>>,
    data: Option<Result<Box<Chart>, String>>,
}

impl Drop for Graph {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Graph {
    pub(super) fn start(ctx: &Context, study: &Study, index: usize, actor: usize) -> Self {
        let solved = study.solved.clone();
        let ctx = ctx.clone();
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let task = std::thread::Builder::new().spawn(move || {
            let options = Options {
                threads: solved.tree().spot().threads,
                ..Options::default()
            };
            let result = solved
                .line_equity(index, options, &stop)
                .and_then(|report| {
                    report.ok_or_else(|| "No legal deals reach this decision.".into())
                })
                .map(|report| Box::new(Chart::new(report.players.map(Curve::new), actor)));
            let _ = tx.send(result);
            ctx.request_repaint();
        });
        Self {
            cancel,
            rx,
            data: task
                .err()
                .map(|e| Err(format!("Could not start the graph. {e}"))),
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        node: &Decision,
        actor: usize,
    ) -> Option<usize> {
        if self.data.is_none() {
            self.data = match self.rx.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Disconnected) => Some(Err(
                    "The equity worker stopped. Reopen Compare ranges to retry.".into(),
                )),
                Err(TryRecvError::Empty) => None,
            };
        }
        let body = r.with_min_y(r.top() + 100.);
        match &mut self.data {
            Some(Ok(chart)) => return chart.show(ui, r, node, actor),
            Some(Err(message)) => paragraph(ui, body, message, CORAL),
            None => {
                paragraph(
                    ui,
                    body,
                    "Checking every legal board… Close to cancel.",
                    MUTED,
                );
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_millis(80));
            }
        }
        None
    }
}

struct Point {
    cards: [Card; 2],
    name: String,
    outcome: Outcome,
    share: f64,
    end: f64,
}

const BANDS: [&str; 5] = [
    "All hands",
    "Below 25%",
    "25 to <50%",
    "50 to <75%",
    "75 to 100%",
];

struct Curve {
    overall: Outcome,
    points: Vec<Point>,
    bands: [std::ops::Range<usize>; 5],
    shares: [f64; 5],
}

impl Curve {
    fn new(player: Player) -> Self {
        // Stable sorting keeps the native combo order within an equity tie.
        let mut points: Vec<_> = player
            .combos
            .into_iter()
            .map(|row| Point {
                cards: row.hand.cards,
                name: row.hand.cards.map(card_name).concat(),
                outcome: row.outcome,
                share: row.reach,
                end: 0.,
            })
            .collect();
        points.sort_by(|a, b| a.outcome.equity().total_cmp(&b.outcome.equity()));
        let mut total = 0.;
        for p in &mut points {
            total += p.share;
            p.end = total.min(1.);
        }
        // Preserve internal boundaries. Only the last step absorbs summation error.
        points.last_mut().unwrap().end = 1.;
        let cut =
            [0.25, 0.5, 0.75].map(|limit| points.partition_point(|p| p.outcome.equity() < limit));
        let n = points.len();
        let bands = [0..n, 0..cut[0], cut[0]..cut[1], cut[1]..cut[2], cut[2]..n];
        let shares = bands
            .each_ref()
            .map(|b| points[b.clone()].iter().fold(0., |sum, p| sum + p.share));
        Self {
            overall: player.overall,
            points,
            bands,
            shares,
        }
    }

    fn at(&self, fraction: f64) -> usize {
        // Left-closed steps, with the strongest hand at the right endpoint.
        self.points
            .partition_point(|p| p.end <= fraction)
            .min(self.points.len() - 1)
    }
}

#[derive(Clone, Copy)]
struct Pin {
    fraction: f64,
    rows: [usize; 2],
}

impl Pin {
    fn at(curves: &[Curve; 2], fraction: f64) -> Self {
        Self {
            fraction,
            rows: curves.each_ref().map(|c| c.at(fraction)),
        }
    }
}

struct Chart {
    curves: [Curve; 2],
    pin: Pin,
    preview: Option<Pin>,
    seat: usize,
    band: usize,
    reveal: bool,
}

fn percent(p: f64, full: bool) -> String {
    if p > 0.9999 && !full {
        ">99.99%".into()
    } else {
        view::share(p.min(1.))
    }
}

fn equity(outcome: Outcome) -> String {
    // A rare loss can survive in its own field even when win rounds to one.
    percent(outcome.equity(), outcome.loss == 0. && outcome.tie == 0.)
}

impl Chart {
    fn new(curves: [Curve; 2], seat: usize) -> Self {
        Self {
            pin: Pin::at(&curves, 0.5),
            curves,
            seat,
            band: 0,
            reveal: true,
            preview: None,
        }
    }

    fn show(&mut self, ui: &mut Ui, r: Rect, node: &Decision, actor: usize) -> Option<usize> {
        let origin = r.left_top();
        self.plot(ui, origin);
        self.list(ui, origin + vec2(553., 80.));
        paragraph(
            ui,
            rect(origin.x, origin.y + 459., 531., 64.),
            "The 25th percentile is a quarter of the way through each range by deal share. The higher curve has a larger expected share of the pot if betting stops. Ties split the pot. The hands shown may share cards.",
            MUTED,
        );
        label(
            ui,
            r.left_bottom() + vec2(124., -18.),
            "Hover to preview   ·   Click to pin   ·   Left / Right arrows   ·   Home / End",
            14.,
            MUTED,
        );
        let hand = &self.curves[actor].points[self.pin.rows[actor]];
        if let Some(i) = node.hands.iter().position(|h| h.cards == hand.cards) {
            let title = format!("Show {} {} in Study", SEAT[actor], hand.name);
            if button(
                ui,
                rect(r.right() - 210., r.bottom() - 37., 210., 37.),
                &title,
                Some(MINT),
            ) {
                return Some(i);
            }
        } else {
            right(
                ui,
                r.right_bottom() - vec2(0., 18.),
                "No action EVs for this hand",
                14.,
                GOLD,
            );
        }
        None
    }
}
