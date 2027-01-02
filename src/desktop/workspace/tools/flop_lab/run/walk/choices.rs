use super::*;
use wsolver::table::Action;
pub(super) fn moves(
    ui: &mut Ui,
    a: Rect,
    r: &Reading,
    actor: &str,
    hand: Option<[u8; 2]>,
    gap: f64,
) -> Option<(usize, String)> {
    let row = |y: f32, h: f32| rect(a.left(), a.top() + y, a.width(), h);
    let title = format!("{actor} to act");
    heading(ui, row(0., 29.).left_center(), &title, 21., TEXT);
    let score = format!("Gap {gap:.3}%");
    right(
        ui,
        row(0., 29.).right_center(),
        &score,
        15.,
        if gap > 1. { GOLD } else { MUTED },
    );
    let Some(range) = r.range() else {
        let error = "No hands reach this move. Undo to try another line.";
        paragraph(ui, row(64., 99.), error, MUTED);
        readout(ui, a, "unreached", || error.into());
        return None;
    };
    let own = hand.and_then(|[x, y]| r.hand(combo_index(x, y) as u16));
    let values = own.as_ref().unwrap_or(&range);
    let terms = if hand.is_some() {
        "This hand"
    } else {
        "Whole range"
    };
    let summary = format!("{terms}    ·    {} bb in play", r.pot());
    label(ui, row(44., 26.).left_center(), &summary, 16., MUTED);
    let mut spoken = format!("{title}. {score}. {summary}. ");
    let head = row(94., 25.);
    label(
        ui,
        head.left_center() + vec2(14., 0.),
        "Choose a move",
        14.,
        MUTED,
    );
    right(ui, head.center() + vec2(50., 0.), "Used", 14., MUTED);
    right(
        ui,
        head.right_center() - vec2(14., 0.),
        "From now",
        14.,
        MUTED,
    );
    let call = range.iter().any(|v| v.action == Action::Call);
    let keys = [
        Key::Num1,
        Key::Num2,
        Key::Num3,
        Key::Num4,
        Key::Num5,
        Key::Num6,
        Key::Num7,
    ];
    let stride = ((a.height() - 219.) / values.len() as f32).min(74.);
    let mut answer = None;
    for (i, v) in values.iter().enumerate() {
        let b = row(129. + i as f32 * stride, stride - 6.);
        let name = prices::name(v, call);
        let rate = format!("{:.2}%", 100. * v.frequency);
        let value = format!("{:+.4} bb", v.from_here);
        let item = hit(ui, b, ("take action", r.decision().node, i));
        let hint = format!("{} {name}. Used {rate}. From now {value}.", i + 1);
        item.widget_info(|| WidgetInfo::labeled(Role::Button, true, &hint));
        let color = match v.action {
            Action::Check | Action::Call => MINT,
            Action::Fold => BLUE,
            Action::RaiseTo(_) => GOLD,
        };
        ui.painter().rect_filled(b, 8, WELL);
        outline(
            ui,
            b,
            8,
            if item.has_focus() || item.hovered() {
                color
            } else {
                LINE
            },
        );
        label(ui, b.left_center() + vec2(13., 0.), i + 1, 14., MUTED);
        heading(ui, b.left_center() + vec2(38., 0.), &name, 16., color);
        right(ui, b.center() + vec2(50., 0.), &rate, 16., TEXT);
        right(ui, b.right_center() - vec2(14., 0.), &value, 15., TEXT);
        if item.clicked() || keys.get(i).is_some_and(|&k| key(ui, k)) {
            answer = Some((i, name));
        }
    }
    let help = "Play either side. Each player sees only their own cards. From now is the expected value of that move with the same later strategy.";
    paragraph(ui, a.with_min_y(a.bottom() - 81.), help, MUTED);
    spoken.push_str(help);
    readout(ui, a, "move options", || spoken.clone());
    answer
}
pub(super) fn deal(ui: &mut Ui, a: Rect, line: &Line, hand: Option<[u8; 2]>) -> Option<u8> {
    let title = if line.stage() == Stage::Turn {
        "Pick the turn"
    } else {
        "Pick the river"
    };
    heading(ui, a.left_top() + vec2(0., 14.), title, 22., TEXT);
    let deck = line.candidates();
    let scope = if deck.len() == 1 {
        "1 possible card".into()
    } else {
        format!("{} possible cards", deck.len())
    };
    label(ui, a.left_top() + vec2(0., 58.), &scope, 16., MUTED);
    let help = if deck.len() <= 2 {
        "Both players know which cards can come next. A card from the example hand switches the view to the whole range."
    } else {
        "If the next card blocks the example hand, you’ll see the whole range."
    };
    paragraph(ui, a.with_min_y(a.bottom() - 80.), help, MUTED);
    readout(ui, a, "available cards", || {
        format!("{title}. {scope}. {help}")
    });
    if deck.len() <= 2 {
        return short(ui, a, &deck, hand);
    }
    let dx = (a.width() + 4.) / 13.;
    let dy = ((a.height() - 179.) / 4.).min(94.);
    let mut pick = None;
    for row in 0..4 {
        for col in 0..13 {
            let c = 4 * (12 - col) + (3 - row);
            let b = rect(
                a.left() + dx * col as f32,
                a.top() + 94. + dy * row as f32,
                dx - 4.,
                dy - 7.,
            );
            let h = b.height().min(b.width() * 1.48);
            let face = Rect::from_center_size(b.center(), vec2(b.width().min(h * 0.84), h));
            if !deck.contains(&c) {
                ui.painter().rect_filled(face, 6, WELL);
                continue;
            }
            let item = hit(ui, b, ("choose next", c));
            item.widget_info(|| {
                WidgetInfo::labeled(Role::Button, true, format!("Deal {}", card_names(&[c])))
            });
            if item.has_focus() || item.hovered() {
                outline(ui, face.expand(2.), 7, MINT);
            }
            card(ui, face, c);
            if item.clicked() {
                pick = Some(c);
            }
        }
    }
    pick
}

fn short(ui: &mut Ui, a: Rect, cards: &[u8], hand: Option<[u8; 2]>) -> Option<u8> {
    let width = (a.width() - 12. * (cards.len() - 1) as f32) / cards.len() as f32;
    let h = ((a.height() - 228.) * 0.61).clamp(95., 162.).min(width);
    let mut selected = None;
    for (i, &c) in cards.iter().enumerate() {
        let item = rect(
            a.left() + (width + 12.) * i as f32,
            a.top() + 87.,
            width,
            h + 87.,
        );
        ui.painter().rect_filled(item, 12, WELL);
        let blocked = hand.is_some_and(|h| h.contains(&c));
        let name = card_names(&[c]);
        let hot = hit(ui, item, ("choose next", c));
        hot.widget_info(|| WidgetInfo::labeled(Role::Button, true, format!("Deal {name}")));
        let accent = if hot.has_focus() || hot.hovered() {
            MINT
        } else {
            LINE
        };
        outline(ui, item, 12, accent);
        let face = Rect::from_center_size(
            item.center_top() + vec2(0., h * 0.5 + 15.),
            vec2(h * 0.71, h),
        );
        card(ui, face, c);
        let point = item.center_bottom();
        ui.painter().text(
            point - vec2(0., 45.),
            Align2::CENTER_CENTER,
            &name,
            bold(16.),
            TEXT,
        );
        let keycap = if blocked {
            "Range only".to_owned()
        } else {
            format!("Press {}", i + 1)
        };
        ui.painter().text(
            point - vec2(0., 21.),
            Align2::CENTER_CENTER,
            keycap,
            bold(13.),
            if blocked { GOLD } else { MINT },
        );
        if blocked {
            readout(ui, item, ("hand blocks", c), || {
                format!("The example hand blocks the {name}. Show the range.")
            });
        }
        if hot.clicked() || key(ui, [Key::Num1, Key::Num2][i]) {
            selected = Some(c);
        }
    }
    selected
}
