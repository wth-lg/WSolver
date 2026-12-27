use super::*;
use wsolver::{Stop, postflop::sharing::Mode};

pub(super) fn number(n: f64, digits: usize) -> String {
    if n != 0. && (n.abs() < 10f64.powi(-(digits as i32)) || n.abs() >= 1e5) {
        format!("{n:.4e}")
    } else {
        format!("{n:.digits$}")
    }
}

pub(super) fn goal(target: f32) -> String {
    if target >= 10000. {
        format!("{target:e}")
    } else {
        chips(target)
    }
}

pub(super) fn percent(freq: f64) -> String {
    match freq {
        p if p > 0. && p < 0.00005 => "<0.01%".into(),
        p if p < 1. && p > 0.99995 => ">99.99%".into(),
        _ => format!("{:.2}%", freq * 100.),
    }
}

impl Lab {
    pub(super) fn results(&mut self, ui: &mut Ui, r: Rect) {
        let top = r.with_max_y(r.top() + r.height() * 0.52);
        let bottom = r.with_min_y(top.bottom() + 14.);
        panel(ui, top);
        panel(ui, bottom);
        let a = top.shrink(18.);
        let b = bottom.shrink(18.);
        let p = a.min;
        if let Some(error) = &self.error {
            heading(ui, p + vec2(0., 16.), "No result", 21., CORAL);
            let msg = error.replace(
                "above max_memory_mb",
                "above the memory limit. Increase the limit or use smaller ranges.",
            );
            paragraph(ui, a.with_min_y(p.y + 48.), msg, TEXT);
        } else if let Some(last) = self.trace.runs[0].points.last() {
            let (status, color) = match self.result.as_ref().map(|r| r.outcome.stopped) {
                Some(Stop::Target) => ("Target met", MINT),
                Some(Stop::Iterations) => ("Round limit · target missed", GOLD),
                Some(Stop::Deadline) => ("Time limit · target missed", GOLD),
                None => ("Training · provisional", BLUE),
            };
            heading(ui, p + vec2(0., 12.), "Measured gap", 18., TEXT);
            right(ui, a.right_top() + vec2(0., 12.), status, 16., color);
            let gap = format!("{}%", number(last.exploitability_pct, 6));
            heading(ui, p + vec2(0., 59.), gap, 23., color);
            let target = self.trace.target;
            let goal = goal(target);
            label(
                ui,
                p + vec2(0., 90.),
                format!("Target  {goal}% pot"),
                14.,
                GOLD,
            );
            let round = format!("Round  {}", last.iterations);
            label(ui, p + vec2(0., 119.), round, 15., TEXT);
            let chart = rect(p.x + 194., p.y + 37., a.width() - 194., a.height() - 163.);
            plot(ui, chart, &self.trace.runs[..1], f64::from(target));
            label(
                ui,
                chart.left_top() - vec2(0., 25.),
                "Gap by round · log scale",
                13.,
                MUTED,
            );
            let y = a.bottom() - 106.;
            let time = number(last.seconds, 4);
            let memory = self.trace.runs[0].memory.unwrap();
            let size = bytes(memory.estimate);
            let timing = format!("Elapsed at check  {time} s   ·   {size} logical bytes (est.)");
            label(ui, pos2(p.x, y), timing, 14., MUTED);
            right(ui, pos2(a.right(), y), "Values in bb", 14., MUTED);
            self.storage(ui, a, y + 22., memory);
            for (i, seat) in ["OOP · first", "IP · second"].into_iter().enumerate() {
                let y = y + 46. + 23. * i as f32;
                heading(ui, pos2(p.x, y), seat, 15., TEXT);
                let ev = format!("Average EV   {}", number(last.ev[i], 5));
                right(ui, pos2(a.center().x, y), ev, 15., TEXT);
                let gain = format!("Gain   {}", number(last.gain[i], 6));
                right(ui, pos2(a.right(), y), gain, 15., BLUE);
            }
            paragraph(
                ui,
                a.with_min_y(a.bottom() - 19.),
                "Gain is extra EV if only that seat adjusts. The gap is the mean gain as a % of the pot.",
                MUTED,
            );
        } else if let Some(job) = &self.job {
            heading(ui, p + vec2(0., 16.), "Preparing model…", 21., MINT);
            let elapsed = job.started.elapsed().as_secs_f32();
            label(
                ui,
                p + vec2(0., 55.),
                format!("{elapsed:.1} s elapsed   ·   No measurements yet"),
                16.,
                TEXT,
            );
            if let Some(memory) = self.trace.runs[0].memory {
                label(
                    ui,
                    p + vec2(0., 92.),
                    format!("{} logical bytes (est.)", bytes(memory.estimate)),
                    15.,
                    MUTED,
                );
            }
        } else {
            heading(
                ui,
                p + vec2(0., 13.),
                "How close is the strategy?",
                22.,
                TEXT,
            );
            for (i, (title, body)) in [
                (
                    "Train from the street start",
                    "Every legal runout counts. Suits can share work if swapping them leaves the board and both weighted ranges unchanged.",
                ),
                (
                    "Measure the gap",
                    "Each player can try a best response to the other’s average play. Their mean gain sets the gap for this setup.",
                ),
                (
                    "Inspect one hand",
                    "Run the solver to see the opening decision for each live hand. Change schedules to try the same setup again.",
                ),
            ]
            .iter()
            .enumerate()
            {
                let y = p.y + 60. + i as f32 * (a.height() - 40.) / 3.;
                heading(ui, pos2(p.x, y), title, 16., MINT);
                paragraph(ui, a.with_min_y(y + 15.), body, MUTED);
            }
        }
        if let Some(result) = &self.result {
            result.show(ui, b, &mut self.query, &mut self.selected);
        } else {
            heading(ui, b.min + vec2(0., 16.), self.draft.source, 20., TEXT);
            let hint = match self.draft.source {
                "River bluff" => {
                    "Kings beat the queens. Threes can win only if the queens fold. Compare how often each hand bets the full pot."
                }
                "Suited flop" => {
                    "JsTs flopped a flush. Compare JcTc, JdTd and JhTh to see why the other suits can share work. Try both modes. Rounding can shift the strategy and stopping round."
                }
                "OOP size test" => {
                    "Run solver to see the new opening mix by hand. Choose Compare sizes to return to the original comparison."
                }
                "IP size test" => {
                    "IP opens after a check. Run solver to see how OOP starts against that menu. Choose Compare sizes to return to the comparison."
                }
                "Flop shove" => {
                    "With one pot left behind, compare a set of sevens and six-five against top pair. A call goes straight to showdown."
                }
                _ => {
                    "This copy uses both starting ranges and starts before any action on the configured street. Changes in Study stay separate until you copy again."
                }
            };
            paragraph(ui, b.with_min_y(b.top() + 47.), hint, TEXT);
            paragraph(
                ui,
                b.with_min_y(b.bottom() - 65.),
                "Experimental heads-up model · f32 · no rake or locks. Flop and turn training can run in parallel. Rivers use one thread.",
                MUTED,
            );
        }
    }
}

pub(super) fn plot(ui: &Ui, r: Rect, runs: &[solve::Run], target: f64) {
    let p = ui.painter();
    p.rect_filled(r, 8, WELL);
    let area = r.shrink(10.);
    let scale = |n: f64| (n / target).ln_1p();
    let mut max = target;
    let mut rounds = 1;
    for v in runs.iter().flat_map(|run| &run.points) {
        max = max.max(v.exploitability_pct);
        rounds = rounds.max(v.iterations);
    }
    let y = |v| area.bottom() - area.height() * (scale(v) / scale(max)) as f32;
    p.hline(area.x_range(), y(target), Stroke::new(1., GOLD));
    for (run, color) in runs.iter().zip([MINT, BLUE]) {
        // Leave a rim of the first series visible where the two overlap.
        let thick = runs.len() == 2 && color == MINT;
        let stroke = Stroke::new(if thick { 4. } else { 2. }, color);
        let mut prev = None;
        for v in &run.points {
            let x =
                area.left() + area.width() * (v.iterations - 1) as f32 / (rounds - 1).max(1) as f32;
            let at = pos2(x, y(v.exploitability_pct));
            if let Some(from) = prev {
                p.line_segment([from, at], stroke);
            }
            prev = Some(at);
        }
        if let Some(end) = prev {
            p.circle_filled(end, if thick { 5.5 } else { 3.5 }, color);
        }
    }
}

impl Lab {
    fn storage(&self, ui: &Ui, area: Rect, y: f32, memory: solve::Memory) {
        let physical = self
            .result
            .as_ref()
            .map(|r| r.outcome.layout.estimate().payload_bytes);
        let learned = bytes(memory.learned);
        let sizes = match physical {
            Some(n) if n != memory.learned => {
                format!("Learned arrays  {learned} of {} bytes", bytes(n))
            }
            _ => format!("Learned arrays  {learned} bytes"),
        };
        label(ui, pos2(area.left(), y), sizes, 14., TEXT);
        let info = match (memory.mode, physical) {
            (Mode::Physical, _) if !self.share => "Separate suits · 0 bytes saved".into(),
            (Mode::Physical, _) if self.draft.board.len() == 5 => {
                "Separate · River · 0 bytes saved".into()
            }
            (Mode::Physical, _) => "Separate · No eligible swap · 0 bytes saved".into(),
            (Mode::Suits, None) => "Shared suits".into(),
            (Mode::Suits, Some(n)) if n == memory.learned => {
                "Shared runouts · 0 bytes saved".into()
            }
            (Mode::Suits, Some(n)) => {
                let percent = 100. * (n - memory.learned) as f64 / n as f64;
                format!("Shared suits · {percent:.1}% saved")
            }
        };
        right(ui, pos2(area.right(), y), info, 14., MINT);
    }
}

impl Report {
    fn show(&self, ui: &mut Ui, r: Rect, query: &mut String, selected: &mut usize) {
        let p = r.min;
        let list = rect(p.x, p.y + 32., 148., r.height() - 32.);
        let count = format!("OOP  ·  {} live", self.live.len());
        heading(ui, p + vec2(0., 10.), count, 16., TEXT);
        let mut child = ui.new_child(UiBuilder::new().max_rect(list).id_salt("lab hands"));
        let search = TextEdit::singleline(query)
            .char_limit(8)
            .hint_text("Find hand or class");
        let mut scroll = ScrollArea::vertical();
        if child.add_sized([146., 29.], search).changed() {
            *selected = 0;
            scroll = scroll.vertical_scroll_offset(0.);
        }
        let key = query.trim().to_ascii_lowercase();
        let matches: Vec<_> = self
            .live
            .iter()
            .filter(|(_, _, keys)| keys.contains(&key))
            .collect();
        scroll.show_rows(&mut child, 32., matches.len(), |ui, visible| {
            for i in visible {
                let (_, tile) = ui.allocate_space(vec2(134., 32.));
                if button(ui, tile, &matches[i].1, (*selected == i).then_some(BLUE)) {
                    *selected = i;
                }
            }
        });
        let x = p.x + 175.;
        let Some((index, name, _)) = matches.get(*selected) else {
            heading(ui, pos2(x, p.y + 21.), "No matching live hand", 17., GOLD);
            return;
        };
        let o = &self.outcome;
        let hands = o.layout.ranges()[0];
        for (i, c) in hands[*index].cards.into_iter().enumerate() {
            card(ui, rect(x + i as f32 * 43., p.y, 38., 51.), c);
        }
        let title = format!("{name}   ·   Opening mix");
        heading(ui, pos2(x + 102., p.y + 12.), title, 18., TEXT);
        let (note, color) = if o.stopped == Stop::Target {
            ("This hand only  ·  Sizes in bb", MUTED)
        } else {
            ("Provisional  ·  Sizes in bb", GOLD)
        };
        label(ui, pos2(x + 102., p.y + 39.), note, 14., color);
        let choices = &o.layout.tree().decisions()[0].choices;
        let step = ((r.height() - 68.) / choices.len() as f32).min(52.);
        for (i, c) in choices.iter().enumerate() {
            let (name, color) = action(&c.action, c.column);
            let freq = o.root_policy[c.column * hands.len() + index];
            let y = p.y + 68. + step * (i as f32 + 0.5);
            heading(ui, pos2(x, y), name, 15., color);
            let bar = rect(x + 142., y - 5., r.right() - x - 225., 10.);
            ui.painter().rect_filled(bar, 4, WELL);
            ui.painter()
                .rect_filled(bar.with_max_x(bar.left() + bar.width() * freq), 4, color);
            let percent = percent(freq.into());
            right(ui, pos2(r.right(), y), percent, 15., TEXT);
        }
    }
}
