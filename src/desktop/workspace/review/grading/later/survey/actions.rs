use super::*;

fn radio(ui: &Ui, area: Rect, label: &str, active: bool) -> bool {
    let b = button_response(ui, area, label, active.then_some(MINT));
    b.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, active, label));
    b.clicked() && !active && !repeating(ui)
}

pub(super) fn controls(
    ui: &mut Ui,
    p: Pos2,
    grade: &Analysis,
    goal: Goal,
    survey: &mut Survey,
    best: &mut bool,
) -> (Kind, f32) {
    let d = &grade.decision;
    let Grade::Graded {
        actions,
        observed_index,
        ..
    } = &grade.grade
    else {
        unreachable!("only graded decisions have a comparison")
    };
    let at = |x, y| p + vec2(x, y);
    heading(ui, at(0., 17.), "All methods", 23., TEXT);
    let parse = |s: &String| parse_card(s).expect("graded card");
    let hand = d.hero_cards.each_ref().map(parse);
    let board = d.board.iter().map(parse).collect::<Vec<_>>();
    for (x, cards) in [(157., hand.as_slice()), (231., board.as_slice())] {
        for (i, c) in cards.iter().enumerate() {
            card(ui, rect(p.x + x + 30. * i as f32, p.y, 26., 35.), *c);
        }
    }
    let pot = format!(
        "{:?}  ·  Pot {} bb",
        d.street,
        chips(d.pot_before_bb as f32)
    );
    let target = format!("Target {}% of pot", goal.percent(grade));
    fit(ui, rect(p.x + 391., p.y - 2., 170., 19.), &pot, 14., TEXT);
    fit(
        ui,
        rect(p.x + 391., p.y + 17., 170., 19.),
        &target,
        14.,
        MINT,
    );
    readout(ui, rect(p.x, p.y, 560., 36.), "survey title", || {
        format!(
            "All methods. {pot}. Your hand, {}. Board, {}. Same ranges and sizes. {target}. No rake.",
            card_names(&hand),
            card_names(&board)
        )
    });

    let selected = survey.action.unwrap_or(*observed_index);
    let width = 571. / actions.len() as f32;
    for (i, m) in actions.iter().enumerate() {
        let mut title = retry::action(m.kind, m.to_bb, d.observed.to_call_bb);
        if i == *observed_index {
            title.push_str(" · Recorded");
        }
        let area = rect(p.x + i as f32 * width, p.y + 44., width - 10., 32.);
        if radio(ui, area, &title, i == selected) {
            survey.action = Some(i);
            ui.ctx().request_discard("Price another move");
        }
    }
    for (x, w, title, is_best) in [
        (571., 161., "Average play", false),
        (744., 156., "Best later play", true),
    ] {
        let area = rect(p.x + x, p.y + 44., w, 32.);
        if radio(ui, area, title, *best == is_best) {
            *best = is_best;
            ui.ctx().request_discard("Change the continuation rule");
        }
    }
    let choice = &actions[survey.action.unwrap_or(*observed_index)];
    (choice.kind, choice.to_bb)
}

pub(super) fn change_goal(ui: &Ui, area: Rect, percent: f64, cached: bool) -> bool {
    let (label, help) = if cached {
        (
            format!("Show all at {percent}%"),
            "Show the saved rows without running another solve.",
        )
    } else {
        (
            format!("Check all at {percent}%"),
            "Run missing methods in order with the same round and time limits. Stop to keep completed rows.",
        )
    };
    let b = button_response(ui, area, &label, None);
    b.widget_info(|| WidgetInfo::labeled(Role::Button, true, &label));
    b.on_hover_text(help).clicked() && !repeating(ui)
}
