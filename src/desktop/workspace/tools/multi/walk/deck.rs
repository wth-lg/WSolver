use super::*;

fn chance(p: Option<f64>) -> String {
    p.map_or_else(
        || "No odds on this line".to_string(),
        |x| format!("{} chance", crate::desktop::deal::frequency(x)),
    )
}

pub(super) fn show(
    ui: &mut Ui,
    r: Rect,
    current: &Step,
    deck: &CardsLeft,
    choice: &mut String,
) -> Option<Step> {
    let x = r.left();
    let y = r.top();
    let street = if current.board.len() == 3 {
        "turn"
    } else {
        "river"
    };
    let title = format!("Choose the {street}");
    heading(ui, pos2(x, y + 15.), &title, 23., TEXT);
    let note=match deck.reach{
        None=>"No hands fit these cards. Go back to change the board.".to_owned(),
        Some(0.)=>"This line is never played. You can try any available card, but there are no odds to show.".to_owned(),
        Some(_)=>format!("Pick one of {} cards. The odds account for every player’s range, including anyone who folded.",deck.next.len()),
    };
    let intro = rect(x, y + 42., r.width(), 54.);
    paragraph(ui, intro, &note, MUTED);
    readout(ui, r.with_max_y(intro.bottom()), "deck", || {
        format!("{title}. {note}")
    });
    if deck.next.is_empty() {
        return None;
    }
    let selected = parse_card(choice.trim()).ok();
    let w = ((r.width() + 6.) / 13.).min(65.);
    let h = ((r.height() - 211.) / 4.).min(w * 1.39);
    let start = x + (r.width() - 13. * w + 6.) * 0.5;
    for suit in 0..4 {
        for rank in 0..13 {
            let v = (12 - rank) * 4 + 3 - suit;
            let tile = rect(
                start + rank as f32 * w,
                y + 101. + suit as f32 * h,
                w - 6.,
                h - 9.,
            );
            card(ui, tile, v);
            let Some(next) = deck.next.iter().find(|c| c.card == v) else {
                ui.painter()
                    .rect_filled(tile, 7, Color32::from_black_alpha(176));
                let used = current.board.contains(&v);
                ui.interact(
                    tile,
                    ui.make_persistent_id(("unavailable", v)),
                    Sense::hover(),
                )
                .on_hover_text(if used {
                    "Already on the board"
                } else {
                    "Blocked in every possible deal"
                });
                continue;
            };
            let active = selected == Some(v);
            let pick = hit(ui, tile, ("choose card", current.id, v));
            let name = card_names(&[v]);
            let odds = chance(next.probability);
            pick.widget_info(|| {
                WidgetInfo::selected(Role::RadioButton, true, active, format!("Choose {name}"))
            });
            ui.ctx().accesskit_node_builder(pick.id, |node| {
                node.set_selected(active);
                node.set_description(odds.clone());
            });
            if active || pick.has_focus() || pick.hovered() {
                outline(ui, tile.expand(2.), 9, if active { MINT } else { BLUE });
            }
            if pick.clicked() {
                *choice = card_name(v);
                ui.ctx().request_discard("Select next card");
            }
            pick.on_hover_text(format!("{name}   ·   {odds}"));
        }
    }

    let field = rect(x, r.bottom() - 50., 108., 41.);
    label(ui, field.min - vec2(0., 14.), "Card", 14., MUTED);
    fields::named_input(ui, field, "Next card", "Next card", choice, false);
    let pick = parse_card(choice.trim())
        .ok()
        .and_then(|v| deck.next.iter().find(|c| c.card == v));
    let hint = if let Some(c) = pick {
        chance(c.probability)
    } else if choice.trim().is_empty() {
        "Tap or type a card. Faded cards are unavailable.".into()
    } else {
        "This card is unavailable. Try a different one.".into()
    };
    let action = rect(r.right() - 132., field.top(), 132., 41.);
    let help = rect(
        field.right() + 16.,
        field.top() + 4.,
        if pick.is_some() {
            action.left()
        } else {
            r.right()
        } - field.right()
            - 28.,
        44.,
    );
    paragraph(ui, help, &hint, if pick.is_some() { MINT } else { MUTED });
    readout(ui, help, "odds", || hint.clone());
    if let Some(c) = pick
        && button(ui, action, "Deal card", Some(MINT))
    {
        return Some(deal(current, c.card));
    }
    None
}

pub(super) fn deal(current: &Step, c: Card) -> Step {
    let mut board = current.board.clone();
    board.push(c);
    Step {
        id: current.id,
        board,
        label: format!("Dealt {}", card_name(c)),
    }
}
