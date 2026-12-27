use super::*;
use chop_solver::{cards::card_name, cells::Storage};

impl View {
    pub(in super::super) fn show(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        study: &Study,
        (index, selected): (usize, usize),
        ready: bool,
    ) -> bool {
        self.poll(ui.ctx());
        let node = &study.decisions[index];
        let hand = &node.hands[selected];
        let spot = study.solved.tree().spot();
        let p = r.min;
        let busy = self.job.is_some();
        header(ui, p, node, hand, &study.board);
        if control(
            ui,
            rect(p.x + 725., p.y + 3., 121., 38.),
            if busy { "Cancel" } else { "Back" },
            None,
        ) {
            return true;
        }

        let unavailable = if spot.root_values {
            Some("Compact needs a regular Study solve without extra root values.")
        } else if spot.storage != Storage::F32 {
            Some("Choose Standard · f32 in Solve settings and solve again to compare with Compact.")
        } else if !ready
            || ui.data(|d| {
                d.get_temp::<Weak<()>>(slot())
                    .is_some_and(|w| w.strong_count() > 0)
            })
        {
            Some("Waiting for the previous calculation to finish…")
        } else {
            None
        };
        let run = rect(p.x + 732., p.y + 59., 114., 36.);
        ui.add_enabled_ui(!busy, |ui| {
            use Compact::*;
            for (i, m) in [
                Stock, Hs15, Hs30, CfrPlus, DcfrPlus, Dcfr, PcfrPlus, PdcfrPlus, Half,
            ]
            .into_iter()
            .enumerate()
            {
                let selected = self.method == m;
                if control(
                    ui,
                    rect(p.x + 81. * i as f32, run.top(), 75., 36.),
                    schedule_name(m.schedule()),
                    selected.then_some(GOLD),
                ) && !selected
                {
                    self.method = m;
                    self.result = None;
                    ui.ctx().request_discard("Choose check method");
                }
            }
        });
        if !busy && unavailable.is_none() && control(ui, run, "Run check", Some(MINT)) {
            self.start(ui.ctx(), study.solved.clone(), index, hand.cards);
            ui.ctx().request_discard("Check started");
        }
        let time = spot
            .max_seconds
            .map_or(String::new(), |s| format!("   ·   {s} s"));
        let info = format!(
            "Compact retrains both players   ·   Up to {}{time}   ·   {} MiB   ·   Target {}% of pot",
            rounds(spot.max_iterations),
            spot.max_memory_mb,
            chips(spot.target_exploitability)
        );
        text(ui, p + vec2(0., 115.), &info, 14., 846., MUTED);

        self.results(ui, p + vec2(0., 135.), study, node, hand, unavailable);
        false
    }

    fn results(
        &self,
        ui: &Ui,
        p: Pos2,
        study: &Study,
        node: &Decision,
        hand: &Hand,
        unavailable: Option<&str>,
    ) {
        let original = match study.solved.method() {
            Method::Native => "Native",
            Method::Compact(info) => schedule_name(info.schedule),
        };
        let method = schedule_name(self.method.schedule());
        let report = self.result.as_ref().and_then(|v| v.as_ref().ok());
        let spacing = (140. / node.actions.len() as f32).min(40.);
        let height = 96. + spacing * node.actions.len() as f32;
        let table = rect(p.x, p.y, 846., height);
        ui.painter().rect_filled(table, 12, WELL);
        let a = table.min + vec2(146., 0.);
        let b = a + vec2(350., 0.);
        ui.painter()
            .vline(b.x - 4., table.y_range().shrink(12.), Stroke::new(1., LINE));
        heading(ui, table.min + vec2(15., 74.), "Action", 14., MUTED);
        for (i, choice) in node.actions.iter().enumerate() {
            let (name, color) = action(choice, i);
            text(
                ui,
                table.min + vec2(15., 88. + spacing * (i as f32 + 0.5)),
                &name,
                15.,
                126.,
                color,
            );
        }
        column(
            ui,
            a,
            &format!("Study · {original}"),
            study.stopped,
            study.iterations,
            study.gap,
            node.line_probability,
        );
        values(ui, a, hand, spacing);
        if let Some(r) = report {
            column(
                ui,
                b,
                &format!("Check · {method}"),
                r.stop,
                r.rounds,
                r.gap,
                r.reach,
            );
        }
        match report.map(|r| &r.hand) {
            Some(Ok(other)) => values(ui, b, other, spacing),
            Some(Err(reason)) => paragraph(
                ui,
                rect(b.x + 10., b.y + 66., 322., height - 72.),
                reason,
                GOLD,
            ),
            None => {
                let (msg, col) = match (&self.job, &self.result, unavailable) {
                    (Some(job), _, _) if job.stop.load(Ordering::Relaxed) => ("Cancelling…", GOLD),
                    (Some(_), _, _) => ("Retraining both players…", MINT),
                    (_, Some(Err(e)), _) => (e.as_str(), GOLD),
                    (_, _, Some(reason)) => (reason, GOLD),
                    _ => (
                        "Pick a method above and choose Run check. Compare how each player reaches this decision.",
                        TEXT,
                    ),
                };
                heading(
                    ui,
                    b + vec2(10., 20.),
                    format!("Check · {method}"),
                    17.,
                    GOLD,
                );
                paragraph(ui, rect(b.x + 10., b.y + 46., 322., height - 52.), msg, col);
            }
        }
        let bottom = table.left_bottom() + vec2(0., 17.);
        opponents(ui, bottom, original, method, report);
        explain(ui, bottom + vec2(459., 0.), node, hand, report, study);
    }
}

fn header(ui: &Ui, p: Pos2, node: &Decision, hand: &Hand, board: &[Card]) {
    for (i, c) in hand.cards.iter().chain(board).enumerate() {
        let gap = if i < 2 { 0. } else { 10. };
        card(ui, rect(p.x + gap + i as f32 * 35., p.y, 31., 44.), *c);
    }
    let title = format!("{}   ·   {}", node.position, node.amounts());
    text(ui, p + vec2(269., 10.), &title, 17., 443., TEXT);
    let path = if node.path.is_empty() {
        "First to act".into()
    } else {
        node.path
            .iter()
            .map(|(_, s)| s.as_str())
            .collect::<Vec<_>>()
            .join("  ·  ")
    };
    text(ui, p + vec2(269., 35.), &path, 14., 443., MUTED);
}

fn text(ui: &Ui, p: Pos2, s: &str, size: f32, width: f32, color: Color32) {
    ui.painter()
        .text(p, Align2::LEFT_CENTER, s, fit(ui, s, size, width), color);
}

fn rounds(n: u32) -> String {
    if n == 1 {
        "1 round".into()
    } else {
        format!("{n} rounds")
    }
}

fn column(ui: &Ui, p: Pos2, title: &str, stop: Stop, count: u32, gap: f64, reach: f64) {
    heading(ui, p + vec2(10., 20.), title, 17., TEXT);
    let (status, color) = match stop {
        Stop::Target => ("Met", MINT),
        Stop::Iterations => ("Missed", GOLD),
        Stop::Deadline => ("Timed out", GOLD),
    };
    right(
        ui,
        p + vec2(333., 20.),
        format!("{status} · {}", rounds(count)),
        14.,
        color,
    );
    let reach = if reach > 0. && reach < 1e-9 {
        format!("{:.4e}%", reach * 100.)
    } else if (1e-9..0.001).contains(&reach) {
        format!("{:.9}%", reach * 100.)
    } else {
        percent(reach)
    };
    label(
        ui,
        p + vec2(10., 46.),
        if gap > 0. && !(0.001..1e5).contains(&gap) {
            format!("Gap {gap:.3e}%")
        } else {
            format!("Gap {gap:.3}%")
        },
        14.,
        color,
    );
    right(
        ui,
        p + vec2(333., 46.),
        format!("Line reach {reach}"),
        14.,
        TEXT,
    );
}

fn values(ui: &Ui, p: Pos2, hand: &Hand, spacing: f32) {
    for (x, s) in [(90., "Mix"), (212., "EV (bb)"), (333., "Loss (bb)")] {
        right(ui, p + vec2(x, 74.), s, 14., MUTED);
    }
    for (i, &ev) in hand.ev.iter().enumerate() {
        let row = p + vec2(0., 88. + spacing * (i as f32 + 0.5));
        right(
            ui,
            row + vec2(90., 0.),
            percent(hand.frequency[i].into()),
            15.,
            TEXT,
        );
        let loss = hand.loss(i);
        right(
            ui,
            row + vec2(212., 0.),
            delta(ev),
            15.,
            if loss == 0. { MINT } else { TEXT },
        );
        right(
            ui,
            row + vec2(333., 0.),
            delta(loss).trim_start_matches('+'),
            15.,
            TEXT,
        );
    }
}

fn opponents(ui: &Ui, p: Pos2, original: &str, method: &str, report: Option<&Report>) {
    heading(
        ui,
        p + vec2(0., 11.),
        "Opponent given your cards",
        18.,
        TEXT,
    );
    let Some(r) = report.filter(|r| !r.opponents.is_empty()) else {
        paragraph(
            ui,
            rect(p.x, p.y + 36., 400., 110.),
            "Each solve uses the opponent’s starting weights and earlier actions, then removes hands that overlap yours.",
            MUTED,
        );
        return;
    };
    label(
        ui,
        p + vec2(0., 37.),
        if r.opponents.iter().all(|(_, [a, b])| a == b) {
            "All shares unchanged   ·   pp = percentage points"
        } else {
            "Largest shifts in share   ·   pp = percentage points"
        },
        14.,
        MUTED,
    );
    for (x, s) in [
        (0., "Hand"),
        (
            112.,
            if original == method {
                "Study"
            } else {
                original
            },
        ),
        (218., if original == method { "Check" } else { method }),
        (325., "Change"),
    ] {
        heading(ui, p + vec2(x, 64.), s, 14., MUTED);
    }
    for (i, ([a, b], [old, new])) in r.opponents.iter().copied().enumerate() {
        let row = p + vec2(0., 89. + 24. * i as f32);
        heading(
            ui,
            row,
            format!("{}{}", card_name(b), card_name(a)),
            15.,
            TEXT,
        );
        label(ui, row + vec2(112., 0.), percent(old), 15., TEXT);
        label(ui, row + vec2(218., 0.), percent(new), 15., TEXT);
        let diff = 100. * (new - old);
        let change = if diff == 0. {
            "0 pp".into()
        } else if diff.abs() < 0.001 {
            format!("{diff:+.1e} pp")
        } else {
            format!("{diff:+.3} pp")
        };
        label(
            ui,
            row + vec2(325., 0.),
            change,
            15.,
            if diff.abs() < 0.001 {
                MUTED
            } else if diff > 0. {
                MINT
            } else {
                GOLD
            },
        );
    }
}

fn explain(ui: &Ui, p: Pos2, node: &Decision, hand: &Hand, report: Option<&Report>, study: &Study) {
    let best = |h: &Hand| {
        let mut top = (0..h.ev.len()).filter(|&i| h.loss(i) == 0.);
        let Some(i) = top.next() else {
            return "Unavailable".into();
        };
        if top.next().is_some() {
            "Tie".into()
        } else {
            action(&node.actions[i], i).0
        }
    };
    let second = report.and_then(|r| r.hand.as_ref().ok());
    let title = match second {
        Some(other) => format!("Highest EV   {}   /   {}", best(hand), best(other)),
        None => "Reading the check".into(),
    };
    text(ui, p + vec2(0., 11.), &title, 18., 386., TEXT);
    let close = |h: &Hand| {
        let best = h.best_ev();
        h.ev.iter().filter(|&&v| best - v <= 0.01).count() > 1
    };
    let caution = if report.is_none() {
        "Both columns keep the same cards, bets and limits. The check leaves your study unchanged."
    } else if second.is_none() {
        "Compare an earlier decision with live hands in both solves."
    } else if node.actions.len() == 1 {
        "Checking is the only action here. Compare values at a different decision to see a choice."
    } else if close(hand) || second.is_some_and(close) {
        "Two moves are within 0.01 bb in at least one solve. The order uses unrounded EVs."
    } else if second.is_some_and(|other| best(hand) != best(other)) {
        "The top move changed. Training can change the hands that reach this line and how they play."
    } else {
        "The top EV choice stayed the same. Agreement alone cannot establish accuracy."
    };
    paragraph(ui, rect(p.x, p.y + 31., 386., 44.), caution, GOLD);
    paragraph(
        ui,
        rect(p.x, p.y + 82., 386., 60.),
        "Reach starts at the street root. Mix is how often these cards take each action here. EV is net from street start. Loss is the cost versus the highest EV.",
        TEXT,
    );
    let warning = if !study.solved.tree().spot().locks.is_empty() {
        "Locks stay in place. The gap counts only allowed changes. Rare decisions can still be uncertain."
    } else if !target_met(study) || report.is_some_and(|r| r.stop != Stop::Target) {
        "Provisional · A solve missed the target. The gap covers the whole game and can hide large errors on rare lines."
    } else {
        "A rare line or hand counts very little toward the whole-game gap. Even a small gap can hide a large local error."
    };
    paragraph(ui, rect(p.x, p.y + 147., 386., 60.), warning, MUTED);
}
