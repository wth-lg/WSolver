use super::*;
use crate::desktop::model::display_chips;
use wsolver::{navigation::Method, postflop::sharing::Mode};

fn center(ui: &Ui, p: Pos2, text: &str, size: f32, color: Color32) {
    ui.painter()
        .text(p, Align2::CENTER_CENTER, text, bold(size), color);
}

pub(super) fn felt(
    ui: &Ui,
    body: Rect,
    title: &str,
    q: &drill::Question<'_>,
    progress: &str,
) -> Rect {
    let h = (body.height() * 0.47).min(337.);
    let r = body.with_max_y(body.top() + h);
    ui.painter().rect_filled(r, 16, rgb(18, 48, 52));
    outline(ui, r, 16, rgb(36, 78, 81));
    let y = r.top();
    let x = r.center().x;
    let header = r.shrink2(vec2(24., 10.)).with_max_y(y + 44.);
    table::fit(ui, header, title, 18., TEXT);
    ui.painter()
        .hline(header.x_range(), y + 50., Stroke::new(1., rgb(41, 80, 82)));
    let height = h * 0.43;
    let pitch = height * 0.7 + 8.;
    let middle = y + h * 0.59;
    let actor = SEAT[q.player];
    let hand = format!("YOUR HAND   ·   {actor}");
    for (cx, cards, name) in [
        (x - 1.27 * pitch, &q.board[..], "FLOP"),
        (x + 1.77 * pitch, &q.cards[..], hand.as_str()),
    ] {
        center(ui, pos2(cx, middle - height * 0.5 - 20.), name, 14., MINT);
        for (i, &c) in cards.iter().enumerate() {
            let at = pos2(
                cx + pitch * (i as f32 - (cards.len() - 1) as f32 / 2.),
                middle,
            );
            card(ui, Rect::from_center_size(at, vec2(pitch - 8., height)), c);
        }
    }
    let pot = format!("{} bb", display_chips(q.pot));
    let price = if q.price == 0. {
        "Free check".into()
    } else {
        format!("{} bb", display_chips(q.price))
    };
    let stacks = std::array::from_fn::<_, 2, _>(|i| {
        format!("{}   ·   {} bb behind", SEAT[i], display_chips(q.behind[i]))
    });
    for (i, (title, value)) in [("POT", &pot), ("TO CALL", &price)].into_iter().enumerate() {
        let cx = r.left() + r.width() * [0.125, 0.875][i];
        center(ui, pos2(cx, middle - 20.), title, 14., MUTED);
        center(
            ui,
            pos2(cx, middle + 10.),
            value,
            if value.len() > 12 { 16. } else { 24. },
            TEXT,
        );
        center(
            ui,
            pos2(x + [-143., 143.][i], r.bottom() - 24.),
            &stacks[i],
            16.,
            if i == q.player { MINT } else { TEXT },
        );
    }
    readout(ui, r, "situation", || {
        format!(
            "{progress}. {title}. Flop {}. You are {actor} with {}. Pot {pot}. To call {price}. {}. {}.",
            card_names(&q.board),
            card_names(&q.cards),
            stacks[0],
            stacks[1]
        )
    });
    let moves = body.with_min_y(r.bottom() + 12.);
    panel(ui, moves);
    moves.shrink2(vec2(20., (moves.height() - 232.) / 2.))
}

fn tile(r: Rect, n: usize, i: usize) -> Rect {
    let pitch = ((r.width() + 12.) / n as f32).min(282.);
    let x = r.center().x + (i as f32 - n as f32 / 2.) * pitch;
    rect(x + 6., r.top() + 45., pitch - 12., 90.)
}

pub(super) fn choose(ui: &Ui, r: Rect, line: &Line, key: impl Fn(Key) -> bool) -> Option<usize> {
    let n = line.actions.len();
    let r = r.translate(vec2(0., 21.));
    center(
        ui,
        r.center_top() + vec2(0., 11.),
        "What would you play?",
        21.,
        TEXT,
    );
    let mut choice = None;
    for (i, (name, color)) in line.actions.iter().enumerate() {
        let t = tile(r, n, i);
        let b = hit(ui, t, ("move", i));
        b.widget_info(|| {
            WidgetInfo::labeled(Role::Button, b.enabled(), format!("{}. {name}", i + 1))
        });
        let hot = b.hovered() || b.has_focus();
        ui.painter().rect_filled(
            t,
            10,
            WELL.lerp_to_gamma(*color, if hot { 0.28 } else { 0.12 }),
        );
        outline(ui, t, 10, if hot { TEXT } else { *color });
        center(
            ui,
            t.center() - vec2(0., 19.),
            &(i + 1).to_string(),
            15.,
            TEXT,
        );
        center(
            ui,
            t.center() + vec2(0., 12.),
            name,
            if name.len() > 13 { 15. } else { 20. },
            *color,
        );
        if b.clicked() || key([Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5][i]) {
            choice = Some(i);
        }
    }
    center(
        ui,
        r.center_top() + vec2(0., 172.),
        &format!("Choose a move or press 1–{n}    ·    Bets and raises show the total in bb"),
        15.,
        MUTED,
    );
    choice
}

pub(super) fn feedback(
    ui: &Ui,
    r: Rect,
    line: &Line,
    a: &drill::Answer<'_>,
    method: &str,
    last: bool,
    first: bool,
) -> bool {
    let cost = format!("{} bb EV cost", bb(a.loss));
    heading(
        ui,
        r.min + vec2(0., 11.),
        &cost,
        21.,
        if a.loss > 0. { GOLD } else { MINT },
    );
    right(
        ui,
        r.right_top() + vec2(0., 11.),
        "Cost vs best move   ·   EV from flop start   ·   Mix is how often each move is played",
        14.,
        MUTED,
    );
    for (i, ((name, color), m)) in line.actions.iter().zip(a.moves).enumerate() {
        let t = tile(r, a.moves.len(), i);
        let picked = i == a.chosen;
        let title = if picked {
            format!("You · {name}")
        } else {
            name.clone()
        };
        let ev = format!("{} bb EV", bb(m.ev.into()));
        let mix = format!("{} mix", table::frequency(m.frequency.into(), 3));
        ui.painter().rect_filled(t, 10, WELL);
        if picked {
            outline(ui, t, 10, *color);
        }
        center(
            ui,
            t.center() - vec2(0., 26.),
            &title,
            if title.len() > 17 { 14. } else { 17. },
            *color,
        );
        center(ui, t.center(), &ev, 17., TEXT);
        center(ui, t.center() + vec2(0., 25.), &mix, 14., MUTED);
        readout(ui, t, i, || format!("{title}. {ev}. {mix}"));
    }
    let best = a.moves.iter().position(|m| m.ev == a.best_ev).unwrap();
    let close = a
        .moves
        .iter()
        .filter(|m| f64::from(a.best_ev) - f64::from(m.ev) < 0.01)
        .count()
        > 1;
    let hint = if a.loss < 0.01 && close {
        "Two or more moves are within 0.01 bb of best. Use the mix as a guide.".into()
    } else if a.loss == 0. {
        "You chose the highest measured EV.".into()
    } else {
        format!("{} had the highest measured EV.", line.actions[best].0)
    };
    let sharing = match a.method {
        Method::Native => "",
        Method::Compact(info) if info.storage == Mode::Suits => " · shared suits",
        Method::Compact(_) => " · no sharing",
    };
    let info = format!(
        "{method}{sharing}   ·   Target met at iteration {}   ·   Whole-game gap {} of pot",
        a.measurement.iterations,
        table::gap(a.measurement.gap_pct)
    );
    let caution = "Rare lines can still be unreliable, even when the whole game meets its target.";
    heading(ui, r.min + vec2(0., 161.), &hint, 17., TEXT);
    label(ui, r.min + vec2(0., 191.), &info, 14., MUTED);
    label(ui, r.min + vec2(0., 214.), caution, 14., MUTED);
    readout(ui, r.with_max_x(r.right() - 180.), "feedback", || {
        format!("{cost}. EV from flop start. {hint} {info}. {caution}")
    });
    let odds = table::frequency(a.board_share * a.hand.probability, 3);
    let share = format!("Board + hand   {odds}");
    let area = rect(r.right() - 164., r.top() + 210., 164., 26.);
    center(ui, area.center(), &share, 13., MUTED);
    readout(ui, area, "odds", || {
        format!("Chance of this board and hand in the set is {odds}")
    });
    primary(
        ui,
        r.right_top() + vec2(-164., 161.),
        if last { "See results" } else { "Next deal" },
        first,
    )
}
