use super::model::{chips, display_chips};
use chop_solver::{
    cards::{Card, rank, rank_char, suit},
    tree::{Action, Kind},
};
use eframe::egui::*;

pub const BG: Color32 = rgb(14, 18, 26);
pub const PANEL: Color32 = rgb(23, 29, 40);
pub const WELL: Color32 = rgb(16, 22, 32);
pub const LINE: Color32 = rgb(48, 59, 76);
pub const INK: Color32 = rgb(12, 27, 36);
pub const TEXT: Color32 = rgb(239, 244, 251);
pub const MUTED: Color32 = rgb(160, 175, 196);
pub const MINT: Color32 = rgb(94, 223, 197);
pub const GOLD: Color32 = rgb(250, 186, 104);
pub const CORAL: Color32 = rgb(255, 129, 123);
pub const BLUE: Color32 = rgb(127, 165, 247);
pub const fn rgb(r: u8, g: u8, b: u8) -> Color32 {
    Color32::from_rgb(r, g, b)
}

pub fn theme(ctx: &Context) {
    ctx.set_theme(Theme::Dark);
    let mut fonts = FontDefinitions::default();
    let mut strong = fonts.families[&FontFamily::Proportional].clone();
    if let Ok(bytes) = std::fs::read("/System/Library/Fonts/HelveticaNeue.ttc") {
        let regular = FontData::from_owned(bytes);
        let mut bold = regular.clone();
        bold.index = 1;
        fonts.font_data.insert("Helvetica".into(), regular.into());
        fonts.font_data.insert("Helvetica Bold".into(), bold.into());
        fonts
            .families
            .get_mut(&FontFamily::Proportional)
            .unwrap()
            .insert(0, "Helvetica".into());
        strong.insert(0, "Helvetica Bold".into());
    }
    fonts
        .families
        .insert(FontFamily::Name("strong".into()), strong);
    if let Ok(bytes) = std::fs::read("/System/Library/Fonts/Apple Symbols.ttf") {
        fonts
            .font_data
            .insert("Apple Symbols".into(), FontData::from_owned(bytes).into());
        for family in fonts.families.values_mut() {
            family.push("Apple Symbols".into());
        }
    }
    ctx.set_fonts(fonts);
    ctx.global_style_mut(|style| {
        style.visuals.selection.bg_fill = rgb(29, 102, 101);
        style.visuals.selection.stroke = Stroke::new(1.5, MINT);
        style.visuals.override_text_color = Some(TEXT);
        style.interaction.tooltip_delay = 0.25;
    });
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("strong".into()))
}

pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

pub fn panel(ui: &Ui, r: Rect) {
    ui.painter().rect_filled(r, 14, PANEL);
    outline(ui, r, 14, LINE);
}

pub fn outline(ui: &Ui, r: Rect, radius: u8, color: Color32) {
    ui.painter()
        .rect_stroke(r, radius, Stroke::new(1., color), StrokeKind::Inside);
}

pub fn label(ui: &Ui, p: Pos2, s: impl ToString, size: f32, col: Color32) {
    ui.painter()
        .text(p, Align2::LEFT_CENTER, s, FontId::proportional(size), col);
}

pub fn heading(ui: &Ui, p: Pos2, s: impl ToString, size: f32, col: Color32) {
    ui.painter()
        .text(p, Align2::LEFT_CENTER, s, bold(size), col);
}

pub fn right(ui: &Ui, p: Pos2, s: impl ToString, size: f32, col: Color32) {
    ui.painter()
        .text(p, Align2::RIGHT_CENTER, s, FontId::proportional(size), col);
}

pub fn paragraph(ui: &Ui, r: Rect, s: impl ToString, col: Color32) {
    let p = ui.painter().with_clip_rect(r);
    let text = p.layout(s.to_string(), FontId::proportional(14.), col, r.width());
    p.galley(r.min, text, col);
}

pub fn hit(ui: &Ui, r: Rect, id: impl std::hash::Hash + std::fmt::Debug) -> Response {
    // egui routes AccessKit clicks by ID even behind a modal. Match its focus scope.
    let id = ui.make_persistent_id(id);
    if !ui.memory(|m| m.allows_interaction(ui.layer_id())) {
        return ui.interact(r, id, Sense::hover());
    }
    ui.interact(r, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
}

/// Navigation uses a short mark for selection and an independent inset focus ring.
/// Keep the whole response rect clickable, including the gap inside the ring.
pub(super) fn nav_tab(ui: &Ui, tab: &Response, name: &str, selected: bool) -> Color32 {
    let enabled = tab.enabled() && tab.sense.senses_click();
    tab.widget_info(|| WidgetInfo::selected(Role::Tab, enabled, selected, name));
    ui.ctx().accesskit_node_builder(tab.id, |node| {
        node.set_selected(selected);
        if !enabled {
            node.set_disabled();
        }
    });

    let p = ui.painter();
    let r = tab.rect;
    let hot = enabled && tab.hovered();
    let fill = if tab.is_pointer_button_down_on() {
        rgb(46, 65, 79)
    } else if selected {
        rgb(24, 57, 61)
    } else if hot {
        rgb(33, 45, 61)
    } else {
        Color32::TRANSPARENT
    };
    p.rect_filled(r, 9, fill);
    if selected {
        p.rect_filled(rect(r.center().x - 13., r.bottom() - 6., 26., 2.), 1, MINT);
    }
    if tab.has_focus() {
        outline(ui, r.shrink(2.), 7, BG);
        p.rect_stroke(r, 9, Stroke::new(2., TEXT), StrokeKind::Inside);
    }
    if !enabled {
        rgb(113, 133, 159)
    } else if selected {
        MINT
    } else if hot || tab.has_focus() {
        TEXT
    } else {
        rgb(184, 197, 216)
    }
}

/// Describe visible content only. The text closure runs while egui holds its context lock.
pub(super) fn readout(ui: &Ui, r: Rect, key: impl AsIdSalt, text: impl Fn() -> String) {
    if ui.is_rect_visible(r) && ui.ctx().has_accesskit_node(ui.unique_id()) {
        ui.interact(r, ui.make_persistent_id(key), Sense::hover())
            .widget_info(|| WidgetInfo::labeled(Role::Label, true, text()));
    }
}

pub(super) fn card_names(cards: &[Card]) -> String {
    const RANKS: [&str; 13] = [
        "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten", "jack", "queen",
        "king", "ace",
    ];
    const SUITS: [&str; 4] = ["clubs", "diamonds", "hearts", "spades"];
    cards
        .iter()
        .map(|&c| format!("{} of {}", RANKS[rank(c) as usize], SUITS[suit(c) as usize]))
        .collect::<Vec<_>>()
        .join(", ")
}

pub fn editor_link(ui: &Ui, end: Pos2, title: &str, id: &str) -> bool {
    let r = rect(end.x - 78., end.y - 11., 78., 22.);
    let response = hit(ui, r, (title, id));
    response.widget_info(|| {
        let name = if title == "Paint range" {
            format!("{title}, {id}")
        } else {
            title.to_owned()
        };
        WidgetInfo::labeled(Role::Button, response.enabled(), name)
    });
    let hot = response.hovered() || response.has_focus();
    ui.painter().rect_filled(
        r,
        6,
        if hot {
            rgb(33, 87, 85)
        } else {
            rgb(26, 55, 60)
        },
    );
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        title,
        bold(12.),
        if hot { TEXT } else { MINT },
    );
    if response.has_focus() {
        outline(ui, r, 6, TEXT);
    }
    response.clicked()
}

pub fn button(ui: &Ui, r: Rect, s: &str, accent: Option<Color32>) -> bool {
    let response = button_response(ui, r, s, accent);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, response.enabled(), s));
    response.clicked()
}

pub(super) fn button_response(ui: &Ui, r: Rect, s: &str, accent: Option<Color32>) -> Response {
    keyed_button(ui, r, s, accent, s)
}

pub(super) fn keyed_button(
    ui: &Ui,
    r: Rect,
    s: &str,
    accent: Option<Color32>,
    key: impl std::hash::Hash + std::fmt::Debug,
) -> Response {
    let response = hit(ui, r, key);
    let hot = response.hovered() || response.has_focus();
    let fill = accent.unwrap_or(rgb(34, 44, 60));
    let hovered = if response.is_pointer_button_down_on() {
        fill.gamma_multiply(0.8)
    } else if hot {
        fill.lerp_to_gamma(Color32::WHITE, 0.12)
    } else {
        fill
    };
    ui.painter().rect_filled(r, 8, hovered);
    if accent.is_none() {
        outline(ui, r, 8, if hot { MUTED } else { LINE });
    }
    let col = if accent.is_some() { INK } else { TEXT };
    let width = ui
        .painter()
        .layout_no_wrap(s.into(), bold(14.), col)
        .size()
        .x;
    let size = 14. * ((r.width() - 10.) / width).min(1.);
    ui.painter()
        .text(r.center(), Align2::CENTER_CENTER, s, bold(size), col);
    if response.has_focus() {
        outline(ui, r.expand(2.), 10, TEXT);
    }
    response
}

pub fn brand(ui: &Ui, origin: Pos2) {
    let p = ui.painter();
    let at = |x, y| origin + vec2(x, y);
    for points in [
        vec![at(0., 0.), at(7., 0.), at(14., 23.), at(8., 23.)],
        vec![at(8., 23.), at(14., 23.), at(20., 8.), at(14., 8.)],
        vec![at(14., 8.), at(20., 8.), at(26., 23.), at(20., 23.)],
        vec![at(20., 23.), at(26., 23.), at(34., 0.), at(27., 0.)],
    ] {
        p.add(Shape::convex_polygon(points, MINT, Stroke::NONE));
    }
    p.add(Shape::convex_polygon(
        vec![at(17., -3.), at(21., 1.), at(17., 5.), at(13., 1.)],
        MINT,
        Stroke::NONE,
    ));
    heading(ui, at(44., 11.), "WSolver", 22., TEXT);
}

pub fn action(a: &Action, i: usize) -> (String, Color32) {
    action_with(a, i, chips)
}

pub fn study_action(a: &Action, i: usize) -> (String, Color32) {
    action_with(a, i, display_chips)
}

pub fn action_with(a: &Action, i: usize, amount: fn(f32) -> String) -> (String, Color32) {
    let n = amount(a.amount);
    let size_color = match i {
        1 if a.kind == Kind::Bet => GOLD,
        3 => rgb(194, 159, 255),
        4 => rgb(189, 224, 102),
        _ => CORAL,
    };
    match a.kind {
        Kind::Check => ("Check".into(), MINT),
        Kind::Call => (format!("Call {n}"), MINT),
        Kind::Fold => ("Fold".into(), BLUE),
        Kind::Bet => (format!("Bet {n}"), size_color),
        Kind::AllIn => (format!("All-in {n}"), size_color),
        Kind::Raise => (format!("Raise {n}"), size_color),
    }
}

fn pip(ui: &Ui, center: Pos2, s: u8, d: f32, color: Color32) {
    let p = ui.painter();
    let point = |x: f32, y: f32| center + vec2(x * d, y * d);
    let shape = |pts| {
        p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
    };
    if s == 1 {
        shape(vec![
            point(0., -1.),
            point(0.77, 0.),
            point(0., 1.),
            point(-0.77, 0.),
        ]);
        return;
    }
    let dir = if s == 2 { 1. } else { -1. };
    let y = -0.26 * dir;
    for x in [-0.43, 0.43] {
        p.circle_filled(point(x, y), 0.51 * d, color);
    }
    if s == 0 {
        p.circle_filled(point(0., -0.45), 0.53 * d, color);
    } else {
        shape(vec![
            point(-0.83, 0.06 * dir),
            point(0., -0.47 * dir),
            point(0.83, 0.06 * dir),
            point(0., dir),
        ]);
    }
    if s != 2 {
        shape(vec![point(0., -0.12), point(0.34, 1.), point(-0.34, 1.)]);
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Deck {
    #[default]
    Classic,
    FourColor,
}

impl Deck {
    fn id() -> Id {
        Id::unique("card deck")
    }

    pub fn current(ui: &Ui) -> Self {
        ui.data(|d| d.get_temp(Self::id())).unwrap_or_default()
    }

    pub fn select(self, ui: &Ui) {
        ui.data_mut(|d| d.insert_temp(Self::id(), self));
        ui.ctx()
            .request_discard("Repaint cards with the selected deck");
    }

    // Rank and pip inks on a light card face and on a dark inline row.
    fn inks(self, suit: u8) -> (Color32, Color32) {
        match (self, suit) {
            (Self::Classic, 1 | 2) => (rgb(193, 29, 52), rgb(255, 112, 125)),
            (Self::FourColor, 0) => (rgb(10, 130, 102), MINT),
            (Self::FourColor, 1) => (rgb(36, 105, 201), BLUE),
            (Self::FourColor, 2) => (rgb(216, 51, 78), CORAL),
            _ => (rgb(25, 35, 52), TEXT),
        }
    }
}

/// A compact face-up card for reports with a number below each rank.
pub(super) fn card_badge(ui: &Ui, r: Rect, c: Card) {
    let mid = r.center();
    let scale = r.height() / 22.;
    let (color, _) = Deck::current(ui).inks(suit(c));
    ui.painter().rect_filled(r, 5, rgb(248, 250, 254));
    ui.painter().text(
        mid - vec2(7. * scale, 0.),
        Align2::CENTER_CENTER,
        rank_char(rank(c)),
        bold(15. * scale),
        color,
    );
    pip(ui, mid + vec2(6. * scale, 0.), suit(c), 6. * scale, color);
}

pub fn card(ui: &Ui, r: Rect, c: Card) {
    let p = ui.painter();
    p.rect_filled(r.translate(vec2(0., 3.)), 7, Color32::from_black_alpha(70));
    p.rect_filled(r, 7, rgb(248, 250, 254));
    let (col, _) = Deck::current(ui).inks(suit(c));
    p.text(
        r.center_top() + vec2(0., r.height() * 0.29),
        Align2::CENTER_CENTER,
        rank_char(rank(c)),
        bold(r.height() * 0.42),
        col,
    );
    pip(
        ui,
        r.center_top() + vec2(0., r.height() * 0.71),
        suit(c),
        r.height() * 0.17,
        col,
    );
}

pub fn combo(ui: &Ui, r: Rect, cards: [Card; 2]) {
    let deck = Deck::current(ui);
    for (i, c) in cards.into_iter().enumerate() {
        let mid = r.center() + vec2(if i == 0 { -14. } else { 14. }, 0.);
        let (_, col) = deck.inks(suit(c));
        ui.painter().text(
            mid - vec2(6., 0.),
            Align2::CENTER_CENTER,
            rank_char(rank(c)),
            bold(15.),
            col,
        );
        pip(ui, mid + vec2(5., 0.), suit(c), 6., col);
    }
}
