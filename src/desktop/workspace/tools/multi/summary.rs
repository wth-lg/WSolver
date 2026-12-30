use super::*;
use wsolver::postflop::update::METHODS;

fn count(n: impl std::fmt::Display, noun: &str) -> String {
    let n = n.to_string();
    format!("{n} {noun}{}", if n == "1" { "" } else { "s" })
}

fn goal(value: f64) -> String {
    if value == 0. {
        "No gain target".into()
    } else if !(0.0001..100000.).contains(&value) {
        format!("{value:.2e}% goal")
    } else {
        format!("{value}% goal")
    }
}

pub(super) fn intro(ui: &Ui, r: Rect, s: &Study, error: Option<&str>, lesson: Option<&str>) {
    let x = r.left();
    let y = r.top();
    let (title, note) = if !s.locks.is_empty() {
        (
            "Strategy locks",
            "Some hands must play specific actions at fixed rates. The best reply and stopping target respect these restrictions. Other decisions can still change.",
        )
    } else if let Some(note) = lesson {
        ("Starting weights", note)
    } else if s
        .ranges
        .iter()
        .all(|v| v.trim().eq_ignore_ascii_case("all"))
    {
        (
            "Every hand is in play",
            "Give each player every pair of cards outside the board. See how often they bet, then look up any hand to compare its moves.",
        )
    } else {
        (
            "Can anyone play better?",
            "See how much each player could gain by changing their play while the other two keep their strategies.",
        )
    };
    heading(ui, pos2(x, y + 15.), title, 25., TEXT);
    paragraph(ui, rect(x, y + 46., r.width(), 56.), note, MUTED);
    readout(ui, r.with_max_y(y + 94.), "intro", || {
        format!("{title} {note}")
    });
    let top = y + 114.;
    let h = (r.height() - 300.).clamp(156., 255.) / 3.;
    for (i, (name, sizes)) in [("Flop", &s.flop), ("Turn", &s.turn), ("River", &s.river)]
        .into_iter()
        .enumerate()
    {
        let row = rect(x, top + h * i as f32, r.width(), h - 6.);
        ui.painter().rect_filled(row, 9, WELL);
        let at = row.center().y;
        let past = i + 3 < parse_board(&s.board).unwrap().len();
        let value = if past {
            "Already played".into()
        } else if sizes.trim().is_empty() {
            "Checks through".into()
        } else {
            sizes.replace('/', "  →  ")
        };
        heading(ui, pos2(x + 15., at), name, 15., TEXT);
        let col = if sizes.trim().is_empty() || past {
            MUTED
        } else {
            MINT
        };
        let text = rect(x + 97., at - 17., r.width() - 112., 34.);
        if ui
            .painter()
            .layout_no_wrap(value.clone(), FontId::proportional(15.), col)
            .size()
            .x
            > text.width()
        {
            crate::desktop::deal::fit(ui, text, &value, 14., col);
        } else {
            right(ui, text.right_center(), &value, 15., col);
        }
        readout(ui, row, ("sizes", i), || format!("{name}, {value}"));
    }
    let info = "Bets use a share of the pot or a total in big blinds (bb). An arrow leads to the next raise. All-in puts the rest of a stack in play.";
    let nr = rect(x, top + 3. * h + 9., r.width(), 68.);
    paragraph(ui, nr, info, MUTED);
    readout(ui, nr, "sizing help", || info.into());
    limits(ui, r, s, error);
}

pub(super) fn limits(ui: &Ui, r: Rect, s: &Study, error: Option<&str>) {
    let x = r.left();
    let method = METHODS.iter().find(|m| m.2 == s.method).unwrap().1;
    let controls = format!(
        "{method}   ·   {}   ·   {}   ·   No rake",
        count(s.rounds, "round"),
        goal(s.target_pct)
    );
    let clock = s.time_ms.map_or_else(
        || "No time limit".to_owned(),
        |ms| format!("{} s soft limit", ms as f64 / 1000.),
    );
    let budget = format!(
        "{clock}   ·   Up to {}   ·   {} MiB",
        count(s.workers, "worker"),
        s.memory_mib
    );
    let end = r.with_min_y(r.bottom() - 72.).with_max_x(r.right() - 155.);
    if let Some(e) = error {
        paragraph(ui, end, e, CORAL);
        readout(ui, end, "error", || e.to_owned());
    } else {
        let line = |dy| rect(x, end.top() + dy, end.width(), 24.);
        crate::desktop::deal::fit(ui, line(10.), &controls, 15., BLUE);
        crate::desktop::deal::fit(ui, line(36.), &budget, 14., MUTED);
        readout(ui, end, "controls", || format!("{controls}. {budget}"));
    }
}

pub(super) fn progress(ui: &Ui, r: Rect, job: &Job<job::Solved>, rounds: u32) {
    let m = job.progress();
    let text = m.map_or_else(
        || "Preparing the game".into(),
        |m| format!("Round {} of {rounds}", m.round),
    );
    heading(ui, r.left_top() + vec2(0., 25.), &text, 24., TEXT);
    let bar = rect(r.left(), r.top() + 70., r.width(), 9.);
    ui.painter().rect_filled(bar, 5, WELL);
    let fraction = m.map_or(0., |m| m.round as f32 / rounds as f32);
    ui.painter()
        .rect_filled(bar.with_max_x(bar.left() + bar.width() * fraction), 5, MINT);
    let info = m.map_or_else(
        || "Checking all legal deals and future cards.".into(),
        |m| {
            format!(
                "Largest gain at this check   {:.3}% of the pot",
                m.worst_pct
            )
        },
    );
    label(ui, bar.left_bottom() + vec2(0., 34.), &info, 16., MUTED);
    readout(ui, r, "running", || format!("{text}. {info}"));
}

pub(super) fn result(ui: &Ui, r: Rect, report: &job::Solved, study: &Study) -> bool {
    let s = &report.solution;
    let x = r.left();
    let y = r.top();
    let status = match s.stop {
        Stop::Target => "Goal reached",
        Stop::Rounds => "Round limit reached",
        Stop::Time => "Time limit reached",
    };
    let color = if s.stop == Stop::Target { MINT } else { GOLD };
    heading(ui, pos2(x, y + 16.), status, 24., color);
    let value = format!("Largest gain   {:.3}%", s.kept.worst_pct);
    right(ui, pos2(r.right(), y + 16.), &value, 20., TEXT);
    let meta = if s.last.round == s.kept.round {
        format!(
            "{}   ·   Kept round {} of {}",
            goal(study.target_pct),
            s.kept.round,
            study.rounds
        )
    } else {
        format!(
            "Kept round {}   ·   Last check at {}   ·   {:.3}% of pot",
            s.kept.round, s.last.round, s.last.worst_pct
        )
    };
    crate::desktop::deal::fit(ui, rect(x, y + 43., r.width(), 24.), &meta, 15., MUTED);
    readout(ui, r.with_max_y(y + 77.), "kept", || {
        format!("{status}. {value} of pot. {meta}")
    });
    let at = |f: f32, yy| pos2(x + r.width() * f, yy);
    label(ui, at(0.02, y + 106.), "Player", 14., MUTED);
    let [avg_x, best_x, gain_x] = if report.extra_bb.is_some() {
        right(ui, at(0.97, y + 106.), "Extra if free", 14., GOLD);
        [0.33, 0.55, 0.74]
    } else {
        [0.46, 0.74, 0.97]
    };
    for (f, name) in [(avg_x, "Average"), (best_x, "Best reply"), (gain_x, "Gain")] {
        right(ui, at(f, y + 106.), name, 14., MUTED);
    }
    let h = (r.height() - 306.).clamp(156., 252.) / 3.;
    for (i, v) in s.kept.values.iter().enumerate() {
        let row = rect(x, y + 124. + i as f32 * h, r.width(), h - 7.);
        let yy = row.center().y;
        ui.painter().rect_filled(row, 9, WELL);
        let seat = format!("Seat {}", i + 1);
        heading(ui, at(0.02, yy), &seat, 15., TEXT);
        let avg = format!("{:+.3}", v.policy / 100.);
        let reply = format!("{:+.3}", v.best_response / 100.);
        let gain = format!("+{:.3}", v.gain().max(0.) / 100.);
        right(ui, at(avg_x, yy), &avg, 16., TEXT);
        right(ui, at(best_x, yy), &reply, 16., TEXT);
        right(ui, at(gain_x, yy), &gain, 16., MINT);
        let extra = if let Some(delta) = report.extra_bb {
            let free = format!("+{:.3}", delta[i]);
            right(
                ui,
                at(0.97, yy),
                &free,
                16.,
                if delta[i] >= 0.0005 { GOLD } else { MUTED },
            );
            format!(" Extra if free {free} bb.")
        } else {
            String::new()
        };
        readout(ui, row, ("ev", i), || {
            format!("{seat}. Average {avg} bb. Best reply {reply} bb. Gain {gain} bb.{extra}")
        });
    }
    let info = if study.locks.is_empty() {
        "Amounts are in big blinds from the start of this study. Best reply changes just one player’s decisions. A smaller gain leaves less room to improve against the other two."
    } else {
        "Strategy locks apply to all three best replies and to the goal. Extra if free shows how many more big blinds a player could win by dropping their locks. Both opponents keep playing the same way."
    };
    let a = rect(x, y + 3. * h + 140., r.width(), 89.);
    paragraph(ui, a, info, MUTED);
    readout(ui, a, "meaning", || info.into());
    let detail = format!(
        "{}   ·   {:.2} s training   ·   {}",
        count(s.checks, "check"),
        s.last.elapsed.as_secs_f64(),
        count(s.workers, "worker")
    );
    label(ui, pos2(x, r.bottom() - 17.), &detail, 14., MUTED);
    readout(
        ui,
        rect(x, r.bottom() - 35., r.width() - 164., 35.),
        "timing",
        || detail.clone(),
    );
    button(
        ui,
        rect(r.right() - 157., r.bottom() - 40., 157., 40.),
        "Explore hand",
        Some(MINT),
    )
}
