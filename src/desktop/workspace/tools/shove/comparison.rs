use super::*;
use crate::desktop::model::{class, class_index};
use chop_solver::cards::card_name;
use wsolver::icm::shove::{Hand, Report, Stop};

pub(super) struct Comparison {
    reports: [Report; 2],
    outcomes: Option<bounty::Outcomes>,
    seats: [usize; 2],
    prices: [f64; 2],
    targets: [f64; 2],
    rows: [Vec<Row>; 2],
    flat: bool,
    caller: bool,
    search: String,
    selected: usize,
}

struct Row {
    index: usize,
    name: String,
    keys: [String; 3],
    shift: f64,
}

fn rows(first: &[Hand], second: &[Hand]) -> Result<Vec<Row>, String> {
    if first.len() != second.len() {
        return Err("The two models returned different ranges.".into());
    }
    let mut list = Vec::with_capacity(first.len());
    for (index, (a, b)) in first.iter().zip(second).enumerate() {
        if a.combo != b.combo {
            return Err("The two models returned different hands.".into());
        }
        let [hi, lo] = a.combo.cards.map(card_name);
        let name = format!("{hi}{lo}");
        let keys = [
            name.to_ascii_lowercase(),
            format!("{lo}{hi}").to_ascii_lowercase(),
            class(class_index(a.combo.cards)).to_ascii_lowercase(),
        ];
        let shift = if a.ev.is_some() && b.ev.is_some() {
            (a.frequency - b.frequency).abs()
        } else {
            -1.
        };
        list.push(Row {
            index,
            name,
            keys,
            shift,
        });
    }
    list.sort_by(|a, b| b.shift.total_cmp(&a.shift));
    Ok(list)
}

// A caller's reach includes the probability of the shove and card removal.
fn frequency(hands: &[Hand]) -> String {
    let reach: f64 = hands.iter().map(|h| h.reach).sum();
    if reach == 0. {
        return "—".into();
    }
    pct(hands.iter().map(|h| h.reach * h.frequency).sum::<f64>() / reach)
}

fn pct(p: f64) -> String {
    if p > 0. && p < 0.0001 {
        "<0.01%".into()
    } else if p < 1. && p > 0.9999 {
        ">99.99%".into()
    } else {
        format!("{:.2}%", p * 100.)
    }
}

pub(super) fn number(n: f64) -> String {
    if n == 0. {
        "0".into()
    } else if n.abs() < 0.0001 || n.abs() >= 1000. {
        format!("{n:.3e}")
    } else {
        format!("{n:.5}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_string()
    }
}

fn play(h: &Hand) -> String {
    h.ev.map_or_else(|| "—".into(), |_| pct(h.frequency))
}

impl Comparison {
    pub(super) fn new(
        reports: [Report; 2],
        outcomes: Option<bounty::Outcomes>,
        seats: [usize; 2],
        prices: [f64; 2],
        targets: [f64; 2],
        flat: bool,
    ) -> Result<Self, String> {
        let [a, b] = &reports;
        Ok(Self {
            rows: [rows(&a.shove, &b.shove)?, rows(&a.call, &b.call)?],
            reports,
            outcomes,
            seats,
            prices,
            targets,
            flat,
            caller: true,
            search: String::new(),
            selected: 0,
        })
    }

    pub(super) fn toggle(&mut self, ui: &Ui, r: Rect) {
        if let Some(outcomes) = &mut self.outcomes
            && button(
                ui,
                r,
                if outcomes.open {
                    "Show hands"
                } else {
                    "Show outcomes"
                },
                None,
            )
        {
            outcomes.open = !outcomes.open;
        }
    }

    fn labels(&self) -> [&'static str; 2] {
        self.outcomes
            .as_ref()
            .map_or(["Chips", "ICM prizes"], |v| ["ICM prizes", v.name()])
    }

    pub(super) fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let top = body.with_max_y(body.top() + 176. + gap);
        let lower = body.with_min_y(top.bottom() + gap);
        let list = lower.with_max_x(lower.left() + lower.width() * 0.4);
        let detail = lower.with_min_x(list.right() + gap);
        panel(ui, top);
        self.summary(ui, top.shrink(14.));
        if let Some(outcomes) = &self.outcomes
            && outcomes.open
        {
            return outcomes.show(ui, lower, self.seats);
        }
        panel(ui, list);
        panel(ui, detail);
        self.hands(ui, list.shrink(14.), detail.shrink(14.));
    }

    fn summary(&self, ui: &Ui, r: Rect) {
        let x = r.left();
        let y = r.top();
        if let Some(outcomes) = &self.outcomes {
            heading(ui, pos2(x, y + 11.), outcomes.title(self.seats), 17., TEXT);
        } else {
            heading(ui, pos2(x, y + 11.), "Range strategy", 19., TEXT);
        }
        right(
            ui,
            pos2(r.right(), y + 11.),
            format!(
                "Shove adds {} chips    ·    Call adds {} chips",
                number(self.prices[0]),
                number(self.prices[1])
            ),
            14.,
            TEXT,
        );
        let cols = [0.255, 0.43, 0.59, 0.75, 1.].map(|fraction| x + r.width() * fraction);
        label(ui, pos2(x, y + 42.), "Model", 13., MUTED);
        for (x, title) in cols.into_iter().zip([
            "Shove",
            "Call if shoved",
            "Shover gain",
            "Caller gain",
            "Rounds · stop",
        ]) {
            right(ui, pos2(x, y + 42.), title, 13., MUTED);
        }
        for (i, model) in self.reports.iter().enumerate() {
            let cy = y + 69. + i as f32 * 28.;
            let color = [MINT, GOLD][i];
            if let Some(outcomes) = &self.outcomes
                && i == 1
            {
                heading(ui, pos2(x, cy), outcomes.profile(), 15., color);
            } else {
                heading(ui, pos2(x, cy), self.labels()[i], 15., color);
            }
            let values = [
                frequency(&model.shove),
                frequency(&model.call),
                number(model.gain[0]),
                number(model.gain[1]),
            ];
            for (x, v) in cols.into_iter().zip(values) {
                right(ui, pos2(x, cy), v, 14., TEXT);
            }
            let (status, ink) = match model.stop {
                Stop::Time if model.gap <= self.targets[i] => ("Timed · met", GOLD),
                Stop::Time => ("Time · missed", CORAL),
                Stop::Iterations => ("Limit · missed", CORAL),
                Stop::Target => ("Target met", MINT),
                Stop::Cancelled => ("Cancelled", CORAL),
            };
            right(
                ui,
                pos2(r.right(), cy),
                format!("{}  ·  {status}", model.iterations),
                13.,
                ink,
            );
        }
        if let Some(outcomes) = &self.outcomes {
            paragraph(ui, r.with_min_y(y + 118.), outcomes.note(self.flat), MUTED);
            return;
        }
        paragraph(
            ui,
            r.with_min_y(y + 118.),
            if self.flat {
                "Every seat earns the same prize. All mixes have zero prize gain, so the ICM frequencies express no preference."
            } else {
                "Gain is what a seat can earn per deal by changing strategy alone, in chips or prize units. Idle seats can benefit too. Small gains do not prove equilibrium."
            },
            MUTED,
        );
    }

    fn hands(&mut self, ui: &mut Ui, r: Rect, detail: Rect) {
        let x = r.left();
        let y = r.top();
        let w = (r.width() - 6.) / 2.;
        for i in 0..2 {
            let active = i == self.caller as usize;
            let name = format!("Seat {} · {}", self.seats[i], ["Shove", "Call"][i]);
            if button(
                ui,
                rect(x + i as f32 * (w + 6.), y, w, 32.),
                &name,
                active.then_some(MINT),
            ) && !active
            {
                self.caller = !self.caller;
                self.search.clear();
                self.selected = 0;
                ui.ctx().request_discard("Switch push / fold seat");
            }
        }
        label(ui, pos2(x, y + 59.), "Find AKs or AcKc", 13., MUTED);
        let edit = rect(x + 111., y + 43., r.width() - 111., 31.);
        if fields::input(ui, edit, "Find combo", &mut self.search, false) {
            self.selected = 0;
        }
        if self.search.len() > 16 {
            self.search = "Too long".into();
            ui.ctx().request_discard("Bound hand search");
        }
        let role = self.caller as usize;
        let hands = self
            .reports
            .each_ref()
            .map(|m| if self.caller { &m.call } else { &m.shove });
        let query = self.search.trim().to_ascii_lowercase();
        let found: Vec<_> = self.rows[role]
            .iter()
            .filter(|h| h.keys.iter().any(|k| k.starts_with(&query)))
            .collect();
        label(
            ui,
            pos2(x, y + 94.),
            format!("Hands  {}", found.len()),
            13.,
            MUTED,
        );
        let cols = [x + r.width() * 0.61, r.right() - 10.];
        for (cx, title) in cols.into_iter().zip(
            self.outcomes
                .as_ref()
                .map_or(["Chips", "ICM"], |v| ["ICM", v.name()]),
        ) {
            right(ui, pos2(cx, y + 94.), title, 13., MUTED);
        }
        let list = r.with_min_y(y + 109.).with_max_y(r.bottom() - 45.);
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(("push list", role, &query))
                .max_rect(list),
        );
        child.shrink_clip_rect(list);
        // Fit whole rows at rest, including below the knockout controls.
        let spacing = child.spacing().item_spacing.y;
        let available = list.height() + spacing;
        let rows = (available / (32. + spacing)).round().max(1.);
        let height = available / rows - spacing;
        ScrollArea::vertical().show_rows(&mut child, height, found.len(), |ui, visible| {
            for i in visible {
                let row = found[i];
                let (_, tile) = ui.allocate_space(vec2(list.width() - 6., height));
                let b = hit(ui, tile, ("hand", row.index));
                b.widget_info(|| {
                    WidgetInfo::selected(Role::RadioButton, true, self.selected == i, &row.name)
                });
                if b.clicked() {
                    self.selected = i;
                }
                if i == self.selected || b.hovered() || b.has_focus() {
                    ui.painter().rect_filled(
                        tile,
                        6,
                        if i == self.selected {
                            rgb(33, 69, 74)
                        } else {
                            LINE
                        },
                    );
                }
                let cy = tile.center().y;
                heading(ui, pos2(x + 6., cy), &row.name, 15., TEXT);
                for j in 0..2 {
                    right(
                        ui,
                        pos2(cols[j], cy),
                        play(&hands[j][row.index]),
                        14.,
                        [MINT, GOLD][j],
                    );
                }
            }
        });
        if !found.is_empty()
            && found.len() <= 2
            && list.height() > found.len() as f32 * (height + spacing) + 78.
        {
            paragraph(
                ui,
                list.with_min_y(list.bottom() - 78.),
                if self.caller {
                    "Each rate shows how often the hand calls after a shove. The rest of the time it folds."
                } else {
                    "Each rate shows how often the hand shoves. The rest of the time it folds."
                },
                MUTED,
            );
        }
        ui.painter()
            .hline(r.x_range(), r.bottom() - 37., Stroke::new(1., LINE));
        let ev_y = r.bottom() - 15.;
        label(ui, pos2(x, ev_y), "Seat EV", 13., MUTED);
        ui.interact(
            r.with_min_y(r.bottom() - 36.),
            ui.make_persistent_id("seat ev"),
            Sense::hover(),
        )
        .on_hover_text(
            "Expected change per legal deal for this seat’s whole range, including opening folds.",
        );
        for (j, model) in self.reports.iter().enumerate() {
            right(
                ui,
                pos2(cols[j], ev_y),
                number(model.ev[role]),
                13.,
                [MINT, GOLD][j],
            );
        }
        if let Some(row) = found.get(self.selected) {
            inspect(
                ui,
                detail,
                row,
                hands.map(|h| &h[row.index]),
                self.seats[role],
                self.caller,
                self.labels(),
            );
        } else {
            paragraph(
                ui,
                detail,
                "No matching hand in this seat’s range. Try a class like AKs or clear the search.",
                GOLD,
            );
        }
    }
}

fn inspect(
    ui: &Ui,
    r: Rect,
    row: &Row,
    hands: [&Hand; 2],
    seat: usize,
    caller: bool,
    models: [&str; 2],
) {
    let x = r.left();
    let y = r.top();
    let action = if caller { "Call" } else { "Shove" };
    for (i, c) in hands[0].combo.cards.into_iter().enumerate() {
        card(ui, rect(x + 44. * i as f32, y, 38., 52.), c);
    }
    heading(ui, pos2(x + 96., y + 12.), &row.name, 20., TEXT);
    label(
        ui,
        pos2(x + 96., y + 40.),
        format!("Seat {seat}   ·   {action} or fold"),
        15.,
        TEXT,
    );
    right(
        ui,
        pos2(r.right(), y + 12.),
        format!("Weight {}", number(hands[0].combo.weight.into())),
        13.,
        MUTED,
    );
    let cols = [x + r.width() * 0.63, r.right()];
    let dy = (r.height() - 161.) / 5.;
    let cy = |i: usize| y + 108. + i as f32 * dy;
    label(ui, pos2(x, y + 77.), "This hand", 14., MUTED);
    for (i, title) in [
        format!("{action} frequency"),
        "Reach per deal".into(),
        "Fold EV".into(),
        format!("{action} EV"),
        format!("{action} − fold"),
    ]
    .iter()
    .enumerate()
    {
        label(
            ui,
            pos2(x, cy(i)),
            title,
            15.,
            if i == 4 { TEXT } else { MUTED },
        );
    }
    for (i, h) in hands.iter().enumerate() {
        let color = [MINT, GOLD][i];
        let end = cols[i];
        right(ui, pos2(end, y + 77.), models[i], 15., color);
        right(ui, pos2(end, cy(0)), play(h), 16., color);
        let bar = rect(end - r.width() * 0.245, cy(0) + 12., r.width() * 0.245, 4.);
        ui.painter().rect_filled(bar, 2, LINE);
        if h.ev.is_some() {
            ui.painter().rect_filled(
                bar.with_max_x(bar.left() + bar.width() * h.frequency as f32),
                2,
                color,
            );
        }
        right(ui, pos2(end, cy(1)), pct(h.reach), 14., TEXT);
        let values = h.ev.map(|[fold, play]| [fold, play, play - fold]);
        for j in 0..3 {
            let text = values.map_or_else(
                || "—".into(),
                |v| {
                    if j == 2 && v[j] > 0. {
                        format!("+{}", number(v[j]))
                    } else {
                        number(v[j])
                    }
                },
            );
            right(
                ui,
                pos2(end, cy(j + 2)),
                text,
                15.,
                if j == 2 { color } else { TEXT },
            );
        }
    }
    let note = if hands.iter().any(|h| h.ev.is_none()) {
        "A dash means no legal deal reaches this hand. Shared cards block deals."
    } else {
        "EV starts before posts. ICM estimates prizes at equal skill. Reach counts how often this hand gets here after blockers and prior actions."
    };
    paragraph(ui, r.with_min_y(r.bottom() - 52.), note, MUTED);
}
