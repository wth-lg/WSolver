use super::*;
use std::sync::{Arc, Mutex};
use wsolver::table::streets::Street;

#[derive(Clone, Default)]
pub(super) struct Tracker(Arc<Mutex<(usize, String)>>);

impl Tracker {
    pub(super) fn preflop(&self, msg: String) {
        *self.0.lock().unwrap() = (0, msg);
    }

    pub(super) fn begin(&self) {
        *self.0.lock().unwrap() = (1, "Preparing the flop".into());
    }

    pub(super) fn street(&self, data: &BoardStudy, street: Street, current: u32) {
        let i = match street {
            Street::Preflop => return,
            Street::Flop => 1,
            Street::Turn => 2,
            Street::River => 3,
        };
        let total = data.rounds[i - 1].config.batches;
        if current <= 1 || current.is_multiple_of(4) || current == total {
            *self.0.lock().unwrap() = (i, format!("{street:?}    ·    Batch {current} of {total}"));
        }
    }

    pub(super) fn price(&self, current: usize, total: usize) {
        *self.0.lock().unwrap() = (4, format!("Pricing decision {current} of {total}"));
    }

    pub(super) fn show(&self, ui: &Ui, b: Rect, data: &BoardStudy) -> (Rect, String) {
        let split = b.left() + b.width() * 0.56;
        let preview = b.with_max_x(split - 6.);
        panel(ui, preview);
        transfer::summary(ui, preview.shrink(22.), data);
        let side = b.with_min_x(split + 6.);
        let status = side.with_max_y(b.top() + 159.);
        let steps = side.with_min_y(status.bottom() + 12.);
        panel(ui, steps);
        let (stage, msg) = self.0.lock().unwrap().clone();
        let list = steps.shrink(22.);
        let h = (list.height() / (data.rounds.len() + 2) as f32).min(64.);
        let mut summary = String::new();
        for (i, title) in ["Preflop", "Flop", "Turn", "River", "Prices"]
            .iter()
            .enumerate()
        {
            if i > data.rounds.len() && i < 4 {
                continue;
            }
            let top = list.top() + h * (i.min(data.rounds.len() + 1)) as f32;
            let row = rect(list.left(), top, list.width(), h - 6.);
            let (state, ink) = if i < stage {
                ("Done", MINT)
            } else if i == stage {
                ui.painter().rect_filled(row, 9, rgb(18, 57, 55));
                ("In progress", TEXT)
            } else {
                ("Waiting", MUTED)
            };
            heading(ui, row.left_center() + vec2(13., 0.), *title, 16., ink);
            right(ui, row.right_center() - vec2(13., 0.), state, 15., ink);
            summary.push_str(&format!("{title}. {state}. "));
        }
        readout(ui, steps, "rebuild steps", || summary.clone());
        let what = if msg.is_empty() {
            "Preparing the table"
        } else {
            &msg
        };
        (
            status,
            format!(
                "{what}\n\nRebuilding this line and checking prices. Cancel to keep the current study."
            ),
        )
    }
}
