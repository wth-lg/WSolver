use super::*;
use engine::{Detail, ResultForCaller::*};

pub(super) fn show(ui: &mut Ui, r: Rect, detail: &Detail, row: &engine::Row, price: Price) {
    let area = r.shrink(19.);
    let left = area.with_max_x(area.left() + area.width() * 0.47);
    let right_panel = area.with_min_x(left.right() + 34.);
    let middle = report::best_cards(ui, left, detail.best);
    let (x, y) = (left.left(), middle + 23.);
    readout(ui, left.with_max_y(y), "Omaha best", || {
        format!(
            "Two from hand {}. Three from board {}.",
            card_names(&detail.best.hole),
            card_names(&detail.best.board)
        )
    });
    let blocked = detail.blocked;
    let total = detail.opponents.len();
    let noun = if total == 1 { "hand" } else { "hands" };
    let count = format!("{blocked} of {total} {noun} blocked");
    label(ui, pos2(x, y + 8.), &count, 16., GOLD);
    let reason = if let Some(o) = row.outcome {
        let gain = price.value(o);
        let even = gain.abs() <= price.pot_if_called() * 1e-12;
        let delta = if even {
            "Break-even".into()
        } else {
            format!(
                "{}{} chips",
                if gain > 0. { "+" } else { "−" },
                result::amount(gain.abs())
            )
        };
        heading(
            ui,
            pos2(x, y + 43.),
            &delta,
            20.,
            if even {
                GOLD
            } else if gain < 0. {
                CORAL
            } else {
                MINT
            },
        );
        let note = format!(
            "{:.2}% of {} chips on average, less the {} call. Only hands clear of your cards count.",
            o.equity() * 100.,
            result::amount(price.pot_if_called()),
            result::amount(price.pot_if_called() * price.break_even())
        );
        paragraph(ui, left.with_min_y(y + 65.), &note, TEXT);
        format!("{delta}. {note}")
    } else {
        let note =
            "Every betting hand shares one or more of your cards. No call price is available.";
        paragraph(ui, left.with_min_y(y + 36.), note, TEXT);
        note.into()
    };
    readout(ui, left.with_min_y(y), "Call math", || {
        format!("{count}. {reason}")
    });
    opponents(ui, right_panel, detail, row);
}

fn opponents(ui: &mut Ui, r: Rect, detail: &Detail, hero: &engine::Row) {
    let (x, y) = (r.left(), r.top());
    let w = r.width() - 13.;
    heading(ui, pos2(x, y + 12.), "Their betting range", 19., TEXT);
    let note = "100% counts as one hand. Gold outlines mark cards already in yours.";
    paragraph(ui, rect(x, y + 32., r.width(), 39.), note, MUTED);
    readout(ui, r.with_max_y(y + 69.), "Range key", || {
        format!("Their betting range. {note}")
    });
    let weight = w * 0.67;
    label(ui, pos2(x, y + 80.), "Hand", 14., MUTED);
    right(ui, pos2(x + weight, y + 80.), "Weight", 14., MUTED);
    right(ui, pos2(x + w - 4., y + 80.), "You", 14., MUTED);
    let list = r.with_min_y(y + 96.);
    let mut child = ui.new_child(UiBuilder::new().max_rect(list).id_salt("bet detail"));
    child.shrink_clip_rect(list);
    let mut scroll = ScrollArea::vertical().auto_shrink([false, false]);
    let old = child.scope_id().with("visible hand");
    let changed = ui.data_mut(|d| {
        let was = d.get_temp::<[u8; 4]>(old);
        d.insert_temp(old, hero.hand.cards);
        was != Some(hero.hand.cards)
    });
    if changed {
        scroll = scroll.vertical_scroll_offset(0.);
    }
    scroll.show_rows(&mut child, 29., detail.opponents.len(), |ui, visible| {
        for i in visible {
            let b = &detail.opponents[i];
            let (_, tile) = ui.allocate_space(vec2(w, 29.));
            let p = tile.left_center();
            let (result, color) = match b.result {
                Win => ("Win", MINT),
                Tie => ("Tie", GOLD),
                Loss => ("Lose", BLUE),
                Blocked => ("Blocked", MUTED),
            };
            if i % 2 == 0 {
                ui.painter().rect_filled(tile, 5, WELL);
            }
            for (j, pair) in b.hand.cards.as_chunks::<2>().0.iter().enumerate() {
                let slot = rect(p.x + 4. + 56. * j as f32, p.y - 14., 56., 28.);
                combo(ui, slot, *pair);
                for (k, card) in pair.iter().enumerate() {
                    if hero.hand.cards.contains(card) {
                        outline(
                            ui,
                            rect(slot.left() + 28. * k as f32, p.y - 12., 27., 24.),
                            4,
                            GOLD,
                        );
                    }
                }
            }
            let pct = 100. * b.hand.weight;
            let freq = if pct < 0.01 {
                format!("{pct:.1e}%")
            } else {
                format!("{pct:.2}%")
            };
            right(ui, p + vec2(weight, 0.), &freq, 14., TEXT);
            right(ui, p + vec2(w - 4., 0.), result, 14., color);
            readout(ui, tile, ("opponent", b.hand.cards), || {
                format!("{}. Weight {freq}. {result}.", card_names(&b.hand.cards))
            });
        }
    });
}
