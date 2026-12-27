use super::{
    Job, Setup, Study,
    files::{self, Entry},
};
use crate::desktop::{limits, paint::*};
use eframe::egui::*;

enum Update {
    List(Vec<Entry>),
    Study(Box<(Setup, Study)>),
}

#[derive(Default)]
pub(in crate::desktop) struct View {
    rows: Vec<Entry>,
    pending: Option<(&'static str, Job<Update>)>,
    error: Option<String>,
    confirm: Option<Entry>,
}

impl View {
    pub fn new(ctx: &Context) -> Self {
        let mut view = Self::default();
        view.refresh(ctx);
        view
    }

    fn refresh(&mut self, ctx: &Context) {
        self.pending = Some((
            "Reading solutions…",
            Job::start(ctx, || files::list().map(Update::List)),
        ));
    }

    pub fn busy(&self) -> bool {
        self.pending.is_some()
    }

    pub fn poll(&mut self, ctx: &Context) -> Option<(Setup, Study)> {
        let result = self.pending.as_ref()?.1.poll(ctx)?;
        self.pending = None;
        self.error = None;
        match result {
            Ok(Update::Study(study)) => return Some(*study),
            Ok(Update::List(rows)) => self.rows = rows,
            Err(e) => self.error = Some(e),
        }
        None
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, busy: bool, limits: &mut limits::Panel) {
        let r = body.shrink(12.);
        let p = r.left_top();
        heading(ui, p + vec2(0., 18.), "Saved solutions", 27., TEXT);
        let n = self.rows.len();
        right(
            ui,
            r.right_top() + vec2(-126., 18.),
            format!("{n} of {} on this Mac", files::SLOTS),
            14.,
            MUTED,
        );
        if button(ui, rect(r.right() - 108., p.y, 108., 36.), "Refresh", None) {
            self.refresh(ui.ctx());
        }
        let (note, color) = if let Some((status, _)) = &self.pending {
            (*status, MINT)
        } else if let Some(error) = &self.error {
            (error.as_str(), CORAL)
        } else if busy {
            (
                "Wait for Study to finish before reopening a solution.",
                GOLD,
            )
        } else {
            (
                "Board and solver come from the saved setup. Reopen checks the results without solving again.",
                MUTED,
            )
        };
        label(ui, p + vec2(0., 56.), note, 15., color);
        let area = r.with_min_y(p.y + 86.);
        if n == 0 {
            panel(ui, area);
            if !self.busy() && self.error.is_none() {
                let at = area.center() - vec2(185., 48.);
                heading(ui, at, "Keep a decision for later", 22., TEXT);
                paragraph(
                    ui,
                    Rect::from_min_size(at + vec2(0., 26.), vec2(375., 100.)),
                    "After solving in Study, choose Save spot and check “Include solved results”. The setup and strategy stay together on this Mac.",
                    MUTED,
                );
            }
            return;
        }
        let mut list = ui.new_child(UiBuilder::new().id_salt("solutions").max_rect(area));
        list.shrink_clip_rect(area);
        ScrollArea::vertical().show(&mut list, |ui| {
            for entry in &self.rows {
                ui.push_id(entry.slot, |ui| {
                    let (_, row) = ui.allocate_space(vec2(area.width() - 14., 100.));
                    let row = row.with_max_y(row.bottom() - 10.);
                    preview(ui, row, entry);
                    let y = row.center().y - 19.;
                    let open = rect(row.right() - 213., y, 112., 38.);
                    if !busy && entry.preview.is_some() && button(ui, open, "Reopen", Some(MINT)) {
                        let selected = entry.clone();
                        let prior = limits.take_job();
                        let load = Job::start(ui.ctx(), move || {
                            if let Some(job) = prior {
                                let _ = job.recv();
                            }
                            files::reopen(&selected).map(|pair| Update::Study(Box::new(pair)))
                        });
                        self.pending = Some(("Checking saved results…", load));
                    }
                    let remove = rect(row.right() - 90., y, 74., 38.);
                    if entry.revision.is_some() && button(ui, remove, "Delete", None) {
                        self.confirm = Some(entry.clone());
                    }
                });
            }
        });
        if let Some(entry) = &self.confirm
            && let Some(delete) = confirm(ui.ctx(), entry)
        {
            if delete {
                let selected = entry.clone();
                self.pending = Some((
                    "Deleting solution…",
                    Job::start(ui.ctx(), move || files::delete(&selected).map(Update::List)),
                ));
            }
            self.confirm = None;
        }
    }
}

fn preview(ui: &mut Ui, row: Rect, entry: &Entry) {
    panel(ui, row);
    let center = row.center().y;
    let x = row.left() + 20.;
    let Some(preview) = &entry.preview else {
        let title = format!("Unreadable solution · File {:02}", entry.slot);
        heading(ui, pos2(x, center - 12.), title, 17., CORAL);
        let note = if entry.revision.is_some() {
            "This copy is damaged or incompatible. You can delete it here."
        } else {
            "Check the file type, size and permissions in the Solutions folder, then refresh."
        };
        label(ui, pos2(x, center + 14.), note, 14., MUTED);
        return;
    };
    for (i, &c) in preview.cards.iter().enumerate() {
        card(ui, rect(x + i as f32 * 42., center - 27., 37., 54.), c);
    }
    let title = rect(x + 230., center - 26., row.width() - 500., 28.);
    crate::desktop::saved::row_label(
        ui,
        title,
        RichText::new(&preview.name).font(bold(18.)).color(TEXT),
    );
    let street = ["Flop", "Turn", "River"][preview.cards.len() - 3];
    let kib = entry.size as f64 / 1024.;
    let size = if kib >= 1024. {
        format!("{:.2} MiB", kib / 1024.)
    } else {
        format!("{kib:.1} KiB")
    };
    label(
        ui,
        title.left_bottom() + vec2(0., 13.),
        format!("{street}   ·   {}   ·   {size}", preview.solver),
        14.,
        MUTED,
    );
}

fn confirm(ctx: &Context, entry: &Entry) -> Option<bool> {
    let name = entry
        .preview
        .as_ref()
        .map(|p| format!("“{}”", p.name))
        .unwrap_or_else(|| format!("Unreadable file {:02}", entry.slot));
    let frame = Frame::new().inner_margin(24).corner_radius(16).fill(PANEL);
    let modal = Modal::new(Id::unique("delete solution"))
        .frame(frame)
        .show(ctx, |ui| {
            let (_, r) = ui.allocate_space(vec2(442., 190.));
            heading(
                ui,
                r.min + vec2(0., 12.),
                "Delete saved solution?",
                23.,
                TEXT,
            );
            let message = format!(
                "{name} and its saved results will be removed from this Mac. This cannot be undone."
            );
            paragraph(ui, r.with_min_y(r.top() + 46.), message, TEXT);
            let y = r.bottom() - 40.;
            if button(ui, rect(r.right() - 265., y, 100., 40.), "Cancel", None) {
                return Some(false);
            }
            let remove = rect(r.right() - 150., y, 150., 40.);
            button(ui, remove, "Delete solution", Some(CORAL)).then_some(true)
        });
    modal
        .inner
        .or_else(|| modal.should_close().then_some(false))
}
