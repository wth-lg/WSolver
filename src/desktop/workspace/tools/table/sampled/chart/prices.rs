use super::{Profile, color, play};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::table::sampled::chart::{Chart, Conditional, Row};

fn bb(value: f64) -> String {
    if value == 0. {
        return "0.000".into();
    }
    if !(0.001..10000.).contains(&value.abs()) {
        format!("{value:.2e}")
    } else {
        format!("{value:.3}")
    }
}

fn support(ui: &Ui, r: Rect, row: &Row, v: &Conditional) {
    ui.painter().rect_filled(r, 8, WELL);
    let stats = [
        ("Share on line", play::percent(v.share, true)),
        ("Reached", row.reached.to_string()),
        ("Effective", format!("{:.1}", v.effective_samples)),
        ("Trained", format!("{}/{}", row.trained, row.combos)),
    ];
    for (i, (title, value)) in stats.into_iter().enumerate() {
        let x = r.left() + 12. + i as f32 * r.width() * 0.25;
        label(ui, pos2(x, r.top() + 15.), title, 13., MUTED);
        heading(ui, pos2(x, r.top() + 38.), value, 15., TEXT);
    }
    ui.interact(r,ui.make_persistent_id("support details"),Sense::hover()).on_hover_ui(|ui| {
        ui.label(format!("{} of {} fresh deals with these cards could reach the line. Share weights each deal by the chance of all earlier moves. Unequal weights reduce the effective count.",row.reached,row.dealt));
        ui.label(format!("In training, these cards appeared {} times. Opponents could reach the line {} times and all seats {} times.",row.training.dealt,row.training.counterfactual,row.training.reached));
    });
    readout(ui, r, "chart support", || {
        format!(
            "Share on line {}. Reached {} deals, {:.1} effective. {} of {} combinations trained.",
            play::percent(v.share, true),
            row.reached,
            v.effective_samples,
            row.trained,
            row.combos
        )
    });
}

fn note(row: &Row, v: &Conditional) -> String {
    let mut gaps = Vec::new();
    if v.prefix_fallback > 0 {
        gaps.push("earlier moves");
    }
    if v.actor_fallback > 0 {
        gaps.push(if row.training.dealt == 0 {
            "this unseen hand"
        } else if row.training.counterfactual == 0 {
            "this hand (no opponent reach)"
        } else {
            "part of this hand class"
        });
    }
    if v.suffix_fallback > 0 {
        gaps.push("later moves");
    }
    if !gaps.is_empty() {
        format!(
            "Uniform fallback for {}. Fully trained share {}.",
            gaps.join(", "),
            play::percent(v.supported_share, true)
        )
    } else if row.training.reached == 0 {
        "This hand never reached the line in training. Treat its mix with caution.".into()
    } else if row.reached == 1 {
        "Only one reached deal. Sampling error is unknown.".into()
    } else {
        "A small effective sample can make the difference unreliable. SE excludes training error."
            .into()
    }
}

pub(super) fn show(ui: &Ui, r: Rect, profile: &Profile, c: &Chart, row: &Row, compare: &mut usize) {
    let Some(v) = &row.conditional else {
        let reason = if row.combos == 0 {
            "Outside this seat’s starting range."
        } else if c.interval.accepted == 0 {
            "No fresh deals survived card overlap. Increase tries or check the ranges."
        } else if row.dealt == 0 {
            "No fresh deals for these cards. They may be blocked or simply rare."
        } else {
            "These cards were dealt but never reached this decision in the sample."
        };
        heading(ui, r.min + vec2(0., 25.), "No action values", 20., GOLD);
        paragraph(ui, r.with_min_y(r.top() + 53.), reason, TEXT);
        paragraph(
            ui,
            r.with_min_y(r.top() + 124.),
            "Try another hand. A missing price doesn’t mean zero.",
            MUTED,
        );
        return;
    };
    support(ui, r.with_max_y(r.top() + 56.), row, v);
    let node = profile.tree.node(c.node).unwrap();
    let bet = node.bets()[c.actor];
    let price = *node.bets().iter().max().unwrap();
    let stack = profile.game.stacks[c.actor] - profile.game.ante;
    let unit = f64::from(profile.game.big_blind);
    let blinds = profile.example == super::super::Example::BigBlind;
    let name = |i: usize| {
        if blinds && c.actions[i] == super::Action::Call {
            format!("Call {} bb", f64::from(price - bet) / unit)
        } else {
            play::describe(c.actions[i], bet, stack, price)
        }
    };
    let top = r.top() + 79.;
    let columns = [r.right() - 202., r.right() - 101., r.right() - 10.];
    let moves = if blinds {
        "Move"
    } else if c.actions.len() > 2 {
        "Select move (chips)"
    } else {
        "Move (chips)"
    };
    label(ui, pos2(r.left() + 10., top), moves, 14., MUTED);
    for (x, s) in columns.into_iter().zip(["Mix", "Net bb", "SE bb"]) {
        right(ui, pos2(x, top), s, 14., MUTED);
    }
    let n = c.actions.len();
    let step = ((r.height() - 217.) / n as f32).clamp(23., 49.);
    for (i, ev) in v.values.iter().enumerate() {
        let area = rect(r.left(), top + 15. + step * i as f32, r.width(), step - 3.);
        let y = area.center().y;
        let selected = n > 2 && *compare == i;
        ui.painter()
            .rect_filled(area, 6, if selected { rgb(40, 53, 73) } else { WELL });
        let action = name(i);
        heading(ui, pos2(area.left() + 10., y), &action, 14., color(c, i));
        let mix = v
            .mix
            .as_ref()
            .map(|m| play::percent(m[i], false))
            .unwrap_or_else(|| "—".into());
        let net = bb(ev.ticks / unit);
        let se = ev
            .standard_error
            .map(|s| bb(s / unit))
            .unwrap_or_else(|| "—".into());
        for (x, s) in columns.into_iter().zip([&mix, &net, &se]) {
            right(ui, pos2(x, y), s, 14., TEXT);
        }
        let text = || format!("{action}. Mix {mix}. Net {net} big blinds. Sampling error {se}.");
        if n > 2 && i > 0 {
            let response = hit(ui, area, ("compare move", i));
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, text()));
            if response.has_focus() || response.hovered() {
                outline(ui, area, 6, BLUE);
            }
            if response.clicked() {
                *compare = i;
            }
        } else {
            readout(ui, area, ("chart move", i), text);
        }
    }
    let y = top + step * n as f32 + 33.;
    if let Some(diff) = v.difference(*compare, 0) {
        let delta = diff.ticks / unit;
        let value = format!("{}{} bb", if delta > 0. { "+" } else { "" }, bb(delta));
        let pair = format!("{} vs {}   {value}", name(*compare), name(0));
        heading(ui, pos2(r.left(), y), &pair, 16., BLUE);
        let error = diff
            .standard_error
            .map(|s| bb(s / unit))
            .unwrap_or_else(|| "—".into());
        right(
            ui,
            pos2(r.right() - 10., y),
            format!("Paired SE  {error} bb"),
            14.,
            TEXT,
        );
        readout(
            ui,
            r.with_min_y(y - 12.).with_max_y(y + 12.),
            "pair",
            || format!("{pair}. Paired sampling error {error} bb."),
        );
    } else {
        heading(ui, pos2(r.left(), y), "Only one legal move", 16., TEXT);
    }
    if v.mix.is_some() && r.bottom() - y > 160. {
        paragraph(
            ui,
            rect(r.left(), y + 40., r.width(), 39.),
            "Mix shows how often this seat plays each move. Try each move on the same deals, then follow the trained strategy.",
            TEXT,
        );
    }
    if n > 2 && r.bottom() - y > 116. {
        label(
            ui,
            pos2(r.left(), y + 24.),
            format!("Select a move to compare with {}.", name(0)),
            13.,
            MUTED,
        );
    }
    let warning = v.prefix_fallback + v.actor_fallback + v.suffix_fallback > 0
        || row.training.reached == 0
        || row.reached == 1;
    paragraph(
        ui,
        r.with_min_y(r.bottom() - 80.),
        note(row, v),
        if warning { GOLD } else { MUTED },
    );
    paragraph(
        ui,
        r.with_min_y(r.bottom() - 39.),
        "Net starts before posting. SE is the standard error from hands drawn by range and random boards.",
        MUTED,
    );
}
