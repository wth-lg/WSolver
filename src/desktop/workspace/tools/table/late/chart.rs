use super::*;
use crate::desktop::model::class;

pub(super) fn color(a: Action) -> Color32 {
    match a {
        Action::Fold => rgb(129, 157, 198),
        Action::Call | Action::Check => MINT,
        Action::RaiseTo(_) => GOLD,
    }
}

pub(super) fn rate(p: f64) -> String {
    if p > 0. && p < 0.001 {
        "<0.1%".into()
    } else if p < 1. && p > 0.999 {
        ">99.9%".into()
    } else {
        format!("{:.1}%", 100. * p)
    }
}

pub(super) fn hand(i: usize) -> [u8; 2] {
    let (x, y) = ((i / 13) as u8, (i % 13) as u8);
    let suit = (i % 4) as u8;
    [
        4 * (12 - x.min(y)) + suit,
        4 * (12 - x.max(y)) + if x < y { suit } else { (suit + 2) % 4 },
    ]
}

pub(super) fn grid(
    ui: &Ui,
    r: Rect,
    c: &Chart,
    selected: &mut usize,
    focus: bool,
    pool: Option<&[bool; 169]>,
) {
    let size = (r.size() + vec2(2., 2.)) / 13.;
    let tile = |i: usize| {
        Rect::from_min_size(
            r.min + vec2((i % 13) as f32 * size.x, (i / 13) as f32 * size.y),
            size - vec2(2., 2.),
        )
    };
    let resp = hit(ui, r, "late hands");
    let hot = resp
        .hover_pos()
        .and_then(|p| (0..169).find(|&i| tile(i).contains(p)));
    if focus || resp.clicked() {
        resp.request_focus();
    }
    if resp.clicked_by(PointerButton::Primary)
        && let Some(i) = hot
    {
        *selected = i;
    }
    if resp.has_focus() {
        for (k, d) in [
            (Key::ArrowLeft, -1),
            (Key::ArrowRight, 1),
            (Key::ArrowUp, -13),
            (Key::ArrowDown, 13),
        ] {
            if ui.input_mut(|i| i.consume_key(Modifiers::NONE, k)) {
                ui.memory_mut(|m| m.move_focus(FocusDirection::None));
                *selected = selected.saturating_add_signed(d).min(168);
            }
        }
        outline(ui, r.expand(3.), 5, TEXT);
    }
    resp.widget_info(|| {
        WidgetInfo::labeled(
            Role::Button,
            true,
            format!(
                "Starting hands. {}. Use arrow keys to browse.",
                class(*selected)
            ),
        )
    });
    for (i, row) in c.classes.iter().enumerate() {
        let b = tile(i);
        let active = i == *selected;
        let eligible = pool.is_some_and(|mask| mask[i]);
        let mix = row
            .conditional
            .as_ref()
            .and_then(|x| x.mix.as_ref())
            .filter(|_| pool.is_none());
        let bg = if active {
            TEXT
        } else if Some(i) == hot {
            rgb(64, 86, 113)
        } else if eligible {
            rgb(24, 72, 72)
        } else if mix.is_none() {
            WELL
        } else {
            rgb(42, 56, 76)
        };
        ui.painter().rect_filled(b, 4, bg);
        let mut t = b;
        if let Some(mix) = mix {
            t.max.y -= b.height() * 0.24;
            let mut x = b.left();
            for (&a, &p) in c.actions.iter().zip(mix) {
                let width = b.width() * p as f32;
                if width > 0. {
                    ui.painter().rect_filled(
                        rect(x, t.bottom(), width, b.bottom() - t.bottom()),
                        0,
                        color(a),
                    );
                }
                x += width;
            }
        }
        if eligible {
            let line = rect(
                b.center().x - b.width() * 0.28,
                b.bottom() - 4.,
                b.width() * 0.56,
                2.,
            );
            ui.painter()
                .rect_filled(line, 1, if active { INK } else { MINT });
        }
        let fg = if active {
            INK
        } else if eligible {
            TEXT
        } else if mix.is_none() {
            MUTED
        } else {
            TEXT
        };
        ui.painter().text(
            t.center(),
            Align2::CENTER_CENTER,
            class(i),
            bold((size.x * 0.37).clamp(11., 16.)),
            fg,
        );
        if active {
            outline(ui, b, 4, TEXT);
        }
    }
}

pub(super) fn signed(ticks: f64) -> String {
    if ticks.abs() < 0.002 {
        "0.000".into()
    } else {
        format!("{:+.3}", ticks / 4.)
    }
}

fn inspect(ui: &Ui, r: Rect, c: &Chart, spot: &Spot, i: usize) -> Option<usize> {
    let mut next = None;
    let row = &c.classes[i];
    let cards = hand(i);
    for (n, &k) in cards.iter().enumerate() {
        card(ui, rect(r.left() + n as f32 * 48., r.top(), 43., 59.), k);
    }
    let title = class(i);
    let kind = if i % 13 == i / 13 {
        "Pocket pair"
    } else if i / 13 < i % 13 {
        "Same suit"
    } else {
        "Different suits"
    };
    heading(
        ui,
        r.min + vec2(108., 14.),
        format!("{title}   ·   {}", spot.actor()),
        23.,
        TEXT,
    );
    label(
        ui,
        r.min + vec2(108., 45.),
        format!("{kind}  ·  {} combos", row.combos),
        15.,
        MUTED,
    );
    let Some(info) = row.conditional.as_ref() else {
        paragraph(
            ui,
            r.with_min_y(r.top() + 91.),
            "No sampled deals reached this decision with that hand. Try another square.",
            GOLD,
        );
        return None;
    };
    let mut spoken = format!(
        "{} to act. {title}. Example cards, {}. {kind}. {} combinations. ",
        spot.actor(),
        card_names(&cards),
        row.combos
    );
    let top = r.top() + 91.;
    let x = r.left();
    heading(ui, pos2(x, top), "Move", 14., MUTED);
    for (dx, head) in [
        (252., "Frequency"),
        (162., "Net bb"),
        (86., "Error"),
        (10., "Next"),
    ] {
        right(ui, pos2(r.right() - dx, top), head, 14., MUTED);
    }
    let mut widest = 0_f64;
    for (j, &a) in c.actions.iter().enumerate() {
        let y = top + 39. + j as f32 * 50.;
        let line = rect(x, y - 21., r.width(), 42.);
        let m = &spot.moves[j];
        let move_name = &m.text;
        let response = m.next.map(|to| {
            let resp = hit(ui, line, ("next actor", spot.node, to));
            if resp.clicked() {
                next = Some(to);
            }
            resp
        });
        let hot = response
            .as_ref()
            .is_some_and(|r| r.hovered() || r.has_focus());
        ui.painter()
            .rect_filled(line, 7, if hot { rgb(43, 57, 77) } else { WELL });
        if hot {
            outline(ui, line, 7, TEXT);
        }
        let end = line.right_center() - vec2(11., 0.);
        if m.next.is_some() {
            right(ui, end - vec2(16., 0.), &m.then, 15., BLUE);
            let stroke = Stroke::new(1.8, BLUE);
            ui.painter()
                .line_segment([end - vec2(10., 0.), end], stroke);
            for dy in [-5., 5.] {
                ui.painter().line_segment([end - vec2(5., dy), end], stroke);
            }
        } else {
            right(ui, end, &m.then, 15., MUTED);
        }
        heading(ui, pos2(x + 11., y), move_name, 16., color(a));
        let mix = info.mix.as_ref().map_or_else(|| "—".into(), |m| rate(m[j]));
        if let Some(m) = &info.mix {
            let track = rect(line.left() + 6., line.bottom() - 4., line.width() - 12., 3.);
            ui.painter().rect_filled(track, 1, LINE);
            if m[j] > 0. {
                ui.painter().rect_filled(
                    track.with_max_x(track.left() + track.width() * m[j] as f32),
                    1,
                    color(a),
                );
            }
        }
        let value = info.values[j];
        let net = signed(value.ticks);
        let error = value
            .standard_error
            .map_or_else(|| "—".into(), |e| format!("±{:.3}", e / 4.));
        for (dx, text, col) in [(252., &mix, TEXT), (162., &net, TEXT), (86., &error, MUTED)] {
            right(ui, pos2(r.right() - dx, y), text, 16., col);
        }
        let bounds = c.continuation(i, j).unwrap();
        widest = widest.max((value.ticks - bounds.low).max(bounds.high - value.ticks) / 4.);
        let say = format!(
            "{move_name} {mix}, net {net} big blinds, one standard error {error}. Next, {}. ",
            m.then
        );
        if let Some(resp) = response {
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, resp.enabled(), &say));
        }
        spoken += &say;
    }
    let y = top + 39. + c.actions.len() as f32 * 50.;
    let rare = info.share < 0.0001;
    let share = if rare {
        "<0.01%".into()
    } else {
        format!("{:.2}%", info.share * 100.)
    };
    let support = format!(
        "{:.0} effective deals   ·   {share} of hands here",
        info.effective_samples
    );
    label(ui, pos2(x, y), &support, 15., TEXT);
    let coverage = format!(
        "Training dealt this class {} times. Opponents could reach this spot {} times. Everyone could reach it {} times. The effective count above accounts for how likely the earlier moves were on fresh deals.",
        row.training.dealt, row.training.counterfactual, row.training.reached
    );
    ui.interact(
        rect(x, y - 12., r.width(), 24.),
        ui.make_persistent_id("deal support"),
        Sense::hover(),
    )
    .on_hover_text(&coverage);
    spoken += &coverage;
    let note = if info.mix.is_none() || info.prefix_fallback > 0 {
        "Some hands on this line had no training data. Treat the prices as exploratory.".to_string()
    } else if rare {
        format!(
            "This hand almost never gets here. Treat its mix with care. Later untrained moves can shift prices by up to {:.3} bb.",
            (widest * 1000.).ceil() / 1000.
        )
    } else if info.effective_samples < 100. {
        "Very few effective deals. The estimates may change considerably.".into()
    } else if widest > 0. {
        format!(
            "Changing untrained later moves shifts these estimates by at most {:.3} bb on this sample.",
            (widest * 1000.).ceil() / 1000.
        )
    } else {
        "Every observed continuation has training data.".into()
    };
    let col = if rare
        || info.mix.is_none()
        || info.effective_samples < 100.
        || info.prefix_fallback > 0
        || widest > 0.1
    {
        GOLD
    } else {
        MUTED
    };
    paragraph(ui, r.with_min_y(y + 21.), &note, col);
    let tip = if spot.moves.iter().any(|m| m.then == "Flop") {
        "Select a Flop arrow to study one board. The chart above averages over many boards."
    } else if spot.moves.iter().any(|m| m.next.is_some()) {
        "Select a row with an arrow to see the next player's range. The cards illustrate that seat’s hand class."
    } else {
        "This is the last preflop decision. Prices include flop play when two or more players stay in."
    };
    paragraph(ui, r.with_min_y(r.bottom() - 101.), tip, BLUE);
    let explain = "Net includes blinds you posted. Error shows one standard error from fresh deals. Small differences can be noise.";
    paragraph(ui, r.with_min_y(r.bottom() - 56.), explain, MUTED);
    readout(ui, r, "decision summary", || {
        format!("{spoken} {support}. {note} {tip} {explain}")
    });
    next
}

pub(super) fn show(
    ui: &Ui,
    r: Rect,
    gap: f32,
    c: &Chart,
    spot: &Spot,
    selected: &mut usize,
    focus: bool,
) -> Option<usize> {
    let grid_area = r.with_max_x(r.left() + r.width() * 0.49);
    let detail = r.with_min_x(grid_area.right() + gap);
    panel(ui, grid_area);
    panel(ui, detail);
    let a = grid_area.shrink(16.);
    let b = detail.shrink(19.);
    let size = if a.width() < 501. { 15. } else { 17. };
    heading(ui, a.min + vec2(0., 13.), &spot.line, size, TEXT);
    readout(ui, a.with_max_y(a.top() + 30.), "prior moves", || {
        spot.line.clone()
    });
    if let Some(prev) = spot.back
        && button(
            ui,
            rect(a.right() - 104., a.top() - 4., 104., 34.),
            "Step back",
            None,
        )
    {
        return Some(prev);
    }
    grid(
        ui,
        a.with_min_y(a.top() + 42.).with_max_y(a.bottom() - 62.),
        c,
        selected,
        focus,
        None,
    );
    let mut x = a.left() + 108.;
    let y = a.bottom() - 35.;
    if let Some(mix) = c.total.conditional.as_ref().and_then(|v| v.mix.as_ref()) {
        heading(ui, pos2(a.left(), y), "Whole range", 14., MUTED);
        let mut summary = "Whole range. ".to_string();
        for ((&act, m), &p) in c.actions.iter().zip(&spot.moves).zip(mix) {
            let text = format!("{}  {}", m.text.split_whitespace().next().unwrap(), rate(p));
            heading(ui, pos2(x, y), text, 14., color(act));
            summary += &format!("{} {}. ", m.text, rate(p));
            x += (a.width() - 108.) / c.actions.len() as f32;
        }
        readout(
            ui,
            rect(a.left(), y - 12., a.width(), 24.),
            "whole range",
            || summary.clone(),
        );
    }
    label(
        ui,
        a.left_bottom() - vec2(0., 8.),
        "Arrow keys to browse   ·   s suited, o offsuit   ·   No bar means no mix",
        13.,
        MUTED,
    );
    inspect(ui, b, c, spot, *selected)
}
