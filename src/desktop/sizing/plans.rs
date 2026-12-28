//! Saved plans own absolute streets. Only a projected copy enters the draft.
use super::*;
use crate::desktop::store::plans::{Book, CAPACITY, NAME_LIMIT};

const GUIDE: &str =
    "Use plan fills the draft. Review the amounts with Preview line. Only Apply changes Study.";

pub(super) struct Panel {
    book: Result<Book, String>,
    selected: usize,
    name: String,
    deleting: bool,
    feedback: Result<String, String>,
    focus: bool,
}

pub(super) fn validate(draft: &Setup) -> Result<Tree, String> {
    let tree = draft.study_tree()?;
    if draft.limits.storage == crate::desktop::model::Storage::F32 {
        wsolver::postflop::Layout::new(tree.spot().clone())?;
    }
    Ok(tree)
}

impl Panel {
    pub(super) fn open() -> Self {
        Self {
            book: Book::load(),
            selected: 0,
            name: String::new(),
            deleting: false,
            feedback: Ok(String::new()),
            focus: true,
        }
    }
}

impl Editor {
    pub(super) fn changed(&self) -> bool {
        let old = &self.original;
        if self.source.is_some()
            && let Some(menu) = &self.draft.menus
        {
            let before = match &old.menus {
                Some(m) => m.plan_rules(),
                None => old.validate().and_then(|_| {
                    let mut simple = Menus::new(self.first, &old.bets);
                    simple.cap = 0;
                    simple.plan_rules()
                }),
            };
            if let (Ok(a), Ok(b)) = (before, menu.plan_rules()) {
                return a != b;
            }
        }
        self.draft.menus != old.menus || self.draft.bets != old.bets
    }

    pub(super) fn browse(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let panel = self.plans.as_mut().unwrap();
        let x = r.left();
        let y = r.top();
        heading(ui, pos2(x, y + 16.), "Betting plans", 23., TEXT);
        if button(
            ui,
            rect(r.right() - 144., y, 144., 32.),
            "Back to sizes",
            None,
        ) {
            return true;
        }
        let note = |ui: &Ui, dy: f32, text: &str, col| {
            let area = rect(x, y + dy, r.width(), 42.);
            paragraph(ui, area, text, col);
            readout(ui, area, ("plan note", dy as i32), || text.into());
        };
        let book = match &mut panel.book {
            Ok(book) => book,
            Err(e) => {
                note(ui, 60., e, CORAL);
                return false;
            }
        };
        note(
            ui,
            44.,
            "Save only bet sizes, raises and all-in rules for each seat and street on this Mac.",
            MUTED,
        );
        let field = "Plan name";
        let id = ui.make_persistent_id(field);
        if std::mem::take(&mut panel.focus) {
            ui.memory_mut(|m| m.request_focus(id));
        }
        label(ui, pos2(x, y + 95.), field, 14., TEXT);
        fields::input(
            ui,
            rect(x + 94., y + 77., 300., 36.),
            field,
            &mut panel.name,
            false,
        );
        ui.ctx().accesskit_node_builder(id, |n| {
            n.set_label(format!("Plan name, up to {NAME_LIMIT} characters"))
        });
        if !panel.deleting
            && button(
                ui,
                rect(x + 406., y + 77., 135., 36.),
                "Save plan",
                Some(MINT),
            )
        {
            panel.feedback = (|| {
                if let Some(plan) = &self.source {
                    plan.check()?;
                }
                validate(&self.draft)?;
                book.save(&panel.name, self.draft.menus.as_ref().unwrap())?;
                panel.selected = 0;
                panel.name.clear();
                Ok("Saved on this Mac. The spot is unchanged.".into())
            })();
        }
        right(
            ui,
            pos2(r.right(), y + 95.),
            format!("{} of {CAPACITY} saved", book.entries().len()),
            14.,
            MUTED,
        );
        ui.painter()
            .hline(r.x_range(), y + 132., Stroke::new(1., LINE));
        let mut can_use = false;
        if book.entries().is_empty() {
            heading(ui, pos2(x, y + 183.), "Save your first plan", 18., TEXT);
            note(
                ui,
                210.,
                &format!(
                    "Choose a name up to {NAME_LIMIT} characters long. The plan starts on the {}.",
                    STREETS[self.first]
                ),
                MUTED,
            );
        } else {
            if !panel.deleting
                && choices(
                    ui,
                    rect(x, y + 148., 228., 286.),
                    book.entries(),
                    &mut panel.selected,
                )
            {
                panel.feedback = Ok(String::new());
            }
            let selected = &book.entries()[panel.selected];
            if panel.deleting {
                let prompt = format!("Delete “{}” from this Mac?", selected.name);
                heading(ui, pos2(x, y + 180.), &prompt, 19., TEXT);
                readout(
                    ui,
                    rect(x, y + 162., r.width(), 36.),
                    "confirm delete",
                    || prompt.clone(),
                );
                note(
                    ui,
                    207.,
                    "This removes the saved plan. Saved spots and results stay in place.",
                    MUTED,
                );
                if button(ui, rect(x, y + 264., 140., 36.), "Keep plan", None) {
                    panel.deleting = false;
                }
                if button(
                    ui,
                    rect(x + 152., y + 264., 158., 36.),
                    "Delete plan",
                    Some(CORAL),
                ) {
                    let plan = selected.clone();
                    panel.feedback = book.delete(&plan).map(|()| {
                        panel.selected = 0;
                        "Deleted the saved plan.".into()
                    });
                    panel.deleting = false;
                }
            } else {
                let info = r.with_min_x(x + 250.).with_min_y(y + 146.);
                can_use = details(
                    ui,
                    info,
                    selected,
                    self.draft.menus.as_ref().unwrap(),
                    self.first,
                );
                if button(ui, rect(x + 250., y + 396., 124., 36.), "Delete…", None) {
                    panel.deleting = true;
                    panel.feedback = Ok(String::new());
                }
                if can_use
                    && button(
                        ui,
                        rect(r.right() - 151., y + 396., 151., 36.),
                        "Use plan",
                        Some(MINT),
                    )
                {
                    let result = (|| {
                        selected.check()?;
                        let mut next = self.draft.clone();
                        let mut menus = selected.menus.clone();
                        menus.streets[..self.first].fill(None);
                        next.menus = Some(Box::new(menus));
                        let prices = openings(&validate(&next)?, self.first)?;
                        Ok((next, prices))
                    })();
                    match result {
                        Ok((draft, prices)) => {
                            self.draft = draft;
                            self.preview = Ok(prices);
                            self.source = Some(Box::new(selected.clone()));
                            self.plan_changes = self.changed();
                            self.street = self.first;
                            self.line = line::Preview::default();
                            return true;
                        }
                        Err(e) => panel.feedback = Err(e),
                    }
                }
            }
        }
        match &panel.feedback {
            Ok(s) if s.is_empty() && can_use => note(ui, 454., GUIDE, MUTED),
            Ok(s) => note(ui, 454., s, MUTED),
            Err(s) => note(ui, 454., s, CORAL),
        }
        false
    }
}

fn choices(ui: &mut Ui, side: Rect, entries: &[Plan], selected: &mut usize) -> bool {
    let mut clicked = false;
    let mut list = ui.new_child(UiBuilder::new().max_rect(side).id_salt("plans"));
    ScrollArea::vertical().show(&mut list, |ui| {
        for (i, p) in entries.iter().enumerate() {
            let (_, row) = ui.allocate_space(vec2(212., 36.));
            let choice = keyed_button(
                ui,
                row.shrink(2.),
                &p.name,
                (*selected == i).then_some(MINT),
                &p.name,
            );
            choice
                .widget_info(|| WidgetInfo::selected(Role::Button, true, *selected == i, &p.name));
            if choice.gained_focus() {
                choice.scroll_to_me(None);
            }
            if choice.clicked() {
                *selected = i;
                clicked = true;
            }
        }
    });
    clicked
}

fn details(ui: &Ui, r: Rect, plan: &Plan, draft: &Menus, first: usize) -> bool {
    let menu = &plan.menus;
    let x = r.left();
    let y = r.top();
    heading(ui, pos2(x, y + 14.), &plan.name, 18., TEXT);
    let compare = |old: u32, new: u32, unit: &str| {
        if old == new {
            format!("{new}{unit}")
        } else {
            format!("{old}{unit} to {new}{unit}")
        }
    };
    let changes = format!(
        "Raise cap {}    ·    Convert to all-in at {}",
        compare(draft.cap, menu.cap, ""),
        compare(draft.threshold.into(), menu.threshold.into(), "%")
    );
    label(ui, pos2(x, y + 43.), &changes, 14., MINT);
    readout(ui, rect(x, y, r.width(), 54.), "selected plan", || {
        format!("{}. {changes}", plan.name)
    });
    let mut usable = true;
    for (i, street) in menu.streets.iter().enumerate() {
        let top = y + 62. + i as f32 * 58.;
        let (detail, color) = if i < first {
            (
                if street.is_some() {
                    "Earlier street · skipped"
                } else {
                    "Not saved · not needed"
                }
                .into(),
                MUTED,
            )
        } else if let Some(pair) = street {
            let detail = if pair.iter().all(|seat| {
                !seat.allin && seat.bets.trim().is_empty() && seat.raises.trim().is_empty()
            }) {
                "Check through".into()
            } else {
                let [oop, ip] = pair.each_ref().map(summary);
                format!("OOP   {oop}\nIP        {ip}")
            };
            (
                detail,
                if draft.streets[i] == *street {
                    TEXT
                } else {
                    GOLD
                },
            )
        } else {
            usable = false;
            (
                "Missing rules · choose a plan that starts earlier".into(),
                CORAL,
            )
        };
        heading(ui, pos2(x, top + 8.), STREETS[i], 14., color);
        if color == GOLD {
            label(ui, pos2(x, top + 28.), "Changed", 12., GOLD);
        }
        paragraph(ui, rect(x + 65., top, r.width() - 65., 49.), &detail, color);
        readout(ui, rect(x, top, r.width(), 49.), ("rules", i), || {
            format!(
                "{} {}{detail}",
                STREETS[i],
                if color == GOLD { "changed. " } else { "" }
            )
        });
    }
    usable
}

fn summary(s: &Sizes) -> String {
    let list = |text: &str, unit: &str| {
        if text.trim().is_empty() {
            return "—".into();
        }
        let sizes = text
            .split(',')
            .map(str::trim)
            .map(|size| {
                if size.ends_with(|c: char| c.is_ascii_digit()) {
                    format!("{size}{unit}")
                } else {
                    size.into()
                }
            })
            .collect::<Vec<_>>();
        let joined = sizes.join(", ");
        if joined.len() > 14 {
            format!("{} sizes", sizes.len())
        } else {
            joined
        }
    };
    if !s.allin && s.bets.trim().is_empty() && s.raises.trim().is_empty() {
        return "No bets or raises".into();
    }
    format!(
        "Bet {}    Raise {}{}",
        list(&s.bets, "%"),
        list(&s.raises, "x"),
        if s.allin { "    + shove" } else { "" }
    )
}
