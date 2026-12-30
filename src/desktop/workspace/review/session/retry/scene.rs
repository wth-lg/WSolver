use super::*;

pub(super) fn earlier(ui: &Ui, p: Pos2, streets: &[history::Frame], d: &Decision) {
    let area = rect(p.x + 480., p.y, 152., 34.);
    let b = hit(ui, area, "earlier streets");
    b.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Earlier streets"));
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
    // macOS exposes the active dialog's children, but can omit a separate
    // popup layer. Attach only the visible history rows to the dialog.
    let dialog = ui;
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
                for (i, street) in streets.iter().enumerate() {
                    let (_, title) = ui.allocate_space(vec2(284., 24.));
                    heading(
                        ui,
                        title.left_center(),
                        format!("{:?}", street.street),
                        15.,
                        TEXT,
                    );
                    if ui.is_rect_visible(title) {
                        readout(dialog, title, ("past street", i), || {
                            format!("{:?}", street.street)
                        });
                    }
                    for (j, a) in street.actions.iter().enumerate() {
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
                        let action = replay::describe(a, d.big_blind_cents);
                        readout(dialog, row, ("past action", i, j), || {
                            format!("{who}. {action}")
                        });
                        label(ui, row.left_center(), who, 14., color);
                        right(ui, row.right_center(), action, 14., color);
                    }
                }
            });
        });
}

pub fn show(ui: &mut Ui, p: Pos2, d: &history::review::Prefix) {
    let hero = d.hero_seat();
    let role = match d.hero {
        Position::Oop => "Out of position",
        Position::Ip => "In position",
    };
    let x = p.x + 18.;
    let surface = rect(p.x, p.y, 346., 408.);
    ui.painter().rect_filled(surface, 12, WELL);
    ui.painter()
        .rect_filled(surface.with_max_y(p.y + 205.), 12, rgb(22, 59, 60));
    heading(ui, pos2(x, p.y + 24.), format!("{:?}", d.street), 16., TEXT);
    right(ui, pos2(x + 310., p.y + 24.), "Hold’em", 14., MINT);
    let mut cards = [0; 5];
    let board = &mut cards[..d.board.len()];
    for (i, (card_name, value)) in d.board.iter().zip(board.iter_mut()).enumerate() {
        *value = parse_card(card_name).expect("replayed public card");
        card(ui, rect(x + i as f32 * 64., p.y + 46., 54., 68.), *value);
    }
    let hero_cards = d
        .hero_cards
        .each_ref()
        .map(|c| parse_card(c).expect("replayed hole card"));
    for (i, value) in hero_cards.into_iter().enumerate() {
        card(ui, rect(x + i as f32 * 53., p.y + 132., 46., 58.), value);
    }
    heading(ui, pos2(x + 121., p.y + 150.), "Your hand", 16., TEXT);
    label(ui, pos2(x + 121., p.y + 175.), role, 15., MINT);
    readout(ui, surface.with_max_y(p.y + 205.), "practice cards", || {
        format!(
            "Hold’em. {:?}. Board, {}. Your hand, {}. {role}.",
            d.street,
            card_names(board),
            card_names(&hero_cards)
        )
    });
    let paid = d
        .line
        .iter()
        .rev()
        .find(|a| a.seat == hero)
        .map_or(0., |a| a.to_bb);
    for (i, (title, amount)) in [
        ("Pot now", d.pot_before_bb),
        ("To call", d.to_call()),
        ("Effective left", d.stack_start_bb - paid),
    ]
    .into_iter()
    .enumerate()
    {
        let a = pos2(x + 106. * i as f32, p.y + 231.);
        label(ui, a, title, 13., MUTED);
        let value = format!("{} bb", chips(amount as f32));
        readout(
            ui,
            rect(a.x, a.y - 10., 102., 46.),
            ("practice chips", i),
            || format!("{title}. {value}"),
        );
        fit(ui, rect(a.x, a.y + 11., 102., 24.), &value, 16., TEXT);
    }
    ui.painter()
        .hline(x..=x + 310., p.y + 278., Stroke::new(1., LINE));
    label(ui, pos2(x, p.y + 298.), "This street so far", 14., MUTED);
    readout(ui, rect(x, p.y + 283., 310., 28.), "street so far", || {
        if d.line.is_empty() {
            "You act first.".into()
        } else {
            "This street so far".into()
        }
    });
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
        let description = action(a.kind, a.to_bb as f32, a.to_call_bb);
        readout(
            ui,
            rect(x, y - 10., 310., 20.),
            ("street action", i),
            || format!("{who}. {description}"),
        );
        label(ui, pos2(x, y), who, 14., color);
        right(ui, pos2(x + 310., y), description, 14., color);
    }
}
