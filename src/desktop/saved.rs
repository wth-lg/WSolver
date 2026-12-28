use super::{
    fields::{self, INLINE_BYTES},
    model::{Setup, Study},
    paint::*,
    solutions,
    store::{self, Saved},
};
use chop_solver::cards::{Card, card_name, parse_board};
use eframe::egui::*;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Shelf {
    spots: Vec<Row>,
    query: String,
    problem: Option<String>,
    dialog: Option<Dialog>,
    saved: Option<Instant>,
    saving: Option<solutions::Job<()>>,
}

// Cache the bounded preview once per refresh, including for padded legacy
// boards. Keep the full saved setup out of text layout and search.
struct Row {
    spot: Saved,
    board: String,
    cards: Vec<Card>,
    amounts: String,
    oversized: bool,
}

impl Row {
    fn new(spot: Saved) -> Self {
        let s = &spot.setup;
        let cards = parse_board(&s.board).unwrap_or_default();
        let board = if s.board.len() > INLINE_BYTES {
            cards
                .iter()
                .copied()
                .map(card_name)
                .collect::<Vec<_>>()
                .join(" ")
        } else {
            s.board.clone()
        };
        let oversized = s.check_size().is_err();
        let amounts = if oversized {
            "Over 1 MiB · Shorten in Study".into()
        } else if s.pot.len() + s.stack.len() > 128 {
            "Open to see pot and stack".into()
        } else {
            format!("{} bb pot   ·   {} bb stack", s.pot.trim(), s.stack.trim())
        };
        Self {
            spot,
            cards,
            board: board.to_lowercase(),
            amounts,
            oversized,
        }
    }
}

enum Action {
    Save {
        name: String,
        focus: bool,
        include: bool,
    },
    Delete(Box<Saved>),
}

struct Dialog {
    action: Action,
    error: Option<String>,
}

impl Shelf {
    pub fn refresh(&mut self) {
        self.saved = None;
        self.problem = None;
        self.spots = store::load()
            .unwrap_or_else(|error| {
                self.problem = Some(error);
                Vec::new()
            })
            .into_iter()
            .map(Row::new)
            .collect();
    }

    pub fn save_button(&mut self, ui: &Ui, r: Rect, reopened: bool) {
        if button(ui, r, "Save spot", Some(MINT)) {
            self.saved = None;
            self.dialog = Some(Dialog {
                action: Action::Save {
                    name: String::new(),
                    focus: true,
                    include: false,
                },
                error: None,
            });
        }
        if let Some(time) = self.saved {
            let remaining = Duration::from_secs(2).saturating_sub(time.elapsed());
            if !remaining.is_zero() {
                right(ui, r.left_center() - vec2(12., 0.), "Saved", 14., MINT);
                ui.ctx().request_repaint_after(remaining);
                return;
            }
        }
        if reopened {
            right(ui, r.left_center() - vec2(9., 0.), "Reopened", 13., MINT);
        }
    }

    pub fn dialog(&mut self, ctx: &Context, setup: &Setup, study: Option<&Study>) {
        let Some(draft) = &mut self.dialog else {
            return;
        };
        if let Some(job) = &self.saving
            && let Some(result) = job.poll(ctx)
        {
            self.saving = None;
            match result {
                Ok(()) => {
                    self.saved = Some(Instant::now());
                    self.dialog = None;
                    return;
                }
                Err(message) => draft.error = Some(message),
            }
        }
        let modal = Modal::new(Id::unique("saved spot"))
            .frame(
                Frame::new()
                    .inner_margin(24)
                    .corner_radius(16)
                    .fill(PANEL)
                    .stroke(Stroke::new(1., LINE)),
            )
            .backdrop_color(Color32::from_black_alpha(185))
            .show(ctx, |ui| {
                let extra = if matches!(draft.action, Action::Save { .. }) {
                    92.
                } else {
                    0.
                };
                let height = extra + if draft.error.is_some() { 246. } else { 186. };
                if self.saving.is_some() {
                    let (_, r) = ui.allocate_space(vec2(422., 64.));
                    heading(
                        ui,
                        r.left_top() + vec2(0., 28.),
                        "Saving solution on this Mac…",
                        19.,
                        MINT,
                    );
                    return false;
                }
                let (_, r) = ui.allocate_space(vec2(422., height));
                let x = r.left();
                let y = r.top();
                let mut enter = false;
                let (action, accent) = match &mut draft.action {
                    Action::Save {
                        name,
                        focus,
                        include,
                    } => {
                        heading(ui, pos2(x, y + 12.), "Save to Library", 23., TEXT);
                        label(
                            ui,
                            pos2(x, y + 48.),
                            "Spot name  ·  Up to 64 characters",
                            15.,
                            MUTED,
                        );
                        let id = ui.make_persistent_id("Spot name");
                        enter = ui.memory(|m| m.has_focus(id))
                            && ui.input(|i| i.key_pressed(Key::Enter));
                        let field = rect(x, y + 81., r.width(), 40.);
                        if fields::input(ui, field, "Spot name", name, false) {
                            draft.error = None;
                        }
                        if std::mem::take(focus) {
                            ui.memory_mut(|m| m.request_focus(id));
                        }
                        let area = rect(x, y + 132., r.width(), 32.);
                        let (action, changed) = solution_option(ui, area, include, study);
                        if changed {
                            draft.error = None;
                        }
                        (action, MINT)
                    }
                    Action::Delete(spot) => {
                        heading(ui, pos2(x, y + 12.), "Delete saved spot?", 23., TEXT);
                        paragraph(
                            ui,
                            rect(x, y + 48., r.width(), 64.),
                            format!(
                                "“{}” will be removed from this Mac. This cannot be undone.",
                                spot.name
                            ),
                            TEXT,
                        );
                        ("Delete spot", CORAL)
                    }
                };
                if let Some(message) = &draft.error {
                    paragraph(
                        ui,
                        rect(x, y + 134. + extra, r.width(), 60.),
                        message,
                        CORAL,
                    );
                }
                if button(
                    ui,
                    rect(r.right() - 238., r.bottom() - 40., 104., 40.),
                    "Cancel",
                    None,
                ) {
                    return true;
                }
                if button(
                    ui,
                    rect(r.right() - 120., r.bottom() - 40., 120., 40.),
                    action,
                    Some(accent),
                ) || enter
                {
                    let result = match &draft.action {
                        Action::Save { name, .. } if name.chars().nth(64).is_some() => {
                            Err("Name too long. Shorten it to 64 characters or fewer.".into())
                        }
                        Action::Save { name, include, .. } => {
                            let saved = Saved {
                                name: name.trim().into(),
                                setup: setup.clone(),
                            };
                            if *include {
                                let Some(study) = study else { return false };
                                self.saving =
                                    Some(solutions::save(ctx, saved, study.solved.clone()));
                                ctx.request_repaint();
                                return false;
                            }
                            store::save(saved)
                        }
                        Action::Delete(spot) => store::delete(spot),
                    };
                    match result {
                        Ok(spots) => {
                            self.spots = spots.into_iter().map(Row::new).collect();
                            self.problem = None;
                            if matches!(draft.action, Action::Save { .. }) {
                                self.saved = Some(Instant::now());
                                self.query.clear();
                            }
                            return true;
                        }
                        Err(message) => draft.error = Some(message),
                    }
                }
                false
            });
        if self.saving.is_none()
            && (modal.inner || modal.should_close() || ctx.input(|i| i.key_pressed(Key::Escape)))
        {
            self.dialog = None;
        }
    }

    pub fn list(&mut self, ui: &mut Ui, r: Rect, busy: bool) -> Option<Setup> {
        panel(ui, r);
        let body = r.shrink(18.);
        let x = body.left();
        let y = body.top();
        heading(ui, pos2(x, y + 14.), "Saved spots", 21., TEXT);
        if editor_link(ui, pos2(body.right(), y + 14.), "Refresh", "saved spots") {
            self.refresh();
        }
        if let Some(message) = &self.problem {
            heading(ui, pos2(x, y + 84.), "Library unavailable", 18., CORAL);
            paragraph(
                ui,
                body.with_min_y(y + 112.),
                format!(
                    "{message}\n\nYour file is unchanged. Check spots.json in ~/Library/Application Support/WSolver and choose Refresh.\n\nYou can still open guided spots."
                ),
                MUTED,
            );
            return None;
        }
        if self.spots.is_empty() {
            empty(ui, body.center());
            return None;
        }
        entry(
            ui,
            rect(x, y + 50., body.width(), 37.),
            "Search by name or board",
            &mut self.query,
        );
        let list = body.with_min_y(y + 105.);
        let mut child = ui.new_child(UiBuilder::new().id_salt("saved list").max_rect(list));
        child.shrink_clip_rect(list);
        let query = self.query.trim().to_lowercase();
        let mut open = None;
        ScrollArea::vertical().show(&mut child, |ui| {
            let mut matches = 0;
            for preview in &self.spots {
                let spot = &preview.spot;
                if !query.is_empty()
                    && !spot.name.to_lowercase().contains(&query)
                    && !preview.board.contains(&query)
                {
                    continue;
                }
                matches += 1;
                ui.push_id(&spot.name, |ui| {
                    let (_, row) = ui.allocate_space(vec2(list.width() - 12., 118.));
                    let x = row.left();
                    let y = row.top();
                    row_label(
                        ui,
                        rect(x, y, row.width(), 24.),
                        RichText::new(&spot.name).font(bold(17.)).color(TEXT),
                    );
                    for (i, c) in preview.cards.iter().enumerate() {
                        card(ui, rect(x + i as f32 * 33., y + 31., 28., 40.), *c);
                    }
                    row_label(
                        ui,
                        rect(x, y + 80., row.width() - 94., 20.),
                        RichText::new(&preview.amounts)
                            .size(13.)
                            .color(if preview.oversized { GOLD } else { MUTED }),
                    );
                    let action = if preview.oversized {
                        "Edit copy"
                    } else {
                        "Open"
                    };
                    if !busy && button(ui, rect(row.right() - 88., y + 25., 88., 32.), action, None)
                    {
                        open = Some(spot.setup.clone());
                    }
                    let delete = rect(row.right() - 88., y + 62., 88., 28.);
                    let b = hit(ui, delete, "delete");
                    ui.painter().text(
                        delete.center(),
                        Align2::CENTER_CENTER,
                        "Delete",
                        FontId::proportional(14.),
                        if b.hovered() || b.has_focus() {
                            CORAL
                        } else {
                            MUTED
                        },
                    );
                    if b.clicked() {
                        self.saved = None;
                        self.dialog = Some(Dialog {
                            action: Action::Delete(Box::new(spot.clone())),
                            error: None,
                        });
                    }
                    ui.painter()
                        .hline(row.x_range(), row.bottom() - 10., Stroke::new(1., LINE));
                });
            }
            if matches == 0 {
                label(
                    ui,
                    list.left_top() + vec2(0., 18.),
                    "No spots match your search.",
                    15.,
                    MUTED,
                );
            }
        });
        open
    }
}

fn solution_option(
    ui: &mut Ui,
    area: Rect,
    include: &mut bool,
    study: Option<&Study>,
) -> (&'static str, bool) {
    let detail = Rect::from_min_size(area.left_bottom() + vec2(0., 4.), vec2(area.width(), 46.));
    #[cfg(target_os = "macos")]
    if study.is_some_and(|s| s.wide) {
        let title = "Save only the setup. Results stay in this session.";
        let note = "Reopen it from Saved spots in Library. In Solve settings, choose Estimate to see if you can approve another wide solve.";
        heading(ui, area.left_center(), title, 15., TEXT);
        paragraph(ui, detail, note, MUTED);
        readout(ui, area.union(detail), "wide save", || {
            format!("{title} {note}")
        });
        return ("Save setup", std::mem::take(include));
    }
    let mut changed = false;
    if let Some(study) = study {
        let mut row = ui.new_child(
            UiBuilder::new()
                .max_rect(area)
                .layout(Layout::left_to_right(Align::Center)),
        );
        row.spacing_mut().icon_width = 19.;
        row.visuals_mut().widgets.inactive.fg_stroke = Stroke::new(2., MINT);
        let title = RichText::new("Include solved results")
            .font(bold(15.))
            .color(TEXT);
        changed = row.checkbox(include, title).changed();
        let (status, color) = if study.stopped == wsolver::Stop::Target {
            ("Target met", MINT)
        } else {
            ("Provisional", GOLD)
        };
        right(ui, area.right_center(), status, 14., color);
    } else {
        *include = false;
        label(
            ui,
            area.left_center(),
            "Solve this spot to include results.",
            15.,
            MUTED,
        );
    }
    let note = match study {
        Some(s) if *include && s.stopped != wsolver::Stop::Target => {
            "This solve missed its target. Save the provisional strategy on this Mac and reopen it as is."
        }
        Some(_) if *include => {
            "Store the setup and strategy in Saved solutions on this Mac. Reopen here without solving again."
        }
        _ => "Save the setup in Saved spots. Opening it runs a new solve.",
    };
    paragraph(ui, detail, note, MUTED);
    (if *include { "Save solution" } else { "Save" }, changed)
}

pub(super) fn row_label(ui: &mut Ui, r: Rect, text: RichText) {
    ui.new_child(
        UiBuilder::new()
            .max_rect(r)
            .layout(Layout::left_to_right(Align::Center)),
    )
    .add(Label::new(text).truncate());
}

fn entry(ui: &mut Ui, r: Rect, hint: &str, value: &mut String) -> Response {
    ui.painter().rect_filled(r, 8, WELL);
    let field = ui.put(
        r.shrink2(vec2(10., 4.)),
        TextEdit::singleline(value)
            .id(ui.make_persistent_id(hint))
            .frame(Frame::NONE)
            .margin(0)
            .font(FontId::proportional(15.))
            .hint_text(hint)
            .char_limit(64)
            .desired_width(r.width() - 20.)
            .align(Align2::LEFT_CENTER),
    );
    outline(
        ui,
        r,
        8,
        if field.has_focus() {
            MINT
        } else if field.hovered() {
            MUTED
        } else {
            LINE
        },
    );
    field
}

fn empty(ui: &Ui, center: Pos2) {
    let p = ui.painter();
    let at = |x, y| center + vec2(x, y);
    for (i, col) in [rgb(34, 54, 69), rgb(43, 86, 93), rgb(39, 124, 118)]
        .into_iter()
        .enumerate()
    {
        let c = at((i as f32 - 1.) * 16., -55. - 9. * i as f32);
        let r = Rect::from_center_size(c, vec2(60., 77.));
        p.rect_filled(r, 9, col);
        outline(ui, r, 9, col.lerp_to_gamma(MINT, 0.46));
    }
    p.add(Shape::line(
        vec![
            at(4., -89.),
            at(28., -89.),
            at(28., -56.),
            at(16., -64.),
            at(4., -56.),
            at(4., -89.),
        ],
        Stroke::new(2.5, TEXT),
    ));
    p.text(
        at(0., 11.),
        Align2::CENTER_CENTER,
        "Keep a spot for later",
        bold(18.),
        TEXT,
    );
    for (i, line) in [
        "Choose Save spot in Study.",
        "Your board, ranges and settings",
        "stay on this Mac.",
    ]
    .into_iter()
    .enumerate()
    {
        p.text(
            at(0., 45. + i as f32 * 20.),
            Align2::CENTER_CENTER,
            line,
            FontId::proportional(15.),
            MUTED,
        );
    }
}
