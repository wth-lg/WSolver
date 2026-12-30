use super::*;

pub(super) fn question(
    ui: &Ui,
    area: Rect,
    gap: f32,
    s: &Study,
    q: Prompt,
    d: &Drill,
    focus: bool,
) -> Turn {
    let left = area.with_max_x(area.left() + area.width() * 0.46);
    let right = area.with_min_x(left.right() + gap);
    panel(ui, left);
    panel(ui, right);
    let spot = s.decision(q.node);
    situation(ui, left.shrink(21.), s, q, spot);
    let r = right.shrink(23.);
    if let Some(a) = d.feedback() {
        feedback(ui, r, s, q, a, d.position() + 1 == d.count(), focus)
    } else {
        ask(ui, r, spot, &s.prices.chart(q.node).unwrap().actions, focus)
    }
}

fn situation(ui: &Ui, r: Rect, s: &Study, q: Prompt, spot: &Spot) {
    let n = s.policy.tree().node(q.node).unwrap();
    let cards = chart::hand(q.class);
    let hand = class(q.class);
    for (i, c) in cards.iter().enumerate() {
        card(ui, rect(r.left() + i as f32 * 65., r.top(), 58., 81.), *c);
    }
    let title = format!("{}   ·   {hand}", spot.actor());
    let paid = n.committed()[q.actor] as f64 / 4.;
    let status = format!("{paid} bb in   ·   {} bb left", 100. - paid);
    heading(ui, r.min + vec2(144., 21.), &title, 22., TEXT);
    label(ui, r.min + vec2(144., 56.), &status, 16., MUTED);
    setup::table(
        ui,
        r.with_min_y(r.top() + 110.).with_max_y(r.bottom() - 80.),
        spot.seat,
        Some(n),
    );
    let caption = "100 bb cash   ·   No rake   ·   Three early folds";
    label(ui, r.left_bottom() - vec2(0., 39.), caption, 15., MUTED);
    heading(ui, r.left_bottom() - vec2(0., 11.), &spot.line, 16., TEXT);
    readout(ui, r, "table situation", || {
        format!(
            "{title}. {}. {status}. {caption}. {}. Pot {} big blinds.",
            card_names(&cards),
            spot.line,
            spot.pot
        )
    });
}

fn ask(ui: &Ui, r: Rect, spot: &Spot, actions: &[Action], focus: bool) -> Turn {
    let prompt = "What would you do?";
    heading(ui, r.min + vec2(0., 16.), prompt, 25., TEXT);
    let note = if let Some(j) = actions.iter().position(|&a| a == Action::Call) {
        let tail = if actions.iter().any(|a| matches!(a, Action::RaiseTo(_))) {
            "A raise includes chips you already put in."
        } else {
            "This model allows no more raises before the flop."
        };
        format!(
            "{} to stay in. The pot is {} bb. {tail}",
            spot.moves[j].text, spot.pot
        )
    } else {
        format!(
            "The pot is {} bb. In this game you can open to 2.5 bb or fold.",
            spot.pot
        )
    };
    paragraph(ui, r.with_min_y(r.top() + 53.), &note, TEXT);
    let bottom = "Pick a move or press its number. Your score counts matches with two separate training runs. Practice hands are selected for variety.";
    paragraph(ui, r.with_min_y(r.bottom() - 77.), bottom, MUTED);
    readout(ui, r, "question", || format!("{prompt} {note} {bottom}"));
    let keys = [Key::Num1, Key::Num2, Key::Num3];
    let step = ((r.height() - 218.) / 3.).clamp(68., 92.);
    for (j, m) in spot.moves.iter().enumerate() {
        let b = rect(
            r.left(),
            r.top() + 117. + j as f32 * step,
            r.width(),
            step - 12.,
        );
        let text = format!("{}     {}", j + 1, m.text);
        let pressed = can_focus(ui)
            && ui.input(|input| {
                input.events.iter().any(|event| match event {
                    Event::Key {
                        key,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                        ..
                    } => *key == keys[j],
                    _ => false,
                })
            });
        if action(ui, b, &text, focus && j == 0, None) || pressed {
            return Turn::Pick(j);
        }
    }
    Turn::Stay
}

fn feedback(ui: &Ui, r: Rect, s: &Study, q: Prompt, a: Answer, last: bool, focus: bool) -> Turn {
    let spot = s.decision(q.node);
    let c = s.prices.chart(q.node).unwrap();
    let data = c.classes[q.class].conditional.as_ref().unwrap();
    let best = a.exercise.column;
    let (title, col) = if a.matched() {
        ("Both runs agree with you", MINT)
    } else {
        ("A different move led both times", GOLD)
    };
    heading(ui, r.min + vec2(0., 15.), title, 23., col);
    let row_y = r.top() + 61.;
    heading(ui, pos2(r.left(), row_y), "Move", 14., MUTED);
    right(
        ui,
        pos2(r.right() - 9., row_y),
        "Net bb   ·   First run",
        14.,
        MUTED,
    );
    let mut spoken = format!("{title}. First run net values in big blinds.");
    for (j, m) in spot.moves.iter().enumerate() {
        let y = row_y + 40. + j as f32 * 50.;
        let b = rect(r.left(), y - 21., r.width(), 42.);
        ui.painter().rect_filled(b, 7, WELL);
        let (tag, color) = match (j == best, j == a.picked) {
            (true, true) => ("You + model", MINT),
            (true, false) => ("Model", MINT),
            (false, true) => ("You", GOLD),
            _ => ("", MUTED),
        };
        let value = chart::signed(data.values[j].ticks);
        heading(ui, pos2(r.left() + 12., y), &m.text, 16., TEXT);
        label(ui, pos2(r.left() + 166., y), tag, 15., color);
        right(ui, pos2(r.right() - 10., y), &value, 16., color);
        spoken += &format!(" {} {tag} {value}.", m.text);
    }
    let line = comparison(s, a);
    let method = format!(
        "Both runs chose this move at least {:.0}% of the time. {}",
        (a.exercise.frequency * 100.).floor(),
        if a.matched() {
            "Compare answer shows how close the next best move was in run one."
        } else {
            "Compare answer shows the difference from your move in both runs."
        }
    );
    let y = row_y + 40. + spot.moves.len() as f32 * 50. + 3.;
    paragraph(ui, r.with_min_y(y), &line, TEXT);
    paragraph(ui, r.with_min_y(y + 60.), &method, MUTED);
    readout(ui, r, "answer", || format!("{spoken} {line} {method}"));
    let b = r.with_min_y(r.bottom() - 46.);
    if action(
        ui,
        b.with_min_x(b.center().x + 6.),
        if last { "See results" } else { "Next hand" },
        focus,
        Some(MINT),
    ) {
        return Turn::Next;
    }
    if button(ui, b.with_max_x(b.center().x - 6.), "Review chart", None) {
        return Turn::Review(q);
    }
    Turn::Stay
}

pub(super) fn contrast(s: &Study, a: Answer) -> [usize; 2] {
    let e = a.exercise;
    let c = s.prices.chart(e.node).unwrap();
    let data = c.classes[e.class].conditional.as_ref().unwrap();
    let best = e.column;
    let other = if a.matched() {
        (0..c.actions.len())
            .filter(|&j| j != best)
            .max_by(|&i, &j| data.values[i].ticks.total_cmp(&data.values[j].ticks))
            .unwrap()
    } else {
        a.picked
    };
    [best, other]
}
pub(super) fn comparison(s: &Study, a: Answer) -> String {
    let e = a.exercise;
    let [best, other] = contrast(s, a);
    let c = s.prices.chart(e.node).unwrap();
    let data = c.classes[e.class].conditional.as_ref().unwrap();
    let n = s.policy.tree().node(e.node).unwrap();
    let word = |i: usize| match c.actions[i] {
        Action::Fold => "Folding".to_string(),
        Action::Check => "Checking".to_string(),
        Action::Call => {
            let after = n.play(e.actor, Action::Call).unwrap();
            let cost = (after.committed()[e.actor] - n.committed()[e.actor]) as f64 / 4.;
            format!("Calling {cost} bb")
        }
        Action::RaiseTo(10) => "Opening to 2.5 bb".to_string(),
        Action::RaiseTo(t) => format!("Raising to {} bb", t as f64 / 4.),
    };
    let diff = data.difference(best, other).unwrap();
    format!(
        "{} was worth {:.3} bb more than {} in the first run. One standard error of the difference was {:.3} bb.",
        word(best),
        diff.ticks / 4.,
        word(other).to_lowercase(),
        diff.standard_error.unwrap() / 4.
    )
}
