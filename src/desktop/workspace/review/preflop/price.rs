//! One worker per open decision. Dropping a panel cancels both passes and its reply.
use super::*;
use chop_solver::equity::combo_index;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, TryRecvError},
};
use wsolver::table::{
    deals::sample::Sampler,
    sampled::{
        self,
        chart::{self, Conditional, Row},
    },
};

pub(super) struct Price {
    pub row: Row,
    pub report: Arc<sampled::Report>,
}

pub(super) struct Job<T> {
    cancel: Arc<AtomicBool>,
    rx: Receiver<Result<T, String>>,
}

impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl<T: Send + 'static> Job<T> {
    pub fn start(
        ctx: Context,
        run: impl FnOnce(&AtomicBool) -> Result<T, String> + Send + 'static,
    ) -> Result<Self, String> {
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        std::thread::Builder::new()
            .spawn(move || {
                let _ = tx.send(run(&flag));
                ctx.request_repaint();
            })
            .map_err(|_| "Could not start the worker.")?;
        Ok(Self { cancel, rx })
    }

    pub fn poll(&self) -> Option<Result<T, String>> {
        match self.rx.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("The worker stopped. Try again.".into())),
        }
    }
}

pub(super) fn sample(
    model: &Model,
    [a, b]: [u8; 2],
    ranges: &[String; 2],
    stop: &AtomicBool,
) -> Result<Price, String> {
    let ranges = ranges.each_ref().map(|r| match r.trim() {
        "*" => "22+,32+,42+,52+,62+,72+,82+,92+,T2+,J2+,Q2+,K2+,A2+",
        s => s,
    });
    let combo = combo_index(a, b) as u16;
    let actor = model.tree.node(model.node).unwrap().actor().unwrap();
    let options = sampled::Options {
        seed: 42,
        batches: 64,
        batch_size: 8192,
        ..Default::default()
    };
    let sampler = Sampler::new(&ranges, options.seed, options.start).map_err(
        |_| "Check both ranges. Use * or hands such as JJ,AKs, up to 16 KiB per player.",
    )?;
    if !sampler.ranges()[actor].iter().any(|&(id, _)| id == combo) {
        return Err("Include your exact two cards in your starting range.".into());
    }
    let report = sampled::solve(&model.tree, &ranges, options, stop)?.ok_or("Cancelled")?;
    // No other evaluations on this profile. The chart starts where training stops.
    let fresh = chart::Options {
        proposals: options.batches * options.batch_size as u32,
        ..Default::default()
    };
    let chart = report
        .chart(&model.tree, model.node, fresh, stop)?
        .ok_or("Cancelled")?;
    let row = chart
        .combos
        .into_iter()
        .find(|c| c.combo == combo)
        .map(|c| c.row)
        .ok_or("Your hand is missing from the chart.")?;
    Ok(Price {
        row,
        report: Arc::new(report),
    })
}

pub(super) fn support<'a>(ui: &mut Ui, row: &'a Row) -> Option<&'a Conditional> {
    let train = row.training;
    ui.label(format!("Training with your cards    ·    Dealt {}    ·    Positive reach for opponent {}    ·    Both players {}",
        train.dealt, train.counterfactual, train.reached));
    let Some(v) = &row.conditional else {
        let why = if row.dealt == 0 {
            "Your cards were blocked or missed in the fresh deals."
        } else {
            "This line had zero weight with your cards."
        };
        ui.colored_label(
            GOLD,
            format!(
                "Fresh deals {}   ·   Reached {}   ·   {why} No price.",
                row.dealt, row.reached
            ),
        );
        return None;
    };
    let reach = 100. * row.weight / f64::from(row.dealt);
    let chance = if reach < 0.0001 {
        format!("{reach:.2e}")
    } else {
        format!("{reach:.4}")
    };
    ui.label(format!("Fresh deals with your cards    ·    Dealt {}    ·    Positive reach {}    ·    Line {chance}%    ·    Effective {:.1} after weighting",
        row.dealt, row.reached, v.effective_samples));
    ui.colored_label(
        MUTED,
        format!(
            "Deals using untrained play    ·    Before {}    ·    Here {}    ·    Later {}",
            v.prefix_fallback, v.actor_fallback, v.suffix_fallback
        ),
    );
    if v.prefix_fallback + v.actor_fallback + v.suffix_fallback > 0 {
        ui.colored_label(GOLD, "No price. Some deals relied on a uniform fallback.");
    } else if train.reached == 0 || train.counterfactual < 30 || v.effective_samples < 30. {
        ui.colored_label(
            GOLD,
            "No price. We require this line in training, 30 samples with opponent reach and 30 effective fresh deals.",
        );
    } else {
        return Some(v);
    }
    None
}
