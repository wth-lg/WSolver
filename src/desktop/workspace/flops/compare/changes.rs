//! Read two verified revisions on the picker worker. Retain only the active line.
mod boards;

use super::super::{engine, method, preview};
use super::{Line, practice, shortcut, table};
use crate::desktop::{
    model::chips,
    paint::*,
    store::reports::{self, Entry, INVALID},
};
use eframe::egui::*;
use std::sync::atomic::{AtomicBool, Ordering};
use wsolver::{
    navigation::Kind,
    reports::flops::strategy::delta::{self, Model, Sort},
};

struct Source {
    name: String,
    method: String,
    model: Model,
}

impl Source {
    fn read(entry: &Entry, line: &[&str], stop: &AtomicBool) -> Result<Self, String> {
        if stop.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let (header, bytes) = reports::open(entry)?;
        let setup = header.setup;
        if setup.cards().map_err(|_| INVALID)?.len() != 3 {
            return Err(INVALID.into());
        }
        let tree = setup.tree().map_err(|_| INVALID)?;
        tree.decision(&setup.line).map_err(|_| INVALID)?;
        tree.decision(line)
            .map_err(|_| "This decision is absent. Choose a report with the same betting line.")?;
        let model = Model::open(
            tree.spot(),
            &header.boards,
            engine(setup.limits),
            &bytes,
            line,
            stop,
        )
        .map_err(|_| INVALID)?;
        Ok(Self {
            name: header.name,
            method: method(setup.limits),
            model,
        })
    }
}

pub(crate) struct Changes {
    sources: [Source; 2],
    view: delta::Comparison,
    column: usize,
    sort: Sort,
    descending: bool,
    selected: [u8; 3],
    reveal: bool,
    focus: bool,
    details: bool,
}

impl Changes {
    pub(crate) fn open(
        [a, b]: [Entry; 2],
        line: &[String],
        stop: &AtomicBool,
    ) -> Result<Self, String> {
        let line: Vec<_> = line.iter().map(String::as_str).collect();
        let left = Source::read(&a, &line, stop).map_err(
            |_| "Report A changed or is unavailable. Go back and reopen it from Saved reports.",
        )?;
        let right = Source::read(&b, &line, stop)?;
        let actions = &left.model.report().actions;
        let column = actions
            .iter()
            .position(|(_, a)| a.kind == Kind::Call)
            .unwrap_or(0);
        let mut view = delta::compare(&left.model, &right.model, &actions[column].0)?;
        let sort = Sort::AbsoluteChange;
        view.sort(sort, true);
        Ok(Self {
            sources: [left, right],
            selected: view.rows[0].cards,
            view,
            column,
            sort,
            descending: true,
            reveal: true,
            focus: true,
            details: false,
        })
    }

    pub(super) fn show(&mut self, ui: &mut Ui, r: Rect, line: &Line) -> bool {
        let ui = &mut ui.new_child(UiBuilder::new().id_salt("saved action changes").max_rect(r));
        if self.details {
            self.rules(ui.ctx(), line);
            ui.disable();
        }
        let p = r.min + vec2(12., 29.);
        heading(ui, p, "Action rates", 24., TEXT);
        let actor = p + vec2(165., 0.);
        heading(ui, actor, &line.actor, 16., MINT);
        let action = rect(p.x + 420., p.y - 18., 195., 36.);
        self.actions(ui, action, line);
        if button(
            ui,
            rect(r.right() - 326., p.y - 18., 158., 36.),
            "Ranges & rules",
            None,
        ) {
            self.details = true;
            ui.ctx().request_discard("Show model assumptions");
        }
        if button(
            ui,
            rect(r.right() - 158., p.y - 18., 146., 36.),
            "Back to report",
            None,
        ) || (!practice::repeating(ui) && shortcut(ui, Key::Escape))
        {
            return true;
        }
        let context = format!("{}    ·    {}", line.title, line.receipt);
        let bounds = rect(p.x, p.y + 20., r.width() - 24., 26.);
        table::fit(ui, bounds, &context, 15., TEXT);
        readout(ui, bounds, "current line", || {
            format!("{} · {context}", line.actor)
        });
        self.summary(ui, r.with_min_y(r.top() + 82.).with_max_y(r.top() + 225.));
        let body = r.with_min_y(r.top() + 272.);
        let side = body.with_min_x(body.right() - 312.);
        let grid = body.with_max_x(side.left() - 12.);
        let n = self.view.shared;
        let [a, b] = self.sources.each_ref().map(|s| s.model.runs().len() - n);
        let counts = format!(
            "{} of {n} shared flops qualify    ·    {} excluded    ·    {a} only in A    ·    {b} only in B",
            self.view.qualified,
            n - self.view.qualified
        );
        heading(ui, pos2(p.x, body.top() - 23.), &counts, 15., TEXT);
        readout(
            ui,
            rect(p.x, body.top() - 40., grid.width() - 12., 32.),
            "support",
            || counts.clone(),
        );
        right(
            ui,
            pos2(r.right() - 12., body.top() - 23.),
            "Select a flop for reach and quality",
            14.,
            MUTED,
        );
        self.boards(ui, grid);
        self.detail(ui, side);
        false
    }

    fn actions(&mut self, ui: &Ui, r: Rect, line: &Line) {
        let title = &line.actions[self.column].name;
        let b = keyed_button(ui, r, title, None, "action");
        super::chevron(ui, r, true, MINT);
        b.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                b.enabled(),
                format!("Choose action · {title}"),
            )
        });
        if self.focus && b.enabled() && b.sense.is_focusable() && !Popup::is_any_open(ui.ctx()) {
            b.request_focus();
            self.focus = false;
        }
        Popup::menu(&b).show(|ui| {
            self.focus = true;
            ui.set_width(214.);
            for (i, m) in line.actions.iter().enumerate() {
                if ui
                    .add_sized([214., 34.], Button::selectable(i == self.column, &m.name))
                    .clicked()
                {
                    let [a, b] = &self.sources;
                    let key = &a.model.report().actions[i].0;
                    // Both projections and the complete column list were checked on open.
                    if let Ok(mut next) = delta::compare(&a.model, &b.model, key) {
                        next.sort(self.sort, self.descending);
                        self.view = next;
                        self.column = i;
                        self.reveal = true;
                    }
                    ui.close();
                    ui.ctx().request_discard("Change action rate");
                }
            }
        });
    }

    fn rules(&mut self, ctx: &Context, line: &Line) {
        let frame = Frame::new().fill(PANEL).inner_margin(22).corner_radius(14);
        let dialog = Modal::new(Id::unique("comparison inputs")).frame(frame).show(ctx, |ui| {
            ui.set_width(650.);
            ui.spacing_mut().item_spacing.y = 9.;
            ui.heading("Ranges & rules");
            let spot = self.sources[0].model.template();
            let pot = chips(spot.pot);
            let stack = chips(spot.stack);
            ui.label(format!("Heads-up chip EV · No rake · Starting pot {pot} bb · Stack {stack} bb"));
            ui.label("The saved snapshots use the same betting rules through the river.");
            ScrollArea::vertical().max_height(310.).show(ui, |ui| {
                ui.label(format!("{} · {}\n{}", line.title, line.actor, line.receipt));
                for (letter, s) in ["A", "B"].into_iter().zip(&self.sources) {
                    ui.separator();
                    let t = s.model.template();
                    let name = &s.name;
                    let count = s.model.runs().len();
                    let target = chips(t.target_exploitability);
                    let title = format!("{letter}   {name}   ·   {count} picked   ·   {}   ·   Goal {target}% pot", s.method);
                    ui.label(RichText::new(title).color(MINT).size(16.));
                    for (seat, range) in [("OOP", &t.oop_range), ("IP", &t.ip_range)] {
                        ui.label(format!("{seat}   {}", preview(range)));
                    }
                }
            });
            ui.label("Each flop must reach this decision and meet the gap goal in both reports. The gap covers the whole game. Rare lines can still be noisy.");
            ui.label("Action rates compare play at average board shares. The mix term compares board shares at average action rates. Neither measures profit.");
            ui.add_sized([166., 34.], Button::new("Back to rates")).clicked()
        });
        if dialog.inner || dialog.should_close() {
            self.details = false;
            self.focus = true;
            ctx.request_discard("Back to action rates");
        }
    }
}

fn points(change: f64) -> String {
    let pp = 100. * change;
    if pp == 0. {
        "0.000".into()
    } else if pp.abs() < 0.0005 {
        format!("{pp:+.2e}")
    } else {
        format!("{pp:+.3}")
    }
}

impl Changes {
    fn summary(&self, ui: &Ui, r: Rect) {
        panel(ui, r);
        let p = r.min + vec2(18., 25.);
        let split = r.right() - 371.;
        let step = (split - p.x - 165.) / 3.;
        let col = |i: usize| p.x + 165. + step * i as f32;
        heading(ui, p, "Action frequency", 15., MUTED);
        let [a, b] = self.sources.each_ref().map(|s| s.name.as_str());
        for (i, (name, color)) in [
            (format!("A   {a}"), MINT),
            (format!("B   {b}"), BLUE),
            ("B − A  (pts)".into(), TEXT),
        ]
        .into_iter()
        .enumerate()
        {
            table::fit(
                ui,
                rect(col(i), p.y - 14., step - 8., 28.),
                &name,
                15.,
                color,
            );
        }
        readout(
            ui,
            rect(p.x, p.y - 12., split - p.x, 24.),
            "sources",
            || format!("A {a}, B {b}. B minus A in percentage points."),
        );
        ui.painter()
            .vline(split, r.shrink(16.).y_range(), Stroke::new(1., LINE));
        let note = pos2(split + 18., p.y);
        let Some(s) = &self.view.summary else {
            heading(
                ui,
                p + vec2(0., 46.),
                "No shared flops qualify at this decision",
                19.,
                GOLD,
            );
            label(
                ui,
                p + vec2(0., 81.),
                "Inspect a board below or choose another report.",
                15.,
                TEXT,
            );
            let reason = "Both reports need a measured strategy at the target and positive reach on the same flop.";
            paragraph(ui, rect(note.x, note.y, 327., 100.), reason, MUTED);
            readout(ui, r, "no comparison", || {
                format!("No shared flops qualify. {reason}")
            });
            return;
        };
        for (dy, title, rates) in [
            (36., "Reached deals", &s.reached),
            (73., "Each board once", &s.equal),
        ] {
            let at = p + vec2(0., dy);
            heading(ui, at, title, 16., TEXT);
            let values = [
                table::frequency(rates.left),
                table::frequency(rates.right),
                points(rates.change),
            ];
            for (i, v) in values.iter().enumerate() {
                table::fit(
                    ui,
                    rect(col(i), at.y - 14., step - 5., 28.),
                    v,
                    19.,
                    [MINT, BLUE, TEXT][i],
                );
            }
            readout(ui, rect(at.x, at.y - 14., split - p.x, 28.), title, || {
                format!(
                    "{title}. A {}. B {}. Change {} points.",
                    values[0], values[1], values[2]
                )
            });
        }
        let hint = "Reached deals weight each flop by its chance × line reach in that report.";
        label(ui, p + vec2(0., 100.), hint, 14., MUTED);
        readout(ui, rect(p.x, p.y + 89., split - p.x, 20.), "basis", || {
            hint.into()
        });
        let parts = [
            ("Action rates on each flop", points(s.within)),
            ("Mix of flops at this decision", points(s.redistribution)),
        ];
        heading(ui, note, "Reached change in percentage points", 16., TEXT);
        for (i, (name, value)) in parts.iter().enumerate() {
            let at = note + vec2(0., 32. + i as f32 * 28.);
            label(ui, at, name, 15., TEXT);
            right(ui, pos2(r.right() - 18., at.y), value, 17., MINT);
        }
        label(
            ui,
            note + vec2(0., 98.),
            "Both terms use the same qualifying flops.",
            14.,
            MUTED,
        );
        readout(ui, r.with_min_x(split), "components", || {
            format!(
                "Reached change in points. {} {}. {} {}.",
                parts[0].0, parts[0].1, parts[1].0, parts[1].1
            )
        });
    }
}
