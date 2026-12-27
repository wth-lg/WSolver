use super::*;

pub(super) fn earlier(ui: &Ui, p: Pos2, streets: &[history::Frame], d: &Decision) {
    let area = rect(p.x + 480., p.y, 152., 34.);
    let b = hit(ui, area, "earlier streets");
    let hot = b.hovered() || b.has_focus();
    ui.painter()
        .rect_filled(area, 8, if hot { LINE } else { WELL });
    ui.painter().text(
        area.center(),
        Align2::CENTER_CENTER,
        "Earlier streets",
        bold(14.),
        MINT,
    );
    Popup::from_toggle_button_response(&b)
        .frame(
            Frame::new()
                .fill(PANEL)
                .stroke(Stroke::new(1., LINE))
                .inner_margin(14)
                .corner_radius(12),
        )
        .show(|ui| {
            ScrollArea::vertical().max_height(352.).show(ui, |ui| {
                for street in streets {
                    let (_, title) = ui.allocate_space(vec2(284., 24.));
                    heading(
                        ui,
                        title.left_center(),
                        format!("{:?}", street.street),
                        15.,
                        TEXT,
                    );
                    for a in &street.actions {
                        let (_, row) = ui.allocate_space(vec2(284., 20.));
                        if !ui.is_rect_visible(row) {
                            continue;
                        }
                        let (who, color) = if a.seat == d.observed.seat {
                            ("You".to_owned(), MINT)
                        } else if a.seat == d.oop.seat || a.seat == d.ip.seat {
                            ("Opponent".to_owned(), TEXT)
                        } else {
                            (format!("Seat {}", a.seat), MUTED)
                        };
                        label(ui, row.left_center(), who, 14., color);
                        right(
                            ui,
                            row.right_center(),
                            replay::describe(a, d.big_blind_cents),
                            14.,
                            color,
                        );
                    }
                }
            });
        });
}

pub(super) fn show(ui: &mut Ui, p: Pos2, d: &Decision) {
    let (hero, role) = match d.hero {
        Position::Oop => (d.oop.seat, "Out of position"),
        Position::Ip => (d.ip.seat, "In position"),
    };
    let x = p.x + 18.;
    let surface = rect(p.x, p.y, 346., 408.);
    ui.painter().rect_filled(surface, 12, WELL);
    ui.painter()
        .rect_filled(surface.with_max_y(p.y + 205.), 12, rgb(22, 59, 60));
    heading(ui, pos2(x, p.y + 24.), format!("{:?}", d.street), 16., TEXT);
    right(ui, pos2(x + 310., p.y + 24.), "Hold’em", 14., MINT);
    for (i, card_name) in d.board.iter().enumerate() {
        card(
            ui,
            rect(x + i as f32 * 64., p.y + 46., 54., 68.),
            parse_card(card_name).unwrap(),
        );
    }
    for (i, card_name) in d.hero_cards.iter().enumerate() {
        card(
            ui,
            rect(x + i as f32 * 53., p.y + 132., 46., 58.),
            parse_card(card_name).unwrap(),
        );
    }
    heading(ui, pos2(x + 121., p.y + 150.), "Your hand", 16., TEXT);
    label(ui, pos2(x + 121., p.y + 175.), role, 15., MINT);
    let paid = d
        .line
        .iter()
        .rev()
        .find(|a| a.seat == hero)
        .map_or(0., |a| a.to_bb);
    for (i, (title, amount)) in [
        ("Pot now", d.pot_before_bb),
        ("To call", d.observed.to_call_bb),
        ("Effective left", d.stack_start_bb - paid),
    ]
    .into_iter()
    .enumerate()
    {
        let a = pos2(x + 106. * i as f32, p.y + 231.);
        label(ui, a, title, 13., MUTED);
        fit(
            ui,
            rect(a.x, a.y + 11., 102., 24.),
            &format!("{} bb", chips(amount as f32)),
            16.,
            TEXT,
        );
    }
    ui.painter()
        .hline(x..=x + 310., p.y + 278., Stroke::new(1., LINE));
    label(ui, pos2(x, p.y + 298.), "This street so far", 14., MUTED);
    if d.line.is_empty() {
        label(ui, pos2(x, p.y + 330.), "You act first.", 15., TEXT);
    }
    for (i, a) in d.line.iter().enumerate() {
        let y = p.y + 324. + i as f32 * 22.;
        let (who, color) = if a.seat == hero {
            ("You", MINT)
        } else {
            ("Opponent", TEXT)
        };
        label(ui, pos2(x, y), who, 14., color);
        right(
            ui,
            pos2(x + 310., y),
            action(a.kind, a.to_bb as f32, a.to_call_bb),
            14.,
            color,
        );
    }
}
