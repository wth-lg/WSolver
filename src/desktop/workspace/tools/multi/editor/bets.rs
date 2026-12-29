use super::*;

fn toggle(menu: &str, token: &str) -> (bool, String) {
    let cut = menu.find(['|', '/']).unwrap_or(menu.len());
    let mut opening = menu[..cut]
        .split(',')
        .map(str::trim)
        .filter(|v| !v.is_empty() && *v != "-")
        .collect::<Vec<_>>();
    let n = opening.len();
    opening.retain(|v| {
        !(v.eq_ignore_ascii_case(token) || token == "all-in" && v.eq_ignore_ascii_case("jam"))
    });
    let was_on = n != opening.len();
    if !was_on {
        opening.push(token);
    }
    let mut result = opening.join(", ");
    if cut != menu.len() {
        if result.is_empty() {
            result.push('-');
        }
        result.push(' ');
        result.push_str(&menu[cut..]);
    }
    (was_on, result)
}

fn row(ui: &mut Ui, r: Rect, name: &str, menu: &mut String, past: bool) -> bool {
    let x = r.left();
    let y = r.top();
    if past {
        let band = r.shrink2(vec2(0., 7.));
        ui.painter().rect_filled(band, 10, WELL);
        heading(ui, band.left_center() + vec2(12., 0.), name, 15., MUTED);
        let note = "Already played";
        right(ui, band.right_center() - vec2(13., 0.), note, 14., MUTED);
        readout(ui, band, ("past", name), || format!("{name}. {note}"));
        return false;
    }

    let text = format!("{name} sizes");
    let area = rect(x, y + 21., r.width(), 34.);
    let mut changed = input(ui, area, &text, menu, false);
    if menu.trim().is_empty() {
        right(ui, pos2(r.right(), y + 8.), "Checks through", 13., BLUE);
    }
    let w = (r.width() - 148.) / 5.;
    let next = area.bottom() + 7.;
    for (i, token) in ["33%", "50%", "75%", "100%", "all-in"].iter().enumerate() {
        let b = rect(x + i as f32 * (w + 6.), next, w, 30.);
        let (selected, value) = toggle(menu, token);
        let res = keyed_button(
            ui,
            b,
            if i == 4 { "All-in" } else { token },
            selected.then_some(MINT),
            (name, i),
        );
        res.widget_info(|| {
            WidgetInfo::selected(
                Role::CheckBox,
                true,
                selected,
                format!("{name} bet {token}"),
            )
        });
        if res.clicked() {
            *menu = value;
            changed = true;
        }
    }
    let add = rect(r.right() - 118., next, 118., 30.);
    let raise = keyed_button(ui, add, "Add raise", None, ("raise", name));
    raise.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Add {name} raise")));
    if raise.clicked() {
        if menu.trim().is_empty() {
            *menu = "50%".into();
        }
        menu.push_str(" / 2.5x");
        changed = true;
    }
    raise.on_hover_text("Append a 2.5× raise. With no sizes, start with a half-pot bet.");
    changed
}

pub(super) fn show(ui: &mut Ui, r: Rect, s: &mut Study) -> bool {
    let street = if s.board.len() <= 64 {
        parse_board(&s.board).map_or(0, |v| v.len())
    } else {
        0
    };
    let h = ((r.height() - 94.) / 3.).clamp(100., 135.);
    let mut changed = false;
    for (i, (name, menu)) in [
        ("Flop", &mut s.flop),
        ("Turn", &mut s.turn),
        ("River", &mut s.river),
    ]
    .into_iter()
    .enumerate()
    {
        changed |= row(
            ui,
            rect(r.left(), r.top() + i as f32 * h, r.width(), h),
            name,
            menu,
            i + 3 < street,
        );
    }
    let note = "Tap opening bets or type 3bb, 50% / 2.5x / all-in. Each slash adds a raise. To give one seat different bets, use 50% | 2=75%, all-in. Clear a street to check through.";
    let help = r.with_min_y(r.top() + 3. * h + 4.);
    paragraph(ui, help, note, MUTED);
    readout(ui, help, "menu syntax", || note.into());
    changed
}
