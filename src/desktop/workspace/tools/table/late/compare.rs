//! Compare a selected hand with the other run already used by Practice.
mod edge;
mod map;
use super::*;
use crate::desktop::model::class;
use late::practice::{Exercise, Skip};
pub(super) use map::Layer;

impl Study {
    pub(super) fn compare(
        &mut self,
        ui: &Ui,
        row: Rect,
        area: Rect,
        gap: f32,
        focus: &mut bool,
    ) -> bool {
        let escape = can_focus(ui) && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape));
        if escape && self.pair.take().is_some() {
            *focus = true;
            ui.ctx().request_discard("Return to hand prices");
            return false;
        }
        if escape {
            self.practice.stop();
        }
        if self.practice.running(
            ui,
            row,
            area,
            "Training a second strategy…",
            "Checking 14 decisions and 169 starting hands on fresh deals",
        ) {
            *focus = true;
            return false;
        }
        if escape
            || button(
                ui,
                row.with_min_x(row.right() - 146.),
                "Back to chart",
                None,
            )
        {
            return true;
        }
        let on = *focus && can_focus(ui) && !ui.input(|i| i.key_down(Key::Escape));
        if on {
            *focus = false;
        }
        let Screen::Ready(round) = &self.practice else {
            panel(ui, area);
            let s = match &self.practice {
                Screen::Error(e) if !e.starts_with("Stopped.") => e.as_str(),
                _ => "Comparison stopped. Your chart is safe.",
            };
            let body = area.shrink(24.);
            paragraph(ui, body, s, GOLD);
            readout(ui, body, "comparison stopped", || s.into());
            if on {
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Retry comparison")));
            }
            if button(
                ui,
                rect(body.left(), body.top() + 62., 186., 42.),
                "Retry comparison",
                Some(MINT),
            ) {
                self.start_drill();
                *focus = true;
            }
            return false;
        };
        let spot = self.current();
        let charts = [
            self.prices.chart(spot.node).unwrap(),
            round.prices.chart(spot.node).unwrap(),
        ];
        let title = format!(
            "Compare runs    ·    {}    ·    Pot {} bb",
            spot.actor(),
            spot.pot
        );
        heading(ui, row.left_center(), &title, 19., TEXT);
        readout(
            ui,
            row.with_max_x(row.right() - 495.),
            "compare title",
            || title.clone(),
        );
        let map = area.with_max_x(area.left() + area.width() * 0.40);
        let details = area.with_min_x(map.right() + gap);
        panel(ui, map);
        panel(ui, details);
        let r = map.shrink(16.);
        let mut selected = self.selected;
        let mut layer = self.layer;
        layer.show(ui, r, charts, &mut selected, on);
        let mut pair = self.pair;
        let label = if pair.is_some() {
            "Show prices"
        } else {
            "Compare moves"
        };
        if button(
            ui,
            rect(row.right() - 317., row.top(), 162., row.height()),
            label,
            None,
        ) {
            let n = charts[0].actions.len();
            pair = pair.is_none().then_some([n - 1, n - 2]);
            *focus = true;
            ui.ctx().request_discard("Inspect move difference");
        }
        let body = details.shrink(18.);
        self.pair = if let Some(pair) = pair {
            Some(edge::show(ui, body, spot, charts, selected, pair))
        } else {
            show(ui, body, spot, charts, selected);
            None
        };
        self.selected = selected;
        self.layer = layer;
        false
    }
}

fn qualifies(checks: [Result<Exercise, Skip>; 2]) -> bool {
    matches!(checks,[Ok(a),Ok(b)] if a.column==b.column)
}

fn check(x: Result<Exercise, Skip>, s: &Spot) -> String {
    match x {
        Ok(e) => format!(
            "{} leads by {:.3} bb after adjustments.",
            s.moves[e.column].text,
            e.margin / 4.
        ),
        Err(Skip::OffPath) => "No pricing deals reached this hand.".into(),
        Err(Skip::Unavailable) => "Not enough data to compare the moves.".into(),
        Err(Skip::Untrained) => "An earlier move or this player lacked training data.".into(),
        Err(Skip::FewTraining) => "Fewer than 64 training deals reached this hand.".into(),
        Err(Skip::FewPricing) => "Fewer than 100 effective deals to price these moves.".into(),
        Err(Skip::Rare) => "Under 0.1% of this range. Too rare for the drill.".into(),
        Err(Skip::Mixed) => "The strategy mixes. No move reaches 80%.".into(),
        Err(Skip::InsufficientEdge {
            column,
            rival,
            margin,
        }) => format!(
            "Adjusted lead of {} over {} is {} bb.",
            s.moves[column].text,
            s.moves[rival].text,
            chart::signed(margin)
        ),
    }
}

fn show(ui: &Ui, r: Rect, spot: &Spot, charts: [&Chart; 2], i: usize) {
    let x = r.left();
    let y = r.top();
    let cards = chart::hand(i);
    for (j, &k) in cards.iter().enumerate() {
        card(ui, rect(x + 44. * j as f32, y, 39., 54.), k);
    }
    let checks = charts.map(|c| c.practice_check(i));
    let included = qualifies(checks);
    let title = format!(
        "{}    ·    {}",
        class(i),
        if included {
            "In the practice pool"
        } else {
            "Study only"
        }
    );
    heading(
        ui,
        pos2(x + 98., y + 12.),
        &title,
        21.,
        if included { MINT } else { TEXT },
    );
    label(ui, pos2(x + 98., y + 42.), &spot.line, 15., MUTED);
    let mut say = format!(
        "{title}. Example cards {}. {}. ",
        card_names(&cards),
        spot.line
    );
    let cut = x + 132.;
    let width = (r.right() - cut) / 2.;
    let stride = ((r.height() - 323.) / charts[0].actions.len() as f32).clamp(34., 62.);
    let first = y + 119.;
    let end = first + stride * charts[0].actions.len() as f32;
    heading(ui, pos2(x, y + 87.), "Move", 15., MUTED);
    for (j, m) in spot.moves.iter().enumerate() {
        let b = rect(x, first + j as f32 * stride, r.width(), stride - 4.);
        ui.painter().rect_filled(b, 6, WELL);
        heading(
            ui,
            b.left_center() + vec2(10., 0.),
            &m.text,
            15.,
            chart::color(charts[0].actions[j]),
        );
    }
    for (run, c) in charts.iter().enumerate() {
        let a = cut + run as f32 * width;
        let right_x = a + width - 12.;
        let row = &c.classes[i];
        let q = row.conditional.as_ref();
        let label_run = if run == 0 { "First run" } else { "Second run" };
        let accent = if run == 0 { MINT } else { BLUE };
        heading(ui, pos2(a + 10., y + 73.), label_run, 15., accent);
        right(ui, pos2(a + width * 0.46, y + 96.), "Play", 14., MUTED);
        right(ui, pos2(right_x, y + 96.), "Net bb", 14., MUTED);
        say += &format!("{label_run}. ");
        for (j, m) in spot.moves.iter().enumerate() {
            let h = first + j as f32 * stride + (stride - 4.) * 0.5;
            let f = q
                .and_then(|v| v.mix.as_ref())
                .map_or_else(|| "—".into(), |m| chart::rate(m[j]));
            let net = q.map_or_else(|| "—".into(), |v| chart::signed(v.values[j].ticks));
            right(ui, pos2(a + width * 0.46, h), &f, 15., TEXT);
            right(ui, pos2(right_x, h), &net, 16., TEXT);
            say += &format!("{} {f}, net {net} big blinds. ", m.text);
        }
        let spacing = ((r.bottom() - end - 69.) / 2.).clamp(62., 90.);
        let line = rect(x, end + 10. + spacing * run as f32, r.width(), spacing - 4.);
        let counts = q.map_or_else(
            || "No estimate".to_owned(),
            |v| {
                format!(
                    "{} training deals   ·   {:.0} effective pricing deals",
                    row.training.reached, v.effective_samples
                )
            },
        );
        let why = check(checks[run], spot);
        heading(ui, line.min + vec2(0., 11.), label_run, 15., accent);
        right(ui, line.right_top() + vec2(0., 11.), &counts, 14., MUTED);
        paragraph(ui, line.with_min_y(line.top() + 24.), &why, TEXT);
        say += &format!("{counts}. {why} ");
    }
    let tip = "Practice needs the same move to reach 80% play and lead by over 0.05 bb twice. We subtract three standard errors and allow for missing later play. Net includes posted blinds.";
    paragraph(ui, r.with_min_y(r.bottom() - 54.), tip, MUTED);
    readout(ui, r, "two fresh runs", || format!("{say}{tip}"));
}
