mod play;
mod summary;
use super::{Answer, Spot, key};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::{Builder, JoinHandle},
    time::Duration,
};
use wsolver::table::external::TestedHand;

struct Question {
    class: usize,
    check: TestedHand,
    chosen: Option<usize>,
}

type Questions = Result<Vec<Question>, String>;

pub(super) struct Round {
    stop: Arc<AtomicBool>,
    job: Option<JoinHandle<Questions>>,
    hands: Questions,
    current: usize,
    review: Option<usize>,
}
impl Drop for Round {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Round {
    pub fn start(a: &mut Answer) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let mut result = Self {
            job: None,
            stop: stop.clone(),
            hands: Ok(Vec::new()),
            current: 0,
            review: None,
        };
        match prepare(a, stop) {
            Ok(job) => result.job = Some(job),
            Err(e) => result.hands = Err(e),
        }
        result
    }

    pub fn show(&mut self, ui: &Ui, head: Rect, area: Rect, spot: &Spot, a: &mut Answer) -> bool {
        let escape = key(ui, Key::Escape);
        if escape && self.review.take().is_some() {
            ui.ctx().request_discard("Review five hands");
            return true;
        }
        if button(
            ui,
            head.with_min_x(head.right() - 156.),
            "Back to prices",
            None,
        ) || escape
        {
            ui.ctx().request_discard("Leave practice");
            return false;
        }
        heading(ui, head.left_center(), "Preflop practice", 20., TEXT);
        if let Some(job) = self.job.take() {
            if job.is_finished() {
                self.hands = job
                    .join()
                    .unwrap_or_else(|_| Err("Practice stopped.".into()));
                ui.ctx().request_discard("Check practice hands");
            } else {
                self.job = Some(job);
                ui.ctx().request_repaint_after(Duration::from_millis(28));
                message(
                    ui,
                    area,
                    "Checking five hands on two separate sets of deals…",
                    MINT,
                );
            }
            return true;
        }
        let hands = match &mut self.hands {
            Err(e) => {
                message(ui, area, e, CORAL);
                return true;
            }
            Ok(hands) => hands,
        };
        if self.current == 5 && self.review.is_none() {
            match summary::show(ui, area, hands, spot, a) {
                Some(summary::Pick::Review(i)) => self.review = Some(i),
                Some(summary::Pick::Again) => {
                    for item in hands {
                        item.chosen = None;
                    }
                    self.current = 0;
                }
                Some(summary::Pick::More) => *self = Self::start(a),
                None => return true,
            }
            ui.ctx().request_discard("Review preflop round");
            return true;
        }
        let i = self.review.unwrap_or(self.current);
        let step = format!("Hand {} of 5", i + 1);
        let pos = head.center() - vec2(102., 0.);
        label(ui, pos, &step, 15., TEXT);
        for j in 0..5 {
            let x = pos + vec2(101. + 23. * j as f32, 0.);
            let bar = Rect::from_center_size(x, vec2(17., 6.));
            ui.painter().rect_filled(
                bar,
                3,
                if j < i {
                    MINT
                } else if i == j {
                    TEXT
                } else {
                    LINE
                },
            );
        }
        readout(
            ui,
            Rect::from_center_size(head.center(), vec2(222., head.height())),
            "drill step",
            || step.clone(),
        );
        let x = area.left() + area.width() * 0.57;
        super::super::felt::show(ui, area.with_max_x(x - 6.), spot, spot.pos());
        let side = area.with_min_x(x + 6.);
        panel(ui, side);
        let next = if self.review.is_some() {
            "Return to summary"
        } else if i == 4 {
            "Finish"
        } else {
            "Next hand"
        };
        if play::show(ui, side.shrink(20.), spot, a, &mut hands[i], next) {
            if self.review.take().is_none() {
                self.current += 1;
            }
            ui.ctx().request_discard("Next preflop hand");
        }
        true
    }
}

fn message(ui: &Ui, b: Rect, note: &str, color: Color32) {
    panel(ui, b);
    paragraph(ui, b.shrink(26.), note, color);
    readout(ui, b, "practice status", || note.to_string());
}

fn prepare(a: &mut Answer, stop: Arc<AtomicBool>) -> Result<JoinHandle<Questions>, String> {
    let order = a.check.chart.practice_five(a.round)?;
    let ids = order.map(|h| a.check.chart.hands[h].representative);
    // The first interval and the next 169 belong to the study views.
    let start = a.check.test.end + (170 + 5 * a.round) * 65536;
    if start > (1 << 31) - 5 * 65536 {
        return Err("No more fresh deals. Solve the spot again.".into());
    }
    let fit = a.profile.clone();
    let job = Builder::new()
        .name("Preflop practice".into())
        .spawn(move || {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(fit.options().threads)
                .build()
                .map_err(|e| e.to_string())?;
            let price = fit.pricing(&[])?;
            order
                .into_iter()
                .zip(ids)
                .enumerate()
                .map(|(i, (class, id))| {
                    let check = price
                        .practice_check(id, start + i as u64 * 65536, &pool, &stop)?
                        .ok_or("Stopped.")?;
                    Ok(Question {
                        class,
                        check,
                        chosen: None,
                    })
                })
                .collect()
        })
        .map_err(|e| e.to_string())?;
    a.round += 1;
    Ok(job)
}
