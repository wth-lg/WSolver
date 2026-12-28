//! A single-decision preview. Opening or inspecting a pair never changes the editors.
mod disk;

use super::*;
pub(super) use disk::{Library, Pair};
use history::review::Position;

pub(super) struct Chooser {
    library: Result<Library, &'static str>,
    selected: Option<usize>,
    name: String,
    deleting: bool,
    check: Result<(), String>,
    message: Option<(&'static str, Color32)>,
}

pub(super) enum Choice {
    Stay,
    Close,
    Apply([String; 2]),
}

fn check(d: &Decision, street: Street, oop: &str, ip: &str) -> Result<(), String> {
    if street != d.street {
        return Err(format!(
            "This pair starts on the {street:?}. Choose a {:?} pair instead.",
            d.street
        ));
    }
    if [oop, ip]
        .iter()
        .any(|s| s.trim().is_empty() || s.len() > disk::SIDE || s.contains(char::is_control))
    {
        return Err("Enter both ranges on one line each, up to 16 KiB per player.".into());
    }
    history::analysis::check_pair(d, oop, ip).map_err(|msg| {
        if msg.len() > 110 {
            return "Check the range syntax and weights in Review.".into();
        }
        msg.replace("oop_range", "OOP")
            .replace("ip_range", "IP")
            .replace("include ", "Include ")
            .replace(
                "opponent range has no legal deal",
                "Opponent range has no legal deal",
            )
    })
}

impl Chooser {
    pub fn new(d: &Decision, ranges: &[String; 2]) -> Self {
        Self {
            library: Library::load(),
            selected: None,
            name: String::new(),
            deleting: false,
            check: check(d, d.street, &ranges[0], &ranges[1]),
            message: None,
        }
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        d: &Decision,
        ranges: &[String; 2],
        queued: bool,
    ) -> Choice {
        let confirming = self.deleting;
        let modal = Modal::new(Id::unique("review ranges"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(16))
            .backdrop_color(Color32::from_black_alpha(200))
            .show(ctx, |ui| self.draw(ui, d, ranges, queued));
        if modal.should_close() {
            if !confirming {
                return Choice::Close;
            }
            self.deleting = false;
        }
        if confirming != self.deleting {
            ctx.request_discard("Range deletion confirmation");
        }
        match modal.inner {
            Ok(action) => action,
            Err(e) => {
                self.deleting = false;
                self.message = Some((e, CORAL));
                ctx.request_repaint();
                Choice::Stay
            }
        }
    }

    fn draw(
        &mut self,
        ui: &mut Ui,
        d: &Decision,
        ranges: &[String; 2],
        queued: bool,
    ) -> Result<Choice, &'static str> {
        let (_, r) = ui.allocate_space(vec2(804., 510.));
        let at = |x, y| r.min + vec2(x, y);
        let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
        heading(ui, at(0., 16.), "Saved ranges", 24., TEXT);
        label(
            ui,
            at(0., 52.),
            "Street-start assumptions  ·  Only the name, street and ranges are saved on this Mac.",
            14.,
            MUTED,
        );
        if button(ui, area(716., 0., 88., 34.), "Close", None) {
            return Ok(Choice::Close);
        }
        if !self.deleting && button(ui, area(616., 0., 90., 34.), "Reload", None) {
            self.library = Ok(Library::load()?);
            self.selected = None;
            self.check = check(d, d.street, &ranges[0], &ranges[1]);
            self.message = None;
        }
        let library = match &mut self.library {
            Ok(l) => l,
            Err(e) => {
                paragraph(
                    ui,
                    area(0., 100., 800., 70.),
                    self.message.map_or(*e, |m| m.0),
                    CORAL,
                );
                return Ok(Choice::Stay);
            }
        };

        let pick = list(ui, r.min, &library.rows, self.selected, !self.deleting);
        if pick != self.selected {
            self.selected = pick;
            self.message = None;
            self.check = match pick {
                Some(i) => {
                    let p = &library.rows[i];
                    check(d, p.street, &p.oop, &p.ip)
                }
                None => check(d, d.street, &ranges[0], &ranges[1]),
            };
            ui.ctx().request_discard("Preview range pair");
        }

        let x = 260.;
        preview(ui, at(x, 0.), d, pick.map(|i| &library.rows[i]), ranges);
        let (status, color) = match &self.check {
            Ok(()) => (
                "Your hand is in range. At least one opponent hand fits this board.",
                MINT,
            ),
            Err(reason) => (reason.as_str(), GOLD),
        };
        paragraph(ui, area(x, 371., 544., 45.), status, color);
        let valid = self.check.is_ok();
        let mut help = if queued {
            "Changes clear grades. Choose Update queue to replace the queued ranges."
        } else {
            "Applying replaces both fields. Grade decision runs separately."
        };
        if let Some(i) = pick {
            if self.deleting {
                heading(ui, at(x, 441.), "Delete this saved pair?", 17., TEXT);
                help = "The ranges in Review and Session will stay unchanged.";
                if button(ui, area(542., 419., 110., 42.), "Cancel", None) {
                    self.deleting = false;
                }
                if button(ui, area(664., 419., 140., 42.), "Delete pair", Some(CORAL))
                    && !repeating(ui)
                {
                    let mut rows = library.rows.clone();
                    rows.remove(i);
                    library.save(rows)?;
                    self.selected = None;
                    self.check = check(d, d.street, &ranges[0], &ranges[1]);
                    self.deleting = false;
                    self.message = Some(("Deleted the saved pair.", MINT));
                }
            } else {
                if !valid {
                    help = "Choose another pair or edit your ranges in Review.";
                }
                if button(ui, area(x, 419., 106., 42.), "Delete…", None) && !repeating(ui) {
                    self.deleting = true;
                    self.message = None;
                }
                if valid
                    && button(ui, area(644., 419., 160., 42.), "Apply pair", Some(MINT))
                    && !repeating(ui)
                {
                    library.current()?;
                    let pair = &library.rows[i];
                    return Ok(Choice::Apply([pair.oop.clone(), pair.ip.clone()]));
                }
            }
        } else if !valid {
            help = "Return to Review to edit the current ranges, or inspect a saved pair.";
        } else {
            help =
                "Choose a unique name of up to 24 characters. Stored locally without encryption.";
            let response = ui.put(
                area(x, 419., 374., 42.),
                TextEdit::singleline(&mut self.name)
                    .id(Id::unique("review pair name"))
                    .hint_text("Name this pair")
                    .font(FontId::proportional(16.))
                    .char_limit(25)
                    .margin(10),
            );
            if response.changed() {
                self.message = None;
            }
            if button(ui, area(646., 419., 158., 42.), "Save pair", Some(MINT)) && !repeating(ui) {
                let mut rows = library.rows.clone();
                rows.insert(
                    0,
                    Pair {
                        name: self.name.clone(),
                        street: d.street,
                        oop: ranges[0].clone(),
                        ip: ranges[1].clone(),
                    },
                );
                library.save(rows)?;
                self.selected = Some(0);
                self.name.clear();
                self.message = Some((
                    "Saved on this Mac. The ranges in Review are unchanged.",
                    MINT,
                ));
                ui.ctx().request_discard("Show saved pair");
            }
        }
        let (msg, color) = self.message.unwrap_or((help, MUTED));
        paragraph(ui, area(x, 474., 544., 36.), msg, color);
        Ok(Choice::Stay)
    }
}

pub(super) fn list(
    ui: &mut Ui,
    p: Pos2,
    rows: &[Pair],
    mut pick: Option<usize>,
    enabled: bool,
) -> Option<usize> {
    let at = |x, y| p + vec2(x, y);
    let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
    ui.add_enabled_ui(enabled, |ui| {
        if button(
            ui,
            area(0., 82., 226., 40.),
            "Current ranges",
            pick.is_none().then_some(MINT),
        ) {
            pick = None;
        }
        label(
            ui,
            at(0., 150.),
            format!("Saved pairs   {} / {}", rows.len(), disk::LIMIT),
            14.,
            MUTED,
        );
        if rows.is_empty() {
            paragraph(
                ui,
                area(0., 180., 210., 120.),
                "Name the ranges from Review to use them again on the same street.",
                MUTED,
            );
        }
        let list = area(0., 172., 234., 338.);
        let mut child = ui.new_child(UiBuilder::new().max_rect(list).id_salt("saved range list"));
        child.shrink_clip_rect(list);
        ScrollArea::vertical().show(&mut child, |ui| {
            for (i, pair) in rows.iter().enumerate() {
                let (_, row) = ui.allocate_space(vec2(218., 56.));
                let resp = hit(ui, row, ("range pair", i));
                resp.widget_info(|| {
                    WidgetInfo::selected(Role::Button, enabled, pick == Some(i), &pair.name)
                });
                if resp.clicked() {
                    pick = Some(i);
                }
                if resp.gained_focus() {
                    resp.scroll_to_me(None);
                }
                let active = pick == Some(i);
                ui.painter()
                    .rect_filled(row, 8, if active { rgb(25, 60, 62) } else { WELL });
                if resp.hovered() || resp.has_focus() {
                    outline(ui, row, 8, MUTED);
                }
                fit(
                    ui,
                    row.shrink2(vec2(12., 6.)).with_max_y(row.top() + 29.),
                    &pair.name,
                    15.,
                    if active { MINT } else { TEXT },
                );
                label(
                    ui,
                    row.left_top() + vec2(12., 40.),
                    format!("{:?}", pair.street),
                    13.,
                    MUTED,
                );
            }
        });
    });

    pick
}

fn preview(ui: &mut Ui, p: Pos2, d: &Decision, pair: Option<&Pair>, ranges: &[String; 2]) {
    let at = |x, y| p + vec2(x, y);
    let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
    let (name, street, oop, ip) = match pair {
        Some(p) => (p.name.as_str(), p.street, &p.oop, &p.ip),
        None => ("Ranges from Review", d.street, &ranges[0], &ranges[1]),
    };

    fit(ui, area(0., 79., 420., 30.), name, 20., TEXT);
    right(ui, at(544., 94.), format!("{street:?} pair"), 15., GOLD);
    let role = if d.hero == Position::Oop { "OOP" } else { "IP" };
    label(
        ui,
        at(0., 146.),
        format!("{:?} board", d.street),
        14.,
        MUTED,
    );
    for (i, c) in d.board.iter().enumerate() {
        card(
            ui,
            area(92. + i as f32 * 35., 125., 31., 42.),
            parse_card(c).unwrap(),
        );
    }
    right(ui, at(461., 146.), format!("You · {role}"), 14., MINT);
    for (i, c) in d.hero_cards.iter().enumerate() {
        card(
            ui,
            area(478. + i as f32 * 35., 125., 31., 42.),
            parse_card(c).unwrap(),
        );
    }
    range_text(ui, p, name, oop, ip);
}

pub(super) fn range_text(ui: &mut Ui, p: Pos2, name: &str, oop: &str, ip: &str) {
    let at = |x, y| p + vec2(x, y);
    let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
    for (i, (title, text)) in [("OOP · acts first", oop), ("IP · acts second", ip)]
        .into_iter()
        .enumerate()
    {
        let y = 195. + i as f32 * 91.;
        heading(ui, at(0., y), title, 14., TEXT);
        let field = area(0., y + 15., 544., 56.);
        ui.painter().rect_filled(field, 7, WELL);
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(("preview", name, i))
                .max_rect(field.shrink(8.)),
        );
        child.shrink_clip_rect(field.shrink(8.));
        let output = ScrollArea::vertical()
            .min_scrolled_height(0.)
            .show(&mut child, |ui| {
                let value = if text.is_empty() {
                    "No range entered"
                } else if text.len() > disk::SIDE {
                    "Too long to save. Shorten this range in Review."
                } else {
                    text
                };
                ui.add(Label::new(RichText::new(value).size(15.).color(TEXT)).wrap());
            });
        if output.content_size.y > output.inner_rect.height() {
            right(ui, at(544., y), "Scroll for full range", 13., MUTED);
        }
    }
}
