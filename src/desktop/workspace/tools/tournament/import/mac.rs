mod preview;
mod reader;

use super::*;
use crate::desktop::jobs::{Job, picker};
use preview::Crop;
use std::path::PathBuf;

const CHOOSE: &str = "Read image…";
const PASTE: &str = "Paste table";
const MESSAGE: &str = "Choose one downloaded PNG or JPEG, up to 8 MiB. Include just Place and Payout or Seat and Chips with their headings. Check every number before use.";

#[derive(Default)]
pub(super) struct Source {
    pub(super) picker: Option<Job<Option<PathBuf>>>,
    state: State,
}

#[derive(Default)]
enum State {
    #[default]
    Text,
    Reading(reader::Task),
    Crop(Crop),
}

impl Panel {
    pub(super) fn image(&mut self, ui: &mut Ui, r: Rect, exact: &Exact) -> bool {
        let ctx = ui.ctx();
        let choose = rect(r.right() - 228., r.top(), 134., 30.);
        let active = ui.is_enabled()
            && ui.memory(|m| m.top_modal_layer().is_none())
            && !Popup::is_any_open(ctx);
        let selected = if let Some(job) = &self.source.picker {
            match job.poll(ctx) {
                None => return true,
                Some(result) => {
                    self.source.picker = None;
                    ctx.request_discard("Return from image selection");
                    result.transpose()
                }
            }
        } else if active {
            ui.input_mut(
                |i| match std::mem::take(&mut i.raw.dropped_files).as_slice() {
                    [] => None,
                    [one] => Some(Ok(one.path().to_owned())),
                    _ => Some(Err("Drop one PNG or JPEG at a time.".into())),
                },
            )
        } else {
            None
        };

        if let Some(file) = selected {
            self.review = None;
            self.error = None;
            self.source.state = match file.and_then(|path| reader::Task::start(ctx, path)) {
                Ok(task) => {
                    call::go(ui, PASTE);
                    State::Reading(task)
                }
                Err(e) => {
                    self.error = Some(e);
                    call::go(ui, CHOOSE);
                    State::Text
                }
            };
        }

        if let State::Reading(task) = &self.source.state
            && let Some(result) = task.poll(ctx)
        {
            self.source.state = match result {
                Ok(reader::Read { image, reading }) => {
                    let crop = Crop::new(ctx, image, &reading.sheet, reading.bands);
                    self.review = Some(review::Review::new(reading.sheet, exact));
                    State::Crop(crop)
                }
                Err(e) => {
                    self.error = Some(e);
                    call::go(ui, CHOOSE);
                    State::Text
                }
            };
            ctx.request_discard("Show tournament image");
        }
        if !matches!(self.source.state, State::Reading(_))
            && button(ui, choose, CHOOSE, Some(GOLD))
            && call::fresh(ui)
        {
            match picker::open(
                ctx,
                "Read tournament image",
                "Review",
                MESSAGE,
                &["png", "jpeg", "jpg"],
            ) {
                Ok(job) => self.source.picker = Some(job),
                Err(e) => {
                    self.review = None;
                    self.source.state = State::Text;
                    self.error = Some(e);
                }
            }
        }
        let area = r.with_min_y(r.top() + 53.).with_max_y(r.bottom() - 56.);
        match &mut self.source.state {
            State::Text => return false,
            State::Reading(_) => {
                let center = pos2(area.center().x, area.center().y - 54.);
                Spinner::new()
                    .color(MINT)
                    .paint_at(ui, Rect::from_center_size(center, vec2(30., 30.)));
                let area = area.with_min_y(center.y + 38.).shrink2(vec2(24., 0.));
                let hint = "Reading on this Mac… The first image may take a minute. You can switch to paste at any time.";
                paragraph(ui, area, hint, TEXT);
                readout(ui, area, "reading image", || hint.into());
            }
            State::Crop(crop) => crop.show(ui, area),
        }
        if button(
            ui,
            rect(r.left(), r.bottom() - 38., r.width(), 38.),
            PASTE,
            None,
        ) && call::fresh(ui)
        {
            self.source = Source::default();
            self.review = None;
            call::go(ui, INPUT);
        }
        true
    }
}
