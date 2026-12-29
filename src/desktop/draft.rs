//! Use the editor’s cached counts. Joint validation stays in Estimate and Solve.
use super::{
    deal::fit,
    model::{Setup, chips, schedule_name},
    paint::*,
    solutions, study,
};
use chop_solver::cards::Card;
use eframe::egui::*;

pub(super) fn show(ui: &Ui, area: Rect, setup: &Setup) -> Result<bool, String> {
    setup.check_size()?;
    let cards = setup.cards()?;
    let input = setup.inputs()?;
    if setup.oop.trim().is_empty() || setup.ip.trim().is_empty() {
        return Err("Give both players a range. Choose Paint range to select their hands.".into());
    }
    for (seat, text) in [
        (super::Seat::First, &setup.oop),
        (super::Seat::Second, &setup.ip),
    ] {
        if text.len() > super::fields::INLINE_BYTES {
            continue;
        }
        let name = seat.label();
        let problem = match super::range_count(ui, name, text, Some(&cards)) {
            None => "Check the format of the range. Try AA, AKs or an exact hand such as KhQd.",
            Some((0, _)) => "Use at least one hand with a positive weight.",
            Some((_, Some(0))) => {
                "The board blocks every hand. Choose different cards or edit the range."
            }
            _ => continue,
        };
        return Err(format!("{name}\n{problem}"));
    }
    let (street, later) = match cards.len() {
        3 => ("Flop", "Two cards to come"),
        4 => ("Turn", "One card to come"),
        _ => ("River", "Board complete"),
    };
    let method = setup
        .limits
        .compact
        .map_or("Native", |m| schedule_name(m.schedule()));
    let line = solutions::decision(&setup.line).ok_or(super::model::LINE_UNAVAILABLE)?;
    let pot = format!("Starting pot   {} bb", chips(input.pot));
    let stack = format!("{} bb", chips(input.stack));
    let gap = format!("{}% of pot", chips(input.target));
    let threads = if input.threads == 1 {
        "1 thread".into()
    } else {
        format!("{} threads", input.threads)
    };
    let header = format!("{street}    ·    {later}");
    panel(ui, area);
    let w = (area.width() - 74.).min(730.);
    let r = Rect::from_center_size(area.center(), vec2(w, 490.));
    let at = |x, y| r.min + vec2(x, y);
    let slot = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
    heading(ui, at(0., 17.), "Ready to solve", 26., TEXT);
    right(ui, at(w, 17.), &header, 16., MINT);
    table(ui, slot(0., 53., w, 196.), &cards, pot.clone());
    readout(ui, slot(0., 0., w, 250.), "draft board", || {
        format!("Ready to solve. {header}. {}. {pot}.", card_names(&cards))
    });

    let col = w / 3.;
    for (i, (key, value)) in [
        ("Effective stack", &stack),
        ("Target gap", &gap),
        (method, &threads),
    ]
    .into_iter()
    .enumerate()
    {
        let x = i as f32 * col;
        if i > 0 {
            ui.painter().vline(
                at(x - 18., 0.).x,
                at(0., 276.).y..=at(0., 324.).y,
                Stroke::new(1., LINE),
            );
        }
        label(ui, at(x, 284.), key, 15., MUTED);
        let size = if value.len() <= 14 { 22. } else { 16. };
        if value.len() > 20 {
            fit(ui, slot(x, 295., col - 25., 34.), value, size, TEXT);
        } else {
            heading(ui, at(x, 312.), value, size, TEXT);
        }
        readout(ui, slot(x, 267., col - 20., 70.), ("draft term", i), || {
            format!("{key}. {value}")
        });
    }
    ui.painter()
        .hline(r.x_range(), at(0., 351.).y, Stroke::new(1., LINE));
    heading(ui, at(0., 385.), "After solving", 16., MINT);
    fit(ui, slot(0., 399., w - 195., 34.), &line, 19., TEXT);
    let help = if !setup.line.is_empty() {
        "Solve spot calculates the whole game and opens at this decision. Editing the spot returns you to the start."
    } else {
        "Choose Solve spot to calculate a strategy. A smaller target gap asks for a closer solution across the whole game and can take longer."
    };
    paragraph(ui, slot(0., 445., w, 55.), help, MUTED);
    readout(
        ui,
        slot(0., 363., w - 192., 76.),
        "draft destination",
        || format!("After solving. {line}. {help}"),
    );
    let check = button_response(
        ui,
        slot(w - 174., 365., 174., 41.),
        "Check memory",
        Some(BLUE),
    );
    check.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            true,
            "Check memory. Estimate this game without training.",
        )
    });
    label(ui, at(w - 162., 422.), "Estimate only", 14., MUTED);
    Ok(check.clicked()
        && !ui.input(|i| {
            i.events.iter().any(|e| {
                matches!(
                    e,
                    Event::Key {
                        repeat: true,
                        pressed: true,
                        ..
                    }
                )
            })
        }))
}

fn table(ui: &Ui, r: Rect, cards: &[Card], pot: String) {
    let p = ui.painter();
    p.rect_filled(r.translate(vec2(0., 4.)), 100, BG);
    p.rect_filled(r, 100, rgb(18, 51, 57));
    outline(ui, r, 100, rgb(37, 79, 84));
    let felt = r.shrink(10.);
    p.rect_filled(felt, 90, rgb(13, 73, 71));
    outline(ui, felt, 90, rgb(34, 98, 96));
    outline(ui, felt.shrink(6.), 84, rgb(18, 83, 81));
    study::pot(ui, r.center_top() + vec2(0., 45.), pot, r.width() - 69.);
    for i in 0..5 {
        let center = r.center() + vec2((i as f32 - 2.) * 78., 21.);
        let slot = Rect::from_center_size(center, vec2(68., 94.));
        if let Some(&c) = cards.get(i) {
            card(ui, slot, c);
        } else {
            p.rect_filled(slot, 7, rgb(11, 59, 60));
            outline(ui, slot, 7, rgb(50, 112, 110));
            p.text(
                center,
                Align2::CENTER_CENTER,
                if i == 3 { "Turn" } else { "River" },
                bold(15.),
                rgb(155, 198, 196),
            );
        }
    }
}
