use super::{fields, solve::Run, study::Stats};
use crate::desktop::{
    model::{chips, class, class_index, display_chips},
    paint::*,
};
use chop_solver::{
    cards::{Card, parse_board},
    solve::{ComboReport, NodeReport},
};
use eframe::egui::*;
use wsolver::{Stop, navigation::Kind};

const MODELS: [(&str, Color32); 2] = [("No rake", BLUE), ("Fee rule", MINT)];

pub(super) struct Comparison {
    pub rule: String,
    pub compact: Option<Stats>,
    runs: [Run; 2],
    hands: [Vec<Hand>; 2],
    node: usize,
    search: String,
    matches: Vec<usize>,
    selected: usize,
}

struct Hand {
    cards: [Card; 2],
    class: String,
    keys: [String; 3],
}

fn live(hand: &ComboReport) -> bool {
    hand.reach > 0. && hand.ev[0].is_some()
}

pub(super) fn number(value: f64) -> String {
    if value == 0. {
        return "0".into();
    }
    if value.abs() < 0.00001 || value.abs() >= 1000. {
        return format!("{value:.3e}");
    }
    format!("{value:.5}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .into()
}

fn pct(p: f32) -> String {
    if p > 0. && p < 0.0001 {
        return "<0.01%".into();
    }
    if p < 1. && p > 0.9999 {
        return ">99.99%".into();
    }
    format!("{:.2}%", p * 100.)
}

fn decision(node: &NodeReport) -> String {
    let seat = ["OOP", "IP"][node.player];
    match node.line.last().map(String::as_str) {
        None => "OOP starts".into(),
        Some("check") => "IP after check".into(),
        Some(_) => format!("{seat} vs {} bb", node.actions[1].amount),
    }
}

impl Comparison {
    pub fn new(runs: [Run; 2], rule: String) -> Result<Self, String> {
        let mut hands = [Vec::new(), Vec::new()];
        for node in &runs[0].nodes {
            if !hands[node.player].is_empty() {
                continue;
            }
            for h in &node.combos {
                let cards: [Card; 2] = parse_board(&h.cards)?
                    .try_into()
                    .map_err(|_| "Invalid hand")?;
                let name = h.cards.to_ascii_lowercase();
                let class = class(class_index(cards));
                let keys = [
                    format!("{}{}", &name[2..], &name[..2]),
                    name,
                    class.to_ascii_lowercase(),
                ];
                hands[node.player].push(Hand { cards, class, keys });
            }
        }
        let mut result = Self {
            rule,
            compact: None,
            runs,
            hands,
            node: 0,
            search: String::new(),
            matches: Vec::new(),
            selected: 0,
        };
        result.filter();
        Ok(result)
    }

    fn filter(&mut self) {
        let nodes = self.runs.each_ref().map(|r| &r.nodes[self.node]);
        let query = self.search.trim().to_ascii_lowercase();
        self.matches.clear();
        for (i, h) in self.hands[nodes[0].player].iter().enumerate() {
            if h.keys.iter().any(|s| s.starts_with(&query)) {
                self.matches.push(i);
            }
        }
        self.selected = self
            .matches
            .iter()
            .position(|&i| nodes.iter().all(|n| live(&n.combos[i])))
            .unwrap_or(0);
    }

    pub fn show(&mut self, ui: &mut Ui, summary: Rect, detail: Rect) {
        self.summary(ui, summary);
        let next = self.navigation(ui, detail);
        if next != self.node {
            self.node = next;
            self.search.clear();
            self.filter();
            ui.ctx().request_discard("Switch cash decision");
        }
        let body = detail.with_min_y(detail.top() + 48.);
        let list = body.with_max_x(body.left() + body.width() * 0.24);
        let table = body.with_min_x(list.right() + 24.);
        ui.painter()
            .vline(list.right() + 12., body.y_range(), Stroke::new(1., LINE));
        label(
            ui,
            list.min + vec2(0., 9.),
            "Find  ·  QQ or QhQs",
            13.,
            MUTED,
        );
        let search = list
            .with_min_y(list.top() + 25.)
            .with_max_y(list.top() + 55.);
        if fields::input(ui, search, "Cash combo", &mut self.search, false) {
            if self.search.len() > 16 {
                self.search = "Too long".into();
                ui.ctx().request_discard("Limit hand search");
            }
            self.filter();
        }
        let nodes = self.runs.each_ref().map(|r| &r.nodes[self.node]);
        let hands = &self.hands[nodes[0].player];
        let rows = list.with_min_y(list.top() + 65.);
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(("cash hands", self.node, &self.search))
                .max_rect(rows),
        );
        child.shrink_clip_rect(rows);
        ScrollArea::vertical().show_rows(&mut child, 32., self.matches.len(), |ui, visible| {
            for i in visible {
                let j = self.matches[i];
                let (_, tile) = ui.allocate_space(vec2(rows.width() - 7., 32.));
                let resp = hit(ui, tile, ("cash hand", j));
                if resp.clicked() {
                    self.selected = i;
                }
                let name = &nodes[0].combos[j].cards;
                resp.widget_info(|| {
                    WidgetInfo::selected(Role::RadioButton, true, self.selected == i, name)
                });
                if self.selected == i || resp.hovered() || resp.has_focus() {
                    ui.painter().rect_filled(
                        tile,
                        6,
                        if self.selected == i {
                            rgb(33, 69, 74)
                        } else {
                            LINE
                        },
                    );
                }
                let available = nodes.iter().all(|n| live(&n.combos[j]));
                heading(
                    ui,
                    tile.left_center() + vec2(9., 0.),
                    name,
                    15.,
                    if available { TEXT } else { MUTED },
                );
                right(
                    ui,
                    tile.right_center() - vec2(9., 0.),
                    if available { &hands[j].class } else { "—" },
                    14.,
                    MUTED,
                );
            }
        });
        if let Some(&index) = self.matches.get(self.selected) {
            if self.runs.iter().any(|run| run.stop != Stop::Target) {
                right(
                    ui,
                    table.right_top() + vec2(0., 16.),
                    "Provisional · target missed",
                    13.,
                    GOLD,
                );
            }
            let paid = self
                .compact
                .as_ref()
                .map_or(0., |s| s.lines[self.node].paid);
            actions(ui, table, nodes, index, &hands[index], paid);
        } else {
            paragraph(
                ui,
                table,
                "No matching hand for this seat. Check the board cards or clear the search.",
                GOLD,
            );
        }
    }

    fn navigation(&self, ui: &Ui, detail: Rect) -> usize {
        let count = self.runs[0].nodes.len();
        if let Some(stats) = &self.compact {
            let line = &stats.lines[self.node];
            let node = &self.runs[0].nodes[self.node];
            let seat = ["OOP", "IP"][node.player];
            let prev = rect(detail.right() - 148., detail.top(), 80., 34.);
            if button(ui, prev, "Previous", None) {
                return (self.node + count - 1) % count;
            }
            if button(
                ui,
                rect(prev.right() + 6., prev.top(), 62., 34.),
                "Next",
                None,
            ) {
                return (self.node + 1) % count;
            }
            let text = format!(
                "Decision {} / {count}    ·    {seat} to act    ·    {} bb committed",
                self.node + 1,
                display_chips(line.paid)
            );
            heading(ui, detail.min + vec2(0., 8.), text, 15., MINT);
            let trail = if line.path.is_empty() {
                "Street start"
            } else {
                &line.path
            };
            label(ui, detail.min + vec2(0., 30.), trail, 14., TEXT);
            return self.node;
        }
        let step = (detail.width() + 6.) / count as f32;
        for (i, node) in self.runs[0].nodes.iter().enumerate() {
            let tile = rect(
                detail.left() + i as f32 * step,
                detail.top(),
                step - 6.,
                34.,
            );
            if button(ui, tile, &decision(node), (i == self.node).then_some(MINT)) && i != self.node
            {
                return i;
            }
        }
        self.node
    }

    fn summary(&self, ui: &Ui, r: Rect) {
        let step = (r.height() - 20.) / 7.;
        let y = |i: f32| r.top() + 10. + i * step;
        heading(ui, pos2(r.left(), y(0.)), "Range avg  ·  bb", 16., TEXT);
        let names = [
            "OOP EV",
            "IP EV",
            "Expected rake",
            "OOP gain",
            "IP gain",
            "Mean gain (% pot)",
            "Stop  ·  rounds",
        ];
        let band = r
            .with_min_y(y(3.) - step * 0.48)
            .with_max_y(y(3.) + step * 0.48)
            .expand2(vec2(6., 0.));
        ui.painter().rect_filled(band, 6, WELL);
        for (i, name) in names.iter().enumerate() {
            label(
                ui,
                pos2(r.left(), y(i as f32 + 1.)),
                name,
                14.,
                if i == 2 { GOLD } else { MUTED },
            );
        }
        for (i, run) in self.runs.iter().enumerate() {
            let x = r.right() - (1 - i) as f32 * r.width() * 0.32;
            let (name, col) = MODELS[i];
            ui.painter()
                .text(pos2(x, y(0.)), Align2::RIGHT_CENTER, name, bold(16.), col);
            let p = run.score;
            for (j, v) in [p.ev[0], p.ev[1], p.expected_rake, p.gain[0], p.gain[1]]
                .into_iter()
                .enumerate()
            {
                right(
                    ui,
                    pos2(x, y(j as f32 + 1.)),
                    number(v),
                    15.,
                    if j == 2 { GOLD } else { TEXT },
                );
            }
            right(
                ui,
                pos2(x, y(6.)),
                format!("{}%", number(p.mean_gain_pct)),
                14.,
                col,
            );
            let status = match run.stop {
                Stop::Target => "Target met",
                Stop::Iterations => "Round limit",
                Stop::Deadline => "Time limit",
            };
            right(
                ui,
                pos2(x, y(7.)),
                format!("{status}  ·  {}", p.iterations),
                14.,
                if run.stop == Stop::Target { MINT } else { GOLD },
            );
        }
        let gains = r.with_min_y(y(3.5)).with_max_y(y(6.5));
        ui.interact(gains,ui.make_persistent_id("cash gain"),Sense::hover()).on_hover_ui(|ui| {
            ui.set_max_width(320.);
            ui.label("Gain is the extra EV a seat could earn by changing its strategy alone. The target uses the mean of both gains as a percentage of the gross pot.");
            for ((name,_),run) in MODELS.into_iter().zip(&self.runs) {
                let [a,b]=run.score.best_response_ev.map(number);
                ui.label(format!("{name} best response  ·  OOP {a} bb  ·  IP {b} bb"));
            }
        });
    }
}

fn actions(ui: &Ui, r: Rect, nodes: [&NodeReport; 2], index: usize, hand: &Hand, paid: f32) {
    let hands = nodes.map(|n| &n.combos[index]);
    let h = (r.height() * 0.23).clamp(49., 72.);
    for (i, c) in hand.cards.iter().enumerate() {
        card(
            ui,
            rect(r.left() + i as f32 * (h * 0.74 + 5.), r.top(), h * 0.74, h),
            *c,
        );
    }
    let x = r.left() + h * 1.48 + 20.;
    let seat = ["OOP", "IP"][nodes[0].player];
    heading(
        ui,
        pos2(x, r.top() + h * 0.29),
        format!("{seat}  ·  {}  ·  {}", hand.class, hands[0].cards),
        18.,
        TEXT,
    );
    label(
        ui,
        pos2(x, r.top() + h * 0.76),
        format!(
            "EV from spot start (bb)   ·   Hand weight {}",
            chips(hands[0].weight)
        ),
        14.,
        MUTED,
    );
    let top = r.top() + h + 25.;
    let col = |f: f32| r.left() + f * r.width();
    let freq = [0.40, 0.70];
    let ev = [0.56, 0.865];
    label(ui, pos2(r.left(), top), "Action (bb)", 13., MUTED);
    for (i, (model, color)) in MODELS.into_iter().enumerate() {
        right(ui, pos2(col(freq[i]), top), model, 13., color);
        right(ui, pos2(col(ev[i]), top), "EV", 13., MUTED);
    }
    right(ui, pos2(r.right(), top), "Shift", 13., MUTED);
    let span = (r.bottom() - top - 44.) / nodes[0].actions.len() as f32;
    for (k, a) in nodes[0].actions.iter().enumerate() {
        let y = top + 12. + (k as f32 + 0.5) * span;
        let (mut name, color) = study_action(a, k);
        match a.kind {
            Kind::Call => name = format!("Call {}", display_chips(a.amount - paid)),
            Kind::Raise => name = format!("Raise to {}", display_chips(a.amount)),
            Kind::AllIn if paid > 0. => name = format!("All-in to {}", display_chips(a.amount)),
            _ => {}
        }
        let width = ui
            .painter()
            .layout_no_wrap(name.clone(), FontId::proportional(14.), color)
            .size()
            .x;
        let size = 14. * ((col(freq[0]) - r.left() - 68.) / width).min(1.);
        label(ui, pos2(r.left(), y), name, size, color);
        for (i, hand) in hands.iter().enumerate() {
            let x = col(freq[i]);
            if let Some(v) = hand.ev[k].filter(|_| live(hand)) {
                let p = hand.strategy[k];
                right(ui, pos2(x, y - 3.), pct(p), 14., MODELS[i].1);
                right(ui, pos2(col(ev[i]), y - 3.), number(v.into()), 14., TEXT);
                let bar = rect(x - 62., y + 9., 62., 4.);
                ui.painter().rect_filled(bar, 2, LINE);
                ui.painter().rect_filled(
                    bar.with_max_x(bar.left() + p * bar.width()),
                    2,
                    MODELS[i].1,
                );
            } else {
                right(ui, pos2(x, y), "—", 14., MUTED);
                right(ui, pos2(col(ev[i]), y), "—", 14., MUTED);
            }
        }
        if hands.iter().all(|h| live(h)) {
            let delta = 100. * (hands[1].strategy[k] - hands[0].strategy[k]);
            right(
                ui,
                pos2(r.right(), y - 3.),
                if delta == 0. {
                    "0.00".into()
                } else if delta.abs() < 0.005 {
                    format!("{delta:+.1e}")
                } else {
                    format!("{delta:+.2}")
                },
                14.,
                TEXT,
            );
        }
    }
    let note = if hands.iter().any(|h| !live(h)) {
        "—  No live deal for this hand on that line."
    } else {
        "Shift is in percentage points. Variable rake can prevent convergence."
    };
    label(ui, r.left_bottom() - vec2(0., 8.), note, 13., MUTED);
}
