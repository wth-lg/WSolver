use super::view::{amount, average, percent};
use super::*;
use session::retry;

fn cards(ui: &mut Ui, p: Pos2, d: &Decision) {
    let parse = |s: &String| parse_card(s).expect("replayed card");
    let board = d.board.iter().map(parse).collect::<Vec<_>>();
    let hero = d.hero_cards.each_ref().map(parse);
    let shown = format!(
        "{:?}   ·   Pot {} bb",
        d.street,
        chips(d.pot_before_bb as f32)
    );
    label(ui, p + vec2(0., 10.), &shown, 14., TEXT);
    for (i, c) in board.iter().enumerate() {
        card(ui, rect(p.x + 38. * i as f32, p.y + 28., 33., 43.), *c);
    }
    for (i, c) in hero.iter().enumerate() {
        card(ui, rect(p.x + 35. * i as f32, p.y + 81., 30., 39.), *c);
    }
    label(ui, p + vec2(78., 101.), "Your hand", 14., MUTED);
    readout(
        ui,
        Rect::from_min_size(p, vec2(193., 121.)),
        "pair hand",
        || {
            format!(
                "{shown}. Board, {}. Your hand, {}.",
                card_names(&board),
                card_names(&hero)
            )
        },
    );
}

pub(super) fn frequency(f: f32) -> String {
    match 100. * f {
        n if f > 0. && n < 0.005 => "<0.01%".into(),
        n if f < 1. && n >= 99.995 => ">99.99%".into(),
        n => format!("{n:.2}%"),
    }
}

impl Comparison {
    pub(super) fn pair(&mut self, ui: &mut Ui, r: Rect, grade: &Analysis, first: usize) {
        let p = r.min;
        let at = |x, y| p + vec2(x, y);
        let d = &grade.decision;
        heading(ui, at(0., 17.), "Compare methods", 23., TEXT);
        for (x, is_best, title) in [
            (263., false, "Average play"),
            (413., true, "Best later play"),
        ] {
            let selected = self.best_later == is_best;
            let area = rect(p.x + x, p.y, 142., 34.);
            let b = button_response(ui, area, title, selected.then_some(MINT));
            b.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, selected, title));
            if b.clicked() && !selected && !repeating(ui) {
                self.best_later = is_best;
                ui.ctx().request_discard("Change later play");
            }
        }
        if button(ui, rect(p.x + 580., p.y, 155., 34.), "Change method", None) && !repeating(ui) {
            self.active = first;
            self.choosing = true;
            ui.ctx().request_discard("Change comparison");
            return;
        }
        if button(ui, rect(p.x + 745., p.y, 155., 34.), "Back to prices", None) && !repeating(ui) {
            self.solo(ui.ctx(), first);
            return;
        }
        let summary = format!(
            "Same ranges and bet sizes   ·   No rake   ·   Target {}% of pot   ·   EV and loss in big blinds",
            self.goal.percent(grade)
        );
        label(ui, at(0., 56.), &summary, 15., MUTED);
        readout(ui, r.with_max_y(p.y + 73.), "pair title", || {
            format!("Compare methods. {summary}.")
        });
        if Goal::Original.percent(grade) > TIGHT_TARGET {
            let next = self.goal.other();
            let pair = [first, self.active];
            let title = if pair
                .iter()
                .all(|&i| matches!(self.slots[i].answer(next), Some(Ok(_))))
            {
                format!("Show both at {}%", next.percent(grade))
            } else {
                format!("Check both at {}%", next.percent(grade))
            };
            if button(
                ui,
                rect(r.right() - 199., p.y + 40., 199., 32.),
                &title,
                None,
            ) && !repeating(ui)
            {
                self.solve(ui.ctx(), grade, next, &pair);
                return;
            }
        }
        cards(ui, at(0., 81.), d);
        label(ui, at(0., 226.), "Move", 14., MUTED);
        for (column, index) in [first, self.active].into_iter().enumerate() {
            let slot = &self.slots[index];
            let Some(Ok(report)) = slot.answer(self.goal) else {
                continue;
            };
            let m = slot.method;
            if header(ui, p, column, m, report) {
                self.solo(ui.ctx(), index);
                return;
            }
            rows(ui, p, column, m, report, d, self.best_later);
        }
        let rule = if self.best_later {
            "Best later play. You choose the best replies after this move. Each opponent keeps its average strategy."
        } else {
            "Average later play. After each move, both players follow that method’s average strategy."
        };
        let hint = if self.best_later {
            "Frequencies stay fixed. Only your later choices can change these EVs, including how you answer a raise."
        } else {
            "Try Best later play to see the value of changing your replies against the same opponent."
        };
        let limit = "Loss compares moves within one column. A low overall gap can still hide errors in a single hand.";
        ui.painter()
            .hline(r.x_range(), p.y + 441., Stroke::new(1., LINE));
        label(ui, at(0., 464.), rule, 16., TEXT);
        label(ui, at(0., 495.), limit, 15., MUTED);
        label(ui, at(0., 525.), hint, 15., MUTED);
        readout(ui, r.with_min_y(p.y + 444.), "pair rule", || {
            format!("{rule} {limit} {hint}")
        });
    }

    pub(super) fn solo(&mut self, ctx: &Context, index: usize) {
        self.active = index;
        self.first = None;
        ctx.request_discard("Return to hand prices");
    }
}

fn header(ui: &Ui, p: Pos2, column: usize, m: Choice, report: &Report) -> bool {
    let color = [MINT, BLUE][column];
    let x = p.x + 205. + 350. * column as f32;
    let box_r = rect(x, p.y + 81., 339., 122.);
    ui.painter()
        .rect_filled(box_r, 10, [rgb(18, 52, 52), rgb(26, 44, 73)][column]);
    let origin = box_r.min + vec2(14., 0.);
    let at_y = |y| origin + vec2(0., y);
    heading(ui, at_y(24.), m.title, 19., color);
    if button(
        ui,
        rect(x + 210., p.y + 91., 119., 29.),
        &format!("View {}", m.title),
        None,
    ) && !repeating(ui)
    {
        return true;
    }
    let accuracy = match report.stop {
        Stop::Target => "Target met",
        Stop::Deadline => "Provisional · Time limit",
        Stop::Iterations => "Provisional · Round limit",
    };
    let gap = percent(report.progress.exploitability_pct);
    let status = format!("{accuracy}   ·   Gap {gap}");
    let window = average(m.trial, report.progress.iterations);
    let reach = if report.compatible == 0. {
        "No opponent reaches this choice".into()
    } else if report.joint == 0. {
        "Hypothetical · Your reach is zero".into()
    } else {
        format!(
            "Hand and line   ·   {} of deals",
            percent(100. * report.joint)
        )
    };
    label(
        ui,
        at_y(53.),
        &status,
        14.,
        if report.stop == Stop::Target {
            TEXT
        } else {
            GOLD
        },
    );
    label(ui, at_y(79.), &window, 14., TEXT);
    label(
        ui,
        at_y(104.),
        &reach,
        14.,
        if report.joint == 0. { GOLD } else { MUTED },
    );
    readout(ui, box_r, ("pair status", column), || {
        format!("{}. {status} of pot. {window}. {reach}.", m.title)
    });
    false
}

fn rows(
    ui: &mut Ui,
    p: Pos2,
    column: usize,
    m: Choice,
    report: &Report,
    d: &Decision,
    best_later: bool,
) {
    let color = [MINT, BLUE][column];
    let x = p.x + 205. + 350. * column as f32;
    label(ui, pos2(x + 14., p.y + 226.), "Frequency", 14., MUTED);
    for (end, title) in [(230., "EV"), (325., "Loss")] {
        right(ui, pos2(x + end, p.y + 226.), title, 14., MUTED);
    }
    for (i, a) in report.actions.iter().enumerate() {
        let y = p.y + 248. + i as f32 * 45.;
        let title = retry::action(a.action.kind, a.action.amount, d.observed.to_call_bb);
        if column == 0 {
            let name = rect(p.x, y, 193., 41.);
            let label_y = if i == report.recorded {
                label(ui, pos2(p.x, y + 31.), "Recorded", 13., MUTED);
                y + 11.
            } else {
                y + 20.
            };
            fit(ui, rect(p.x, label_y - 11., 190., 22.), &title, 16., TEXT);
            readout(ui, name, ("pair action", i), || {
                if i == report.recorded {
                    format!("{title}. Recorded choice.")
                } else {
                    title.clone()
                }
            });
        }
        let cell = rect(x, y, 339., 41.);
        ui.painter().rect_filled(cell, 7, WELL);
        let mid = y + 20.;
        let freq = frequency(a.frequency);
        label(ui, pos2(x + 14., mid), &freq, 15., TEXT);
        let track = rect(x + 86., mid - 3., 58., 6.);
        ui.painter().rect_filled(track, 3, LINE);
        ui.painter().rect_filled(
            track.with_max_x(track.left() + track.width() * a.frequency),
            3,
            color,
        );
        let price = a.values.map(|v| {
            if best_later {
                (v.best_later, v.best_later_loss)
            } else {
                (v.profile, v.profile_loss)
            }
        });
        let (ev, loss, ink) = if let Some((value, cost)) = price {
            let ev = amount(f64::from(value));
            if cost == 0. {
                (ev, "Best".into(), color)
            } else {
                (ev, amount(cost), TEXT)
            }
        } else {
            ("—".into(), "—".into(), MUTED)
        };
        right(ui, pos2(x + 230., mid), &ev, 15., ink);
        right(ui, pos2(x + 325., mid), &loss, 15., ink);
        readout(ui, cell, ("pair price", column, i), || {
            let prices = match price {
                None => "No compatible opponent. EV and loss unavailable.".into(),
                Some((_, 0.)) => format!("EV {ev} bb. Best. Zero loss."),
                Some(_) => format!("EV {ev} bb. Loss {loss} bb."),
            };
            format!("{}. {title}. Frequency {freq}. {prices}", m.title)
        });
    }
}
