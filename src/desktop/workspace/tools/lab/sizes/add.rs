use super::*;
use wsolver::reports::sizes::add::{self as extra, Gain, Recommendation as Pick, Row, Size};

pub(super) type Report = extra::Report<Method>;
pub(super) const FIELDS: [&str; 3] = ["Bet A (bb or %)", "Bet B (optional)", "Min gain (bb)"];

pub(super) struct Inputs {
    pub a: String,
    pub b: String,
    pub floor: String,
}

impl Default for Inputs {
    fn default() -> Self {
        Self {
            a: "12".into(),
            b: "13".into(),
            floor: "0.01".into(),
        }
    }
}

fn parse(text: &str) -> Result<Size, String> {
    let s = text.trim();
    if let Some(percent) = s.strip_suffix('%') {
        if let Ok(p) = percent.trim().parse::<f32>()
            && p.is_finite()
            && p >= 1.
        {
            return Ok(Size::Percent(p));
        }
    } else if let Ok(b) = s.strip_suffix("bb").unwrap_or(s).trim().parse::<f32>()
        && b.is_finite()
        && b > 0.
    {
        return Ok(Size::Bb(b));
    }
    Err("Enter a positive bet in bb or at least 1% of the pot. Try 12 or 100%.".into())
}

impl Inputs {
    pub(super) fn run(
        &self,
        ctx: Context,
        spot: Spot,
        seat: Seat,
        options: Options<Method>,
    ) -> Result<Job, String> {
        let mut sizes = vec![parse(&self.a)?];
        if !self.b.trim().is_empty() {
            sizes.push(parse(&self.b)?);
        }
        let floor = self
            .floor
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite() && *n >= 0.)
            .ok_or("Enter a minimum gain of 0 bb or more.")?;
        Job::start(ctx, move |cancel, trace| {
            trace.lock().unwrap().size_checks = vec![None; sizes.len() + 1];
            let report = extra::compare(&spot, seat, &sizes, floor, options, cancel, |i, p| {
                trace.lock().unwrap().size_checks[i] = Some(p);
            })?;
            Ok(Reply::Sizes(Output::Addition(report)))
        })
    }
}

impl Lab {
    pub(super) fn extra_controls(&mut self, ui: &mut Ui, r: Rect) -> bool {
        let p = r.min;
        let mut changed = button(
            ui,
            rect(r.right() - 164., p.y - 3., 164., 32.),
            "Load 6 bb example",
            None,
        );
        if changed {
            let spot = wsolver::from_json(
                br#"{
                "board":"2c 7d 9h Js Qs","oop_range":"KcKd","ip_range":"Tc8c:0.5,3c3d",
                "pot":12,"stack":24,"river":{"bet":[],"allin":false},
                "river_ip":{"bet":[],"bet_chips":[6],"allin":false},
                "allin_threshold":0.95,"raise_cap":0,"target_exploitability":0.05,
                "max_iterations":2000,"max_memory_mb":128,"max_seconds":5,"threads":1,
                "lines":[[],["check"],["check","bet:6"]]
            }"#,
            )
            .unwrap();
            self.draft = Draft::new("6 bb example", spot).unwrap();
            self.sizes.seat = Seat::Ip;
            self.sizes.extra = Inputs::default();
        }
        let step = (r.width() - 244. + 8.) / 3.;
        let input = &mut self.sizes.extra;
        for (i, value) in [&mut input.a, &mut input.b, &mut input.floor]
            .into_iter()
            .enumerate()
        {
            let x = p.x + 244. + i as f32 * step;
            label(ui, pos2(x, p.y + 46.), FIELDS[i], 14., MUTED);
            changed |= fields::input(
                ui,
                rect(x, p.y + 60., step - 8., 34.),
                FIELDS[i],
                value,
                false,
            );
        }
        label(
            ui,
            p + vec2(0., 116.),
            "Use 12 for 12 bb or 100% for pot. Leave B blank to test A alone.",
            14.,
            MUTED,
        );
        right(
            ui,
            r.right_top() + vec2(0., 116.),
            format!("{} s total", Options::default().max_seconds),
            14.,
            MUTED,
        );
        changed
    }
}

pub(super) const GUIDE: [(&str, &str); 3] = [
    (
        "Is another river bet worth adding?",
        "Load the 6 bb example, then choose Run test. After a check, IP can already check or bet 6 bb. Try adding 12 bb and 13 bb separately.",
    ),
    (
        "Both players adapt",
        "Each test keeps the existing moves and solves the river again. Gain measures how much the chosen seat can expect to earn above the current menu, from the start of the river.",
    ),
    (
        "How close is too close?",
        "A winner must clear your minimum gain and beat every other tested menu. Try a gap of 0.6% on the example to see why two useful bets can be hard to rank.",
    ),
];

fn signed(n: f64) -> String {
    let sign = if n > 0. { "+" } else { "" };
    format!("{sign}{}", number(n, 5))
}

fn interval(g: Gain) -> String {
    format!("{} to {}", signed(g.lower), signed(g.upper))
}

pub(super) fn title(row: &Row) -> String {
    match row.added {
        Some(a) => action(&a, 1).0,
        None if row.request.is_none() => "Current".into(),
        None if row.same_as.is_some() => "Already in menu".into(),
        None => "No new bet".into(),
    }
}

fn menu(row: &Row) -> String {
    row.choices
        .iter()
        .enumerate()
        .map(|(i, a)| action(a, i).0)
        .collect::<Vec<_>>()
        .join(" · ")
}

const NAMES: [&str; 3] = ["current", "A", "B"];

pub(super) fn can_use(report: &Report, i: usize) -> bool {
    let row = &report.rows[i];
    !matches!(report.recommendation, Pick::Incomplete | Pick::Inconsistent)
        && row.same_as.is_none()
        && row.added.is_some()
        && row.gain_bb.is_some()
}

fn status(stop: Stop) -> (&'static str, Color32) {
    match stop {
        Stop::Target => ("Met", MINT),
        Stop::Iterations => ("Round cap", GOLD),
        Stop::Deadline => ("Time cap", GOLD),
    }
}

pub(super) fn explain(ui: &mut Ui, report: &Report, i: usize) {
    let row = &report.rows[i];
    if let Some(size) = row.request {
        let asked = match size {
            Size::Bb(b) => format!("{} bb", chips(b)),
            Size::Percent(p) => format!("{}% pot", chips(p)),
        };
        ui.label(format!(
            "Requested {asked}    ·    Current menu (bb)    {}",
            menu(&report.rows[0])
        ));
    }
    if !row.choices.is_empty() {
        ui.colored_label(MINT, format!("This game (bb)    {}", menu(row)));
    }
    if let Some(j) = row.same_as {
        ui.colored_label(
            GOLD,
            format!(
                "Same menu as {}. This row reuses that result and has no separate setup.",
                NAMES[j]
            ),
        );
    } else if i != 0 && !can_use(report, i) {
        ui.colored_label(
            GOLD,
            "Setup unavailable. Every game needs a consistent result at the target gap.",
        );
    }
    let m = match &row.result {
        Ok(m) => m,
        Err(issue) => {
            ui.colored_label(GOLD, table::failure(issue));
            return;
        }
    };
    let (state, color) = status(m.stopped);
    ui.colored_label(
        color,
        format!(
            "{}    ·    Round {}    ·    Gap {}% of pot    ·    {state}",
            method_name(report.options.schedule),
            m.progress.iterations,
            number(m.progress.exploitability_pct, 7)
        ),
    );
    ui.separator();
    ui.strong(format!(
        "Value at the start of the river    {} to {} bb",
        number(m.lower, 8),
        number(m.upper, 8)
    ));
    ui.label("The low end is the starting pot minus the other player's best response. The high end is your best response.");
    if i != 0
        && let Some(g) = row.gain_bb
    {
        ui.strong(format!("Gain over current    {} bb", interval(g)));
        if row.same_as != Some(0) {
            ui.label(format!("We compare opposite ends of the value ranges with an estimated {} bb allowance for rounding.",number(report.margin_bb,7)));
        }
    }
    if can_use(report, i) {
        ui.separator();
        ui.label("Try this setup in a fresh solve. Restore returns to the original comparison. Study stays unchanged.");
    }
}

pub(super) fn show(ui: &mut Ui, r: Rect, report: &Report) -> Option<usize> {
    let (title_text, why, color) = match report.recommendation {
        Pick::Add(i) => (
            format!("{} leads", title(&report.rows[i])),
            "It clears the minimum gain and beats every other menu tested.",
            MINT,
        ),
        Pick::Improved => (
            "Too close to choose".into(),
            if report.rows[1..].iter().all(|row| {
                row.gain_bb
                    .is_some_and(|g| g.lower > 0. && g.lower >= report.min_gain_bb)
            }) {
                "Both bets clear your minimum. Try a tighter gap to see which earns more."
            } else {
                "One bet clears your minimum. A tighter gap may separate the two."
            },
            GOLD,
        ),
        Pick::Equivalent => (
            "No new bet".into(),
            "These requests already exist in the current menu. Try a different amount.",
            GOLD,
        ),
        Pick::Inconclusive => (
            "Gain uncertain".into(),
            "The estimate overlaps your minimum. Try a smaller target gap.",
            GOLD,
        ),
        Pick::Keep => (
            "Keep the current menu".into(),
            "No addition reaches your minimum gain, even at the high end.",
            MINT,
        ),
        Pick::Incomplete => (
            "Test incomplete".into(),
            "Every game must reach the target gap. View a row to see what stopped it.",
            GOLD,
        ),
        Pick::Inconsistent => (
            "Estimates disagree".into(),
            "Adding an option should never reduce the game value. Try a smaller gap.",
            GOLD,
        ),
    };
    let p = r.min;
    let seat = ["OOP first", "IP after check"][report.seat as usize];
    heading(ui, p + vec2(0., 14.), title_text, 20., color);
    right(ui, r.right_top() + vec2(0., 14.), seat, 15., TEXT);
    paragraph(ui, r.with_min_y(p.y + 35.), why, TEXT);
    let gap = r.right() - 183.;
    let gain = p.x + 201.;
    for (x, name) in [
        (p.x + 10., "Opening (bb)"),
        (gain, "Gain vs current (bb)"),
        (gap, "Gap (% pot)"),
    ] {
        label(ui, pos2(x, p.y + 87.), name, 14., MUTED);
    }
    let step = ((r.height() - 182.) / 3.).clamp(61., 88.);
    let mut selected = None;
    for (i, row) in report.rows.iter().enumerate() {
        let y = p.y + 132. + i as f32 * step;
        let winner = report.recommendation == Pick::Add(i);
        let color = if winner { MINT } else { TEXT };
        ui.painter()
            .rect_filled(rect(p.x, y - 28., r.width(), 56.), 7, WELL);
        let name = if i == 0 {
            title(row)
        } else {
            format!("{}  ·  {}", NAMES[i], title(row))
        };
        heading(ui, pos2(p.x + 10., y - 10.), name, 15., color);
        let cell = rect(p.x + 10., y + 1., gain - p.x - 18., 21.);
        ui.new_child(UiBuilder::new().max_rect(cell))
            .add(Label::new(RichText::new(menu(row)).color(MUTED).size(14.)).truncate());
        let value = if let Some(j) = row.same_as {
            format!("Same as {}", NAMES[j])
        } else if i == 0 {
            "Reference".into()
        } else {
            row.gain_bb.map_or_else(|| "Unavailable".into(), interval)
        };
        heading(ui, pos2(gain, y), value, 14., color);
        match &row.result {
            Ok(m) => {
                let (status, c) = status(m.stopped);
                label(
                    ui,
                    pos2(gap, y - 10.),
                    number(m.progress.exploitability_pct, 5),
                    14.,
                    TEXT,
                );
                label(ui, pos2(gap, y + 10.), status, 14., c);
            }
            Err(_) => label(ui, pos2(gap, y), "No price", 14., GOLD),
        }
        if button(
            ui,
            rect(r.right() - 86., y - 16., 76., 32.),
            ["View", "View A", "View B"][i],
            winner.then_some(MINT),
        ) {
            selected = Some(i);
        }
    }
    if report.rows.len() == 3
        && report.rows[1..].iter().all(|r| r.same_as.is_none())
        && let Some(diff) = report.difference(2, 1)
    {
        heading(
            ui,
            p + vec2(0., 132. + 3. * step),
            format!("B minus A    {} bb", interval(diff)),
            15.,
            TEXT,
        );
    }
    label(
        ui,
        p + vec2(0., 163. + report.rows.len() as f32 * step),
        "Each bet is tested separately. Both players adapt from the start of the river.",
        14.,
        MUTED,
    );
    selected
}
