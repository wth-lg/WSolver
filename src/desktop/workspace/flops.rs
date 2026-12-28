//! Library owns a snapshot. Only opening a physical board hands it back to Study.
mod compare;
mod filters;
mod list;
mod saved;

use crate::desktop::{
    model::{Limits, Setup, Storage, chips, menus::Menus, schedule_name},
    paint::*,
};
use chop_solver::cards::card_name;
use eframe::egui::*;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
    time::Duration,
};
use wsolver::reports::flops::{self, Catalog, strategy::Engine};

const SAMPLE: [&str; 5] = ["2c3d4h", "2c9sTh", "2c3cAs", "4c6sTs", "2cKhAs"];

fn example() -> Setup {
    let mut menus = Menus::new(0, "");
    menus.cap = 0;
    for seat in menus.streets.iter_mut().flatten().flatten() {
        seat.bets.clear();
    }
    menus.streets[0].as_mut().unwrap()[0].bets = "100".into();
    Setup {
        board: "Ks 7d 2c".into(),
        pot: "10".into(),
        stack: "10".into(),
        oop: "AsAd,KhKc:0.5".into(),
        ip: "AsAh,TsTd:0.5".into(),
        bets: "100".into(),
        menus: Some(Box::new(menus)),
        target: "0.2".into(),
        threads: "2".into(),
        limits: Limits {
            max_iterations: 200,
            max_seconds: 60,
            max_memory_mb: 1024,
            ..Default::default()
        },
        line: vec![],
    }
}

struct Data {
    setup: Setup,
    tree: Arc<wsolver::navigation::Tree>,
    copied: bool,
    method: String,
    catalog: Catalog,
    details: String,
    ranges: [String; 2],
    hits: filters::Hits,
}

fn engine(limits: Limits) -> Engine {
    match limits.compact {
        None => Engine::Native,
        Some(c) => Engine::Compact {
            method: c.schedule(),
            sharing: limits.sharing(),
        },
    }
}

fn method(limits: Limits) -> String {
    match limits.compact {
        Some(c) => format!("Compact {}", schedule_name(c.schedule())),
        None if limits.storage == Storage::I16 => "Native i16".into(),
        None => "Native f32".into(),
    }
}

// Bound layout even for pasted blank lines. Study and Copy use the original text.
fn preview(text: &str) -> String {
    let mut chars = text.split_whitespace().flat_map(|w| w.chars().chain([' ']));
    let mut preview: String = chars.by_ref().take(160).collect();
    if chars.next().is_some() {
        preview.push('…');
    }
    preview
}

impl Data {
    fn engine(&self) -> Engine {
        engine(self.setup.limits)
    }

    fn load(study: Option<Setup>, cancel: &AtomicBool) -> Result<Self, String> {
        let copied = study.is_some();
        let mut setup = study.unwrap_or_else(example);
        setup.line.clear();
        if setup.cards()?.len() != 3 {
            return Err("Study needs a flop. Enter three cards in Study, then copy again.".into());
        }
        let tree = setup.tree()?;
        let s = tree.spot();
        let opening = |line: &[&str]| -> Result<String, String> {
            Ok(tree
                .decision(line)?
                .choices
                .iter()
                .map(|c| study_action(&c.action, c.column).0)
                .collect::<Vec<_>>()
                .join("  ·  "))
        };
        let limits = setup.limits;
        let method = method(limits);
        let suits = if limits.isomorphism {
            "Share suits when possible"
        } else {
            "Keep suits separate"
        };
        let details = format!(
            "Pot {} bb   ·   Stack {} bb\nOOP   {}\nIP after check   {}\nRaise cap   {}\n{} iterations   ·   {} s   ·   {} MiB\n{} threads   ·   Target {}% pot\n{method}   ·   {suits}",
            chips(s.pot),
            chips(s.stack),
            opening(&[])?,
            opening(&["check"])?,
            s.raise_cap,
            s.max_iterations,
            setup.limits.max_seconds,
            s.max_memory_mb,
            s.threads,
            s.target_exploitability
        );
        let catalog =
            flops::calculate([&setup.oop, &setup.ip], s.threads, cancel)?.ok_or("Cancelled")?;
        let hits = filters::Filters::default().apply(&catalog);
        let ranges = [&setup.oop, &setup.ip].map(|text| preview(text));
        Ok(Self {
            tree: Arc::new(tree),
            ranges,
            setup,
            copied,
            method,
            catalog,
            details,
            hits,
        })
    }
}

struct Job {
    cancel: Arc<AtomicBool>,
    rx: Receiver<Result<Data, String>>,
}

#[derive(Default)]
pub(super) struct Browser {
    pending: Option<Setup>,
    job: Option<Job>,
    result: Option<Result<Data, String>>,
    filters: filters::Filters,
    list: list::List,
    comparison: Option<compare::View>,
    dialog: Option<saved::Dialog>,
}

impl Browser {
    fn replace(&mut self, study: Option<&Setup>) {
        if let Some(job) = &self.job {
            job.cancel.store(true, Ordering::Relaxed);
        }
        self.result = None;
        self.filters = Default::default();
        self.list.browse();
        if let Some(s) = study
            && let Err(e) = s.check_size()
        {
            self.pending = None;
            self.result = Some(Err(e));
            return;
        }
        self.pending = study.cloned();
    }

    // An old result may already be in the channel when a new request arrives.
    // Drain and discard it before starting a replacement on the latest snapshot.
    fn poll(&mut self, ctx: &Context) {
        if let Some(job) = &self.job {
            let result = match job.rx.try_recv() {
                Ok(value) => value,
                Err(TryRecvError::Disconnected) => {
                    Err("Counting stopped. Choose a setup to try again.".into())
                }
                Err(TryRecvError::Empty) => {
                    ctx.request_repaint_after(Duration::from_millis(50));
                    return;
                }
            };
            if !job.cancel.load(Ordering::Relaxed) {
                if let Ok(data) = &result
                    && !data.copied
                {
                    self.list.selected = data.hits.ids[..SAMPLE.len()].to_vec();
                }
                self.result = Some(result);
            }
            self.job = None;
        }
        if self.result.is_none() {
            let study = self.pending.take();
            let (tx, rx) = mpsc::sync_channel(1);
            let cancel = Arc::new(AtomicBool::new(false));
            self.job = Some(Job {
                cancel: cancel.clone(),
                rx,
            });
            let wake = ctx.clone();
            if let Err(e) = thread::Builder::new().spawn(move || {
                let _ = tx.send(Data::load(study, &cancel));
                wake.request_repaint();
            }) {
                self.job = None;
                self.result = Some(Err(e.to_string()));
            }
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        gap: f32,
        study: &Setup,
        busy: bool,
    ) -> Option<Setup> {
        if let Some(dialog) = &mut self.dialog {
            if let Some(done) = dialog.show(ui.ctx()) {
                match done {
                    saved::Done::Close => {}
                    saved::Done::Compared(changes) => {
                        if let Some(v) = &mut self.comparison {
                            v.changes = Some(changes);
                        }
                    }
                    saved::Done::Saved(name) => {
                        if let Some(v) = &mut self.comparison {
                            v.saved(name);
                        }
                    }
                    saved::Done::Opened(opened) => {
                        let (data, ids, view) = *opened;
                        self.filters = Default::default();
                        self.list.browse();
                        self.list.selected = ids;
                        self.result = Some(Ok(data));
                        self.comparison = Some(view);
                    }
                }
                self.dialog = None;
                ui.ctx().request_discard("Close saved report dialog");
                return None;
            }
            ui.disable();
        }
        if self.comparison.is_some()
            && let Some(Ok(data)) = &self.result
        {
            return compare::show(
                ui,
                r,
                data,
                &self.list.selected,
                busy,
                &mut self.comparison,
                &mut self.dialog,
            );
        }
        let x = r.left() + 10.;
        let y = r.top() + 30.;
        heading(ui, pos2(x, y), "Flop reports", 27., TEXT);
        let help = "Pick flops to compare. Open replaces Study with a new solve.";
        label(ui, pos2(x, y + 29.), help, 14., MUTED);
        let preset = rect(r.right() - 288., y - 10., 146., 38.);
        let copy = rect(r.right() - 132., y - 10., 122., 38.);
        if button(ui, preset, "Shove example", None) {
            self.replace(None);
        }
        if button(ui, copy, "Copy Study", None) {
            self.replace(Some(study));
        }
        self.poll(ui.ctx());
        if self.job.is_none()
            && button(
                ui,
                rect(r.right() - 570., y - 10., 142., 38.),
                "Saved reports",
                None,
            )
        {
            self.dialog = Some(saved::Dialog::list(ui.ctx()));
            ui.ctx().request_discard("Browse saved reports");
            return None;
        }
        let area = r.with_min_y(y + 50.);
        let data = match &mut self.result {
            Some(Ok(data)) => data,
            res => {
                panel(ui, area);
                let at = area.min + vec2(26., 36.);
                if let Some(Err(e)) = res {
                    heading(ui, at, "Cannot load this setup", 21., CORAL);
                    paragraph(ui, area.shrink(26.).with_min_y(at.y + 24.), e, MUTED);
                } else {
                    heading(ui, at, "Counting legal deals…", 20., MINT);
                }
                return None;
            }
        };
        let compare = rect(r.right() - 418., y - 10., 120., 38.);
        if button(ui, compare, "Compare", Some(MINT)) {
            self.comparison = Some(compare::View::new(&data.tree));
            ui.ctx().request_discard("Show comparison");
            return None;
        }
        let left = area.with_max_x(area.left() + (r.width() * 0.29).clamp(310., 360.));
        panel(ui, left);
        let side = left.shrink(16.);
        source(ui, side, data);
        if self.filters.show(ui, side.with_min_y(side.top() + 132.)) {
            data.hits = self.filters.apply(&data.catalog);
            self.list.browse();
        }
        let cards = self
            .list
            .show(ui, area.with_min_x(left.right() + gap), data, busy)?;
        let mut setup = data.setup.clone();
        setup.board = cards.map(card_name).join(" ");
        Some(setup)
    }
}

fn details(ui: &Ui, area: Rect, data: &Data) {
    let s = &data.setup;
    let b = hit(ui, area, "flop details");
    b.widget_info(|| WidgetInfo::labeled(Role::Button, b.enabled(), "Details"));
    ui.painter().rect_filled(
        b.rect,
        6,
        if b.hovered() || b.has_focus() {
            LINE
        } else {
            WELL
        },
    );
    let at = b.rect.left_center() + vec2(11., 0.);
    heading(ui, at, "Details", 13., MINT);
    let frame = Frame::popup(ui.style()).fill(PANEL).inner_margin(12);
    Popup::menu(&b).frame(frame).show(|ui| {
        ui.set_width(290.);
        ui.label(RichText::new("Flop model  ·  bb").color(MINT).strong());
        ui.label(&data.details);
        for (i, text) in [&s.oop, &s.ip].into_iter().enumerate() {
            ui.separator();
            let title = ["Copy OOP range", "Copy IP range"][i];
            if ui.button(RichText::new(title).color(MINT)).clicked() {
                ui.ctx().copy_text(text.clone());
            }
            ui.label(data.ranges[i].trim_end());
        }
    });
}

fn source(ui: &Ui, r: Rect, data: &Data) {
    let p = r.min;
    let title = if data.copied {
        "Study snapshot"
    } else {
        "Pot-sized shove"
    };
    heading(ui, p + vec2(0., 12.), title, 18., TEXT);
    details(ui, rect(r.right() - 72., p.y, 72., 25.), data);
    let draw = |at: Pos2, text: &str, color| {
        let font = FontId::proportional(14.);
        let mut job = text::LayoutJob::simple_singleline(text.into(), font, color);
        job.wrap = epaint::text::TextWrapping::truncate_at_width(r.right() - at.x);
        let g = ui.painter().layout_job(job);
        ui.painter()
            .galley(at - vec2(0., g.size().y / 2.), g, color);
    };
    let summary = data.details.lines().next().unwrap_or_default();
    draw(p + vec2(0., 40.), summary, MUTED);
    for (i, name) in ["OOP", "IP"].into_iter().enumerate() {
        let at = p + vec2(0., 69. + i as f32 * 24.);
        heading(ui, at, name, 12., if i == 0 { MINT } else { BLUE });
        draw(at + vec2(44., 0.), data.ranges[i].trim_end(), TEXT);
    }
    ui.painter()
        .hline(r.x_range(), p.y + 117., Stroke::new(1., LINE));
}
