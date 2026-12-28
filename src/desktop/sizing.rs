//! Edit an isolated draft. Only Apply can replace the active sizes.
mod line;
mod plans;

use super::{
    fields,
    model::{
        Setup, display_chips,
        menus::{MAX_ACTIONS, Menus, STREETS, Sizes},
    },
    paint::*,
    store::plans::Plan,
};
use eframe::egui::*;
use wsolver::navigation::{Kind, MAX_DECISIONS, Tree};

pub(super) struct Editor {
    original: Box<Setup>,
    draft: Setup,
    inactive: Option<Box<Menus>>,
    inactive_bets: String,
    first: usize,
    street: usize,
    preview: Result<(String, String), String>,
    line: line::Preview,
    plans: Option<Box<plans::Panel>>,
    source: Option<Box<Plan>>,
    plan_changes: bool,
    returning: bool,
    opening: bool,
}

pub(super) fn field(ui: &mut Ui, r: Rect, setup: &mut Setup, editor: &mut Option<Editor>) -> bool {
    let y = r.top() - 15.;
    let advanced = setup.menus.is_some();
    label(
        ui,
        pos2(r.left(), y),
        if advanced {
            "Bet sizes"
        } else {
            "Bet sizes (% pot)"
        },
        13.,
        MUTED,
    );
    let edit = rect(r.right() - 118., y - 11., 118., 22.);
    let changed = if let Some(menus) = &setup.menus {
        let cap = match menus.cap {
            0 => "No raises",
            1 => "1 raise max",
            _ => "2 raises max",
        };
        ui.painter().rect_filled(r, 7, WELL);
        heading(ui, r.left_center() + vec2(9., 0.), "Advanced", 14., MINT);
        right(ui, r.right_center() - vec2(9., 0.), cap, 13., TEXT);
        false
    } else {
        fields::input(ui, r, "Bet sizes (% of pot)", &mut setup.bets, false)
    };
    let Ok(board) = setup.check_size().and_then(|_| setup.cards()) else {
        right(ui, edit.right_center(), "Advanced sizes", 13., MUTED);
        ui.interact(edit, ui.make_persistent_id("sizing help"), Sense::hover())
            .on_hover_text("Fix the board or input length before selecting streets.");
        return changed;
    };
    if ui.memory(|m| m.allows_interaction(ui.layer_id()))
        && ui.data_mut(|data| {
            data.remove_temp::<()>(Id::unique("restore sizing"))
                .is_some()
        })
    {
        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Advanced sizes")));
    }
    if button(ui, edit, "Advanced sizes", None) {
        let first = board.len() - 3;
        let mut draft = setup.clone();
        draft.line.clear();
        draft
            .menus
            .get_or_insert_with(|| Box::new(Menus::new(first, &draft.bets)))
            .set_start(first);
        *editor = Some(Editor {
            original: Box::new(setup.clone()),
            plans: None,
            source: None,
            plan_changes: false,
            returning: false,
            preview: preview(&draft, first),
            line: line::Preview::default(),
            opening: true,
            draft,
            inactive: None,
            inactive_bets: setup.bets.clone(),
            first,
            street: first,
        });
    }
    changed
}

fn preview(setup: &Setup, first: usize) -> Result<(String, String), String> {
    openings(&setup.study_tree()?, first)
}

fn openings(tree: &Tree, first: usize) -> Result<(String, String), String> {
    let count = tree.decisions().len();
    let opening = |node: &wsolver::navigation::Decision| {
        if node.choices.len() == 1 {
            return "Check only".into();
        }
        node.choices[1..]
            .iter()
            .map(|c| match c.action.kind {
                Kind::AllIn => format!("All-in {}", display_chips(c.action.amount)),
                _ => display_chips(c.action.amount),
            })
            .collect::<Vec<_>>()
            .join(" / ")
    };
    let root = &tree.decisions()[0];
    let checked = tree.decision(&["check"])?;
    Ok((
        format!(
            "{}   ·   {count} of {MAX_DECISIONS} decisions   ·   Opening bets (bb)",
            STREETS[first]
        ),
        format!("OOP   {}\nIP   {}", opening(root), opening(checked)),
    ))
}

pub(super) fn show(ctx: &Context, editor: &mut Option<Editor>, setup: &mut Setup) -> bool {
    let Some(sizes) = editor else { return false };
    let walking = sizes.line.is_open();
    let browsing = sizes.plans.is_some();
    let stale = *sizes.original != *setup;
    let cancel = ctx.input(|i| i.key_pressed(Key::Escape));
    let margin = if ctx.content_rect().width() < 810. {
        12
    } else {
        24
    };
    let modal = Modal::new(Id::unique("sizing editor"))
        .frame(
            Frame::new()
                .inner_margin(margin)
                .corner_radius(18)
                .fill(PANEL)
                .stroke(Stroke::new(1., LINE)),
        )
        .backdrop_color(Color32::from_black_alpha(185))
        .show(ctx, |ui| {
            let space = ctx.content_rect().size() - Vec2::splat(2. * margin as f32 + 16.);
            ui.set_width(space.x.min(736.));
            ui.set_height(space.y.min(514.));
            ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if stale {
                        ui.label(
                            "The spot changed. Reopen Advanced sizes to check the new amounts.",
                        );
                        return ui.button("Close").clicked().then_some(false);
                    }
                    let result = sizes.panel(ui);
                    if let Some(id) = ui.memory(|m| m.focused())
                        && let Some(control) = ctx.read_response(id)
                        && control.layer_id == ui.layer_id()
                        && control.gained_focus()
                    {
                        ui.scroll_to_rect_animation(
                            control.rect.expand(4.),
                            None,
                            style::ScrollAnimation::none(),
                        );
                    }
                    result
                })
                .inner
        });
    let closed = modal.should_close() || cancel;
    if !closed && modal.inner.is_none() {
        return false;
    }
    if !stale && (walking || browsing) {
        if walking {
            sizes.line.close();
        } else {
            sizes.plans = None;
            sizes.returning = true;
        }
        if let Some(plan) = &sizes.source
            && let Err(error) = plan.check()
        {
            sizes.preview = Err(error);
        }
        return false;
    }
    let apply = !closed && modal.inner == Some(true) && !stale;
    if apply
        && sizes.draft.menus.is_some()
        && let Some(plan) = &sizes.source
        && let Err(error) = plan.check().and_then(|_| plans::validate(&sizes.draft))
    {
        sizes.preview = Err(error);
        return false;
    }
    let changed = apply && sizes.changed();
    ctx.data_mut(|data| data.insert_temp(Id::unique("restore sizing"), ()));
    ctx.request_repaint();
    let draft = editor.take().unwrap().draft;
    if changed {
        setup.bets = draft.bets;
        setup.menus = draft.menus;
        return true;
    }
    false
}

impl Editor {
    fn panel(&mut self, ui: &mut Ui) -> Option<bool> {
        let (_, bounds) = ui.allocate_space(vec2(736., 514.));
        let r = bounds.shrink(4.);
        if self.line.is_open() {
            return self.line.draw(ui, r, &self.draft).then_some(false);
        }
        if self.plans.is_some() {
            return self.browse(ui, r).then_some(false);
        }
        if !ui.is_sizing_pass() && std::mem::take(&mut self.opening) {
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(STREETS[self.first])));
        }
        self.draw(ui, r);
        let y = r.bottom() - 38.;
        let split = r.right() - 226.;
        let status = r.with_max_x(split - 12.).with_min_y(y - 6.);
        if button(ui, rect(split, y, 102., 38.), "Cancel", None) {
            return Some(false);
        }
        let apply = rect(r.right() - 112., y, 112., 38.);
        match &self.preview {
            Ok((info, sizes)) => {
                readout(ui, status, "opening amounts", || format!("{info}. {sizes}"));
                heading(ui, status.left_top(), info, 14., MINT);
                label(ui, status.left_top() + vec2(0., 28.), sizes, 13., TEXT);
                if button(ui, apply, "Apply", Some(MINT)) {
                    return Some(true);
                }
            }
            Err(e) => {
                paragraph(ui, status, e, CORAL);
                readout(ui, status, "size error", || e.clone());
                ui.painter().text(
                    apply.center(),
                    Align2::CENTER_CENTER,
                    "Apply",
                    bold(14.),
                    MUTED,
                );
            }
        }
        None
    }

    fn draw(&mut self, ui: &mut Ui, r: Rect) {
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 15.), "Bet sizes", 24., TEXT);
        let mut changed = false;
        for (i, title) in ["Simple", "Advanced"].iter().enumerate() {
            let active = self.draft.menus.is_some() == (i == 1);
            if button(
                ui,
                rect(r.right() - 214. + i as f32 * 110., y, 104., 32.),
                title,
                active.then_some(MINT),
            ) && !active
            {
                std::mem::swap(&mut self.draft.menus, &mut self.inactive);
                std::mem::swap(&mut self.draft.bets, &mut self.inactive_bets);
                changed = true;
            }
        }
        if let Some(menus) = &mut self.draft.menus {
            for (i, title) in STREETS.iter().enumerate().skip(self.first) {
                let tab = rect(x + (i - self.first) as f32 * 88., y + 56., 80., 32.);
                if button(ui, tab, title, (i == self.street).then_some(MINT)) {
                    self.street = i;
                }
            }
            if let Some(plan) = &self.source {
                let text = format!("Draft from {}", plan.name);
                label(ui, pos2(x, y + 44.), &text, 13., MINT);
                readout(ui, rect(x, y + 34., 480., 19.), "plan source", || {
                    text.clone()
                });
            } else {
                right(
                    ui,
                    pos2(r.right(), y + 72.),
                    format!(
                        "Study and Practice fit {MAX_ACTIONS} actions, including checks, folds and calls"
                    ),
                    13.,
                    MUTED,
                );
            }
            let pair = menus.streets[self.street].as_mut().unwrap();
            for (i, sizes) in pair.iter_mut().enumerate() {
                let area = rect(x + i as f32 * 372., y + 104., 356., 200.);
                let mut child =
                    ui.new_child(UiBuilder::new().max_rect(area).id_salt((self.street, i)));
                changed |= seat(&mut child, area, sizes, i, STREETS[self.street]);
            }
            label(ui, pos2(x, y + 338.), "Raise cap per street", 14., TEXT);
            for n in 0..=2 {
                if button(
                    ui,
                    rect(x + 166. + n as f32 * 48., y + 322., 42., 32.),
                    &n.to_string(),
                    (n == menus.cap).then_some(MINT),
                ) {
                    menus.cap = n;
                    changed = true;
                }
            }
            label(
                ui,
                pos2(x + 372., y + 338.),
                "Convert to all-in at",
                14.,
                TEXT,
            );
            for (i, n) in [95, 100].into_iter().enumerate() {
                if button(
                    ui,
                    rect(x + 562. + i as f32 * 86., y + 322., 80., 32.),
                    &format!("{n}%"),
                    (n == menus.threshold).then_some(MINT),
                ) {
                    menus.threshold = n;
                    changed = true;
                }
            }
            let guide = [
                (
                    "Bets",
                    "50 or 50% means half the pot. 9bb is fixed. Mix sizes with commas or leave a list blank.",
                ),
                (
                    "geo",
                    "Use on each remaining street to bet the same fraction of the pot and go all-in by the river.",
                ),
                (
                    "Raises",
                    "2.5 or 2.5x multiplies their total. 40% adds 40% of the pot after calling. 27bb sets your street total.",
                ),
                (
                    "Limits",
                    "Add shove offers an extra all-in. Even with it off, sizes near the stack can convert. Equal sizes merge.",
                ),
            ];
            for (i, (title, detail)) in guide.iter().enumerate() {
                let row = pos2(x, y + 376. + 18. * i as f32);
                heading(ui, row, title, 14., TEXT);
                label(ui, row + vec2(68., 0.), detail, 14., MUTED);
            }
        } else {
            heading(ui, pos2(x, y + 102.), "One menu for both seats", 20., TEXT);
            paragraph(
                ui,
                rect(x, y + 138., 540., 60.),
                "Enter one or two percentages for the starting street. Later streets use a half-pot bet. There are no raises. Bets reaching 95% of the stack become all-ins.",
                MUTED,
            );
            changed |= super::field(
                ui,
                rect(x, y + 230., 354., 38.),
                "Bet sizes (% of pot)",
                &mut self.draft.bets,
                false,
            );
            label(
                ui,
                pos2(x, y + 298.),
                "Applying simple sizes replaces the advanced menus.",
                14.,
                GOLD,
            );
        }
        ui.painter()
            .hline(r.x_range(), r.bottom() - 56., Stroke::new(1., LINE));
        if changed {
            self.preview = preview(&self.draft, self.first);
            self.plan_changes = self.changed();
        }
        if self.draft.menus.is_some() {
            if self.preview.is_ok() {
                self.line.entry(
                    ui,
                    rect(x + 144., y, 142., 32.),
                    &self.draft,
                    self.source.as_deref(),
                );
            }
            if link(
                ui,
                rect(x + 298., y, 151., 32.),
                "Betting plans",
                &mut self.returning,
            ) {
                self.plans = Some(Box::new(plans::Panel::open()));
            }
            if self.source.is_some() {
                let notice = if self.plan_changes {
                    "Apply resets the line, clears this result and ends live training."
                } else {
                    "Same rules. Apply keeps the current line and results."
                };
                right(ui, pos2(r.right(), y + 72.), notice, 13., GOLD);
                readout(
                    ui,
                    rect(x + 270., y + 57., 458., 30.),
                    "plan effect",
                    || notice.into(),
                );
            }
        }
    }
}

fn seat(ui: &mut Ui, r: Rect, sizes: &mut Sizes, i: usize, street: &str) -> bool {
    ui.painter().rect_filled(r, 12, rgb(29, 37, 51));
    let x = r.left() + 16.;
    let y = r.top();
    let w = r.width() - 32.;
    heading(
        ui,
        pos2(x, y + 30.),
        ["OOP  ·  Out of position", "IP  ·  In position"][i],
        16.,
        [GOLD, BLUE][i],
    );
    let who = format!("{street} {}", ["OOP", "IP"][i]);
    let shove = if sizes.allin {
        "Add shove on"
    } else {
        "Add shove off"
    };
    let toggle = button_response(
        ui,
        rect(r.right() - 144., y + 15., 128., 30.),
        shove,
        sizes.allin.then_some(MINT),
    );
    toggle.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("{who} {shove}")));
    let mut changed = toggle.clicked();
    if changed {
        sizes.allin = !sizes.allin;
    }
    for (dy, name, value) in [
        (78., "Bets   ·   50, 9bb, geo", &mut sizes.bets),
        (148., "Raises   ·   2.5x, 40%, 27bb", &mut sizes.raises),
    ] {
        changed |= super::field(ui, rect(x, y + dy, w, 36.), name, value, false);
        if value.len() <= fields::INLINE_BYTES {
            ui.ctx()
                .accesskit_node_builder(ui.make_persistent_id(name), |node| {
                    node.set_label(format!("{who} {name}"));
                });
        }
    }
    changed
}

fn link(ui: &mut Ui, r: Rect, name: &str, focus: &mut bool) -> bool {
    if std::mem::take(focus) {
        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(name)));
    }
    button(ui, r, name, None)
        && !ui.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    Event::Key {
                        key: Key::Enter | Key::Space,
                        repeat: true,
                        pressed: true,
                        ..
                    }
                )
            })
        })
}
