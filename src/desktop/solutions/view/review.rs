//! Read-only file review lives separately from Study and the local slots.
use super::*;
use files::portable::{self, Document};
use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use wsolver::Stop;

pub(super) enum Review {
    Choosing(Job<Option<PathBuf>>),
    Reading {
        job: Job<Box<Document>>,
        cancel: Arc<AtomicBool>,
    },
    Ready {
        file: Box<Document>,
        focus: bool,
    },
}

impl Review {
    pub fn start(ctx: &Context) -> Result<Self, String> {
        choose(ctx).map(Self::Choosing)
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        limits: &mut limits::Panel,
    ) -> Option<Result<(), String>> {
        let starting = matches!(self, Self::Choosing(_));
        if let Self::Choosing(picker) = self {
            let path = match picker.poll(ctx)? {
                Ok(Some(path)) => path,
                Ok(None) => return Some(Ok(())),
                Err(error) => return Some(Err(error)),
            };
            let prior = limits.take_job();
            let cancel = Arc::new(AtomicBool::new(false));
            let signal = cancel.clone();
            let job = Job::start(ctx, move || {
                if let Some(job) = prior {
                    let _ = job.recv();
                }
                portable::open(&path, &signal)
            });
            *self = Self::Reading { job, cancel };
        }
        let modal = Modal::new(Id::unique("review study file"))
            .frame(Frame::new().inner_margin(24).corner_radius(16).fill(PANEL))
            .show(ctx, |ui| {
                ui.ctx().accesskit_node_builder(ui.layer_id().id, |node| {
                    node.set_modal();
                    node.set_label("Review solution file");
                });
                ui.spacing_mut().item_spacing.y = 10.;
                ui.set_width(560.);
                if let Self::Ready { file, focus } = self {
                    contents(ui, file);
                    let (_, row) = ui.allocate_space(vec2(560., 40.));
                    let back = button(ui, row.with_max_x(row.left() + 108.), "Back", Some(MINT));
                    if std::mem::take(focus) {
                        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Back")));
                    }
                    back && !repeating(ui)
                } else {
                    ui.label("Checking the setup and saved results…");
                    let (_, row) = ui.allocate_space(vec2(560., 40.));
                    let cancel = button(ui, row.with_max_x(row.left() + 108.), "Cancel", None);
                    if starting {
                        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Cancel")));
                    }
                    cancel && !repeating(ui)
                }
            });
        let close = modal.inner || modal.should_close();
        if let Self::Reading { job, cancel } = self {
            // Drain even a cancelled read before allowing another selection.
            if close {
                cancel.store(true, Ordering::Relaxed);
            }
            let result = job.poll(ctx)?;
            if cancel.load(Ordering::Relaxed) {
                return Some(Ok(()));
            }
            match result {
                Ok(file) => {
                    *self = Self::Ready { file, focus: true };
                    ctx.request_discard("Show verified file");
                }
                Err(e) => return Some(Err(e)),
            }
            return None;
        }
        close.then_some(Ok(()))
    }
}

fn contents(ui: &mut Ui, file: &Document) {
    let s = &file.summary;
    let setup = &file.identity.setup;
    let method = solver(
        setup
            .limits
            .compact
            .map(|c| crate::desktop::model::schedule_name(c.schedule())),
    );
    ui.label(
        RichText::new(format!("File review   ·   {method}"))
            .color(MINT)
            .font(bold(15.)),
    );
    ui.add(Label::new(RichText::new(&file.name).font(bold(22.)).color(TEXT)).truncate());
    ui.horizontal(|ui| {
        let (r, response) =
            ui.allocate_exact_size(vec2(s.board.len() as f32 * 46., 56.), Sense::hover());
        response.widget_info(|| {
            WidgetInfo::labeled(
                Role::Label,
                true,
                format!("Board, {}", card_names(&s.board)),
            )
        });
        for (i, &c) in s.board.iter().enumerate() {
            card(ui, rect(r.left() + 46. * i as f32, r.top(), 40., 54.), c);
        }
        ui.vertical(|ui| {
            ui.label(format!("Starting pot   {} bb", chips(s.pot)));
            ui.label(format!("Stack   {} bb", chips(s.stack)));
        });
    });
    ui.label(RichText::new(&file.decision).color(TEXT).font(bold(16.)));
    let ink = if s.stopped == Stop::Target {
        MINT
    } else {
        GOLD
    };
    ui.label(RichText::new(files::measurement(s.stopped, s.iterations, s.gap)).color(ink));
    ui.separator();
    if s.mix.is_empty() {
        ui.label("No complete action mix is available at this decision.");
    } else {
        ui.label("Action frequencies at this decision   ·   Amounts in bb");
        for (i, (a, p)) in s.mix.iter().enumerate() {
            let (label, ink) = study_action(a, i);
            let pct = if *p > 0. && *p < 0.0005 {
                "<0.1%".into()
            } else if *p < 1. && *p > 0.9995 {
                ">99.9%".into()
            } else {
                format!("{:.1}%", 100. * p)
            };
            ui.label(
                RichText::new(format!("{label}     {pct}"))
                    .font(bold(15.))
                    .color(ink),
            );
        }
    }
    ui.separator();
    ui.label("These results come from the file. WSolver checked its structure without running the solve. Your Library and practice history stay unchanged.");
}

#[cfg(target_os = "macos")]
fn panel() -> Result<objc2::rc::Retained<objc2_app_kit::NSOpenPanel>, String> {
    use objc2_foundation::{NSArray, NSString};
    let main = objc2::MainThreadMarker::new().ok_or("Open the file panel from Library.")?;
    let p = objc2_app_kit::NSOpenPanel::openPanel(main);
    p.setTitle(Some(&NSString::from_str("Review solution file")));
    p.setPrompt(Some(&NSString::from_str("Review")));
    p.setMessage(Some(&NSString::from_str(
        "Choose a local .wsol export. Review supports up to 64 KiB of setup, 8 MiB of results and 8 Native threads. Nothing is added to Library.",
    )));
    #[expect(
        deprecated,
        reason = "UTType requires an extra binding. The reader also checks the extension."
    )]
    p.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&[NSString::from_str(
        "wsol",
    )])));
    p.setAllowsOtherFileTypes(false);
    p.setCanChooseFiles(true);
    p.setCanChooseDirectories(false);
    p.setAllowsMultipleSelection(false);
    p.setResolvesAliases(false);
    p.setCanDownloadUbiquitousContents(false);
    Ok(p)
}

#[cfg(target_os = "macos")]
fn choose(ctx: &Context) -> Result<Job<Option<PathBuf>>, String> {
    Ok(export::present(ctx, panel()?.into_super()))
}

#[cfg(not(target_os = "macos"))]
fn choose(_: &Context) -> Result<Job<Option<PathBuf>>, String> {
    Err("Review file is available on macOS.".into())
}
