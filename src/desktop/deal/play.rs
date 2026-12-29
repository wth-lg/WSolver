use super::*;
use crate::desktop::model::{chips, display_chips};
use wsolver::reports::flops::strategy::drill;
use wsolver::{navigation::Method, postflop::sharing::Mode};

fn center(ui: &Ui, p: Pos2, text: &str, size: f32, color: Color32) {
    ui.painter()
        .text(p, Align2::CENTER_CENTER, text, bold(size), color);
}

pub(in crate::desktop) fn felt(
    ui: &Ui,
    body: Rect,
    line: &Line,
    q: &drill::Question<'_>,
    progress: &str,
) -> Rect {
    let h = (body.height() * 0.47).min(337.);
    let r = body.with_max_y(body.top() + h);
    ui.painter().rect_filled(r, 16, rgb(18, 48, 52));
    outline(ui, r, 16, rgb(36, 78, 81));
    let y = r.top();
    let x = r.center().x;
    let header = r.shrink2(vec2(24., 7.)).with_max_y(y + 36.);
    let title = format!("{}     ·     {}", line.actor, line.title);
    fit(ui, header, &title, 17., MINT);
    fit(
        ui,
        header.translate(vec2(0., 29.)),
        &line.receipt,
        18.,
        TEXT,
    );
    ui.painter()
        .hline(header.x_range(), y + 73., Stroke::new(1., rgb(41, 80, 82)));
    let height = (h - 130.).min(144.);
    let pitch = height * 0.7 + 8.;
    let middle = r.center().y + 43.;
    let actor = line.seats[q.player];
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
    for (i, seat) in line.seats.iter().enumerate() {
        let cx = r.left() + r.width() * [0.125, 0.875][i];
        let you = i == q.player;
        let title = if you {
            format!("YOU   ·   {seat}")
        } else {
            seat.to_string()
        };
        center(
            ui,
            pos2(cx, middle - 32.),
            &title,
            15.,
            if you { MINT } else { MUTED },
        );
        center(
            ui,
            pos2(cx, middle),
            &format!("{} bb paid", chips(line.paid[i])),
            18.,
            TEXT,
        );
        center(
            ui,
            pos2(cx, middle + 28.),
            &format!("{} bb behind", display_chips(q.behind[i])),
            15.,
            MUTED,
        );
    }
    readout(ui, r, "situation", || {
        let other = 1 - q.player;
        format!(
            "{progress}. {title}. {}. Flop {}. You are {actor} with {}. {} paid {} bb and has {} bb behind.",
            line.receipt,
            card_names(&q.board),
            card_names(&q.cards),
            line.seats[other],
            chips(line.paid[other]),
            display_chips(q.behind[other])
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

pub(in crate::desktop) fn choose(
    ui: &Ui,
    r: Rect,
    line: &Line,
    key: impl Fn(Key) -> bool,
) -> Option<usize> {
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
    for (i, a) in line.actions.iter().enumerate() {
        let t = tile(r, n, i);
        let b = hit(ui, t, ("move", i));
        b.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                b.enabled(),
                format!("{}. {}. {}", i + 1, a.name, a.payment),
            )
        });
        let hot = b.hovered() || b.has_focus();
        ui.painter().rect_filled(
            t,
            10,
            WELL.lerp_to_gamma(a.color, if hot { 0.28 } else { 0.12 }),
        );
        outline(ui, t, 10, if hot { TEXT } else { a.color });
        center(
            ui,
            t.center() - vec2(0., 27.),
            &(i + 1).to_string(),
            15.,
            TEXT,
        );
        center(
            ui,
            t.center(),
            &a.name,
            if a.name.len() > 11 { 15. } else { 20. },
            a.color,
        );
        center(ui, t.center() + vec2(0., 27.), &a.payment, 14., TEXT);
        if b.clicked() || key([Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5][i]) {
            choice = Some(i);
        }
    }
    center(
        ui,
        r.center_top() + vec2(0., 172.),
        &format!("Choose a move or press 1–{n}    ·    Pay now shows what you add to the pot."),
        15.,
        MUTED,
    );
    choice
}

pub(in crate::desktop) struct Feedback<'a> {
    pub method: &'a str,
    pub rotation: Option<(usize, usize)>,
    pub last: bool,
    pub first: bool,
}

pub(in crate::desktop) fn feedback(
    ui: &Ui,
    r: Rect,
    line: &Line,
    a: &drill::Answer<'_>,
    Feedback {
        method,
        rotation,
        last,
        first,
    }: Feedback<'_>,
) -> bool {
    let cost = format!("{} bb EV cost", bb(a.loss));
    let basis = "Cost vs best measured move   ·   EV from flop start includes chips already paid";
    heading(
        ui,
        r.min + vec2(0., 11.),
        &cost,
        21.,
        if a.loss > 0. { GOLD } else { MINT },
    );
    right(ui, r.right_top() + vec2(0., 11.), basis, 14., MUTED);
    for (i, (action, m)) in line.actions.iter().zip(a.moves).enumerate() {
        let t = tile(r, a.moves.len(), i);
        let picked = i == a.chosen;
        let title = if picked {
            format!("You · {}", action.name)
        } else {
            action.name.clone()
        };
        let ev = format!("{} bb EV", bb(m.ev.into()));
        let mix = format!("{} mix", frequency(m.frequency.into()));
        ui.painter().rect_filled(t, 10, WELL);
        if picked {
            outline(ui, t, 10, action.color);
        }
        center(
            ui,
            t.center() - vec2(0., 31.),
            &title,
            if title.len() > 17 { 13. } else { 17. },
            action.color,
        );
        center(ui, t.center() - vec2(0., 10.), &action.payment, 14., MUTED);
        center(ui, t.center() + vec2(0., 11.), &ev, 16., TEXT);
        center(ui, t.center() + vec2(0., 31.), &mix, 14., MUTED);
        readout(ui, t, i, || {
            format!("{title}. {}. {ev}. {mix}", action.payment)
        });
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
        format!("{} had the highest measured EV.", line.actions[best].name)
    };
    let sharing = match a.method {
        Method::Native => "",
        Method::Compact(info) if info.storage == Mode::Suits => " · shared suits",
        Method::Compact(_) => " · no sharing",
    };
    let info = format!(
        "{method}{sharing}   ·   Target met at iteration {}   ·   Whole-game gap {} of pot",
        a.measurement.iterations,
        gap(a.measurement.gap_pct)
    );
    let draws = if let Some((count, total)) = rotation {
        format!(
            "Rotation    ·    This flop appears in {count} of {total} deals    ·    Hand share on this flop {}",
            percent(a.hand.probability)
        )
    } else {
        format!(
            "Share of draws in this set    ·    Board {}    ·    Board + hand {}",
            percent(a.board_share),
            percent(a.board_share * a.hand.probability)
        )
    };
    let caution =
        "Mix shows how often this hand plays each move. Rare lines can still be unreliable.";
    heading(ui, r.min + vec2(0., 156.), &hint, 17., TEXT);
    label(ui, r.min + vec2(0., 181.), &draws, 15., MINT);
    label(ui, r.min + vec2(0., 205.), &info, 14., MUTED);
    label(ui, r.min + vec2(0., 226.), caution, 14., MUTED);
    readout(ui, r.with_max_x(r.right() - 180.), "feedback", || {
        format!("{cost}. {basis}. {hint} {draws}. {info}. {caution}")
    });
    center(ui, r.right_top() + vec2(-82., 224.), "Press N", 13., MUTED);
    primary(
        ui,
        r.right_top() + vec2(-164., 161.),
        if last { "See results" } else { "Next deal" },
        first,
    )
}
