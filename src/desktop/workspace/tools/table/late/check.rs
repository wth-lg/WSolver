//! Score one frozen response at a time on the same deals as the original.
use super::*;
use late::evaluate::{Evaluation, RECOMMENDED};

fn count(n: u32) -> String {
    let mut s = n.to_string();
    let mut end = s.len();
    while end > 3 {
        end -= 3;
        s.insert(end, ',');
    }
    s
}

impl Study {
    pub fn start_check(&mut self) {
        if !matches!(self.check, Screen::Ready(_) | Screen::Running(_)) {
            let p = self.policy.clone();
            self.check = Screen::launch(move |flag| {
                p.evaluate(RECOMMENDED, flag)?
                    .ok_or_else(|| "Check stopped.".to_string())
            });
        }
    }
    pub fn show_check(
        &mut self,
        ui: &Ui,
        row: Rect,
        area: Rect,
        gap: f32,
        focus: &mut bool,
    ) -> bool {
        if self.check.running(
            ui,
            row,
            area,
            "Checking all three seats…",
            &format!(
                "Fitting responses on {} deals, then testing them on {} new deals",
                count(RECOMMENDED.fit),
                count(RECOMMENDED.test)
            ),
        ) {
            *focus = true;
            return false;
        }
        let title = "Back to chart";
        if *focus && can_focus(ui) {
            *focus = false;
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(title)));
        }
        if button(ui, row.with_min_x(row.right() - 146.), title, None)
            || (can_focus(ui) && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)))
        {
            return true;
        }
        heading(
            ui,
            row.left_center(),
            "What if one player changes strategy?",
            19.,
            TEXT,
        );
        if let Screen::Ready(report) = &self.check {
            let summary = format!(
                "{} to fit   ·   {} new test deals",
                count(RECOMMENDED.fit),
                count(RECOMMENDED.test)
            );
            right(
                ui,
                row.right_center() - vec2(169., 0.),
                &summary,
                15.,
                MUTED,
            );
            readout(
                ui,
                row.with_max_x(row.right() - 158.),
                "check sample",
                || summary.clone(),
            );
            let top = area.with_max_y(area.top() + area.height() * 0.51);
            let lower = area.with_min_y(top.bottom() + gap);
            let left = lower.with_max_x(lower.center().x - gap * 0.5);
            let right = lower.with_min_x(left.right() + gap);
            for b in [top, left, right] {
                panel(ui, b);
            }
            scores(ui, top.shrink(19.), report);
            method(ui, left.shrink(20.));
            example(ui, right.shrink(20.), self, report);
        } else {
            panel(ui, area);
            let note = match &self.check {
                Screen::Error(msg) if !msg.starts_with("Stopped.") => msg.as_str(),
                _ => "Check stopped. Your charts are still here.",
            };
            let r = area.shrink(24.);
            paragraph(ui, r, note, GOLD);
            readout(ui, r, "check error", || note.into());
            if button(
                ui,
                rect(r.left(), r.top() + 64., 156., 42.),
                "Retry check",
                Some(MINT),
            ) {
                self.start_check();
            }
        }
        false
    }
}

fn scores(ui: &Ui, r: Rect, e: &Evaluation) {
    let title = "Average net result per hand";
    let subtitle = "All starting hands   ·   Big blinds   ·   One seat changes at a time";
    heading(ui, r.min + vec2(0., 12.), title, 20., TEXT);
    right(ui, r.right_top() + vec2(0., 12.), subtitle, 15., MUTED);
    let y = r.top() + 53.;
    heading(ui, pos2(r.left(), y), "Seat", 14., MUTED);
    let xs = [0.24, 0.395, 0.54, 0.67].map(|k| r.left() + r.width() * k);
    for (x, s) in xs
        .into_iter()
        .zip(["Original", "Response", "Change", "Error"])
    {
        right(ui, pos2(x, y), s, 14., MUTED);
    }
    let mut spoken = format!("{title}. {subtitle}.");
    let half = e
        .seats
        .iter()
        .map(|s| (s.change.ticks.abs() + s.change.standard_error.unwrap_or_default()) / 4.)
        .fold(0_f64, f64::max);
    let limit = ((half * 100.).ceil() / 100.).max(0.01);
    let l = xs[3] + 40.;
    let h = r.right() - 15.;
    let mid = (l + h) * 0.5;
    let map = |bb: f64| mid + (h - mid) * (bb / limit) as f32;
    for (x, s) in [
        (l, format!("-{limit:.2}")),
        (mid, "0".to_string()),
        (h, format!("+{limit:.2}")),
    ] {
        ui.painter().text(
            pos2(x, y),
            Align2::CENTER_CENTER,
            s,
            FontId::proportional(14.),
            MUTED,
        );
    }
    let step = (r.bottom() - y - 16.) / 3.;
    for (i, s) in e.seats.iter().enumerate() {
        let value = s.change.ticks / 4.;
        let se = s.change.standard_error.unwrap() / 4.;
        let y = y + 12. + step * (i as f32 + 0.5);
        let b = rect(
            r.left() - 6.,
            y - step * 0.5 + 3.,
            r.width() + 12.,
            step - 6.,
        );
        let p = ui.painter();
        p.rect_filled(b, 7, WELL);
        let col = if value < 0. { GOLD } else { MINT };
        let before = format!("{:+.4}", s.baseline.ticks / 4.);
        let after = format!("{:+.4}", s.deviation.ticks / 4.);
        let change = format!("{value:+.4}");
        let error = format!("±{se:.4}");
        heading(ui, pos2(r.left() + 6., y), SEATS[i], 17., TEXT);
        for (j, (x, text)) in xs
            .into_iter()
            .zip([&before, &after, &change, &error])
            .enumerate()
        {
            right(ui, pos2(x, y), text, 17., if j == 2 { col } else { TEXT });
        }
        p.hline(l..=h, y, Stroke::new(1., LINE));
        p.vline(mid, y - 11. ..=y + 11., Stroke::new(1., MUTED));
        p.hline(map(value - se)..=map(value + se), y, Stroke::new(3., col));
        p.circle_filled(pos2(map(value), y), 5., col);
        spoken += &format!(
            " {}. Original {before}, response {after}, change {change}, one standard error {error}.",
            SEATS[i]
        );
    }
    readout(ui, r, "response table", || spoken.clone());
}

fn method(ui: &Ui, r: Rect) {
    let title = "How to read the change";
    heading(ui, r.min + vec2(0., 12.), title, 18., TEXT);
    let a = "We keep two players fixed and train a response for the third. Both strategies play the same new deals. A positive change means the response earned more.";
    let b = "Bars show one standard error of the paired change from test deals only. A response can lose if it overfits. This check cannot prove equilibrium.";
    paragraph(ui, r.with_min_y(r.top() + 41.), a, TEXT);
    paragraph(
        ui,
        r.with_min_y(r.top() + 41. + (r.height() - 41.) * 0.5),
        b,
        MUTED,
    );
    readout(ui, r, "how to read", || format!("{title}. {a} {b}"));
}

fn example(ui: &Ui, r: Rect, s: &Study, e: &Evaluation) {
    let spot = s.current();
    let key = late::Observation {
        class: s.selected as u8,
        flop: None,
    };
    let c = e.choice(spot.node, key).unwrap();
    let name = crate::desktop::model::class(s.selected);
    let title = format!("One move in the response   ·   {name}");
    heading(ui, r.min + vec2(0., 12.), &title, 18., TEXT);
    let chart = s.prices.chart(spot.node).unwrap();
    let action = c
        .action
        .and_then(|a| chart.actions.iter().position(|x| *x == a))
        .map_or("Keep original mix", |j| spot.moves[j].text.as_str());
    let line = format!("{}   ·   {action}", spot.actor());
    heading(ui, r.min + vec2(0., 53.), &line, 19., MINT);
    label(ui, r.min + vec2(0., 84.), &spot.line, 15., TEXT);
    let details = format!(
        "The opponents could follow this line in {} training deals for this response. The score above covers every hand and decision.",
        count(c.fit_samples)
    );
    paragraph(ui, r.with_min_y(r.top() + 111.), &details, MUTED);
    readout(ui, r, "response example", || {
        format!("{title}. {line}. {}. {details}", spot.line)
    });
}
