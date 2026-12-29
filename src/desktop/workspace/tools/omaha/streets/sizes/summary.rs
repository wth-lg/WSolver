use super::super::view::shortcut;
use super::{Report, Seat, name, prices};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::equity::omaha::postflop::sizing::SizeChoice;

pub(super) struct Summary {
    groups: Vec<SizeChoice>,
    pot: f64,
    limit: usize,
    pub open: bool,
}

// Hundredths of one percent of the starting pot.
const LIMITS: [u16; 4] = [1, 10, 100, 300];

fn ceiling(v: f64) -> String {
    format!("{:.3}", (v * 1000.).ceil() / 1000.)
}

fn gain(c: &SizeChoice) -> String {
    if c.bets == 0 {
        return "—".into();
    }
    let lo = (c.gain.low * 1000.).floor() / 1000.;
    format!("{lo:.3} to {}", ceiling(c.gain.high))
}

impl Summary {
    pub(super) fn new(report: &Report, selected: &mut usize) -> Option<Self> {
        let groups = report.by_size()?;
        let state = Self {
            groups,
            pot: report.rows[0].candidate.game.pot.into(),
            limit: 1,
            open: true,
        };
        *selected = state.suggested().example;
        Some(state)
    }

    pub(super) fn toggle(&mut self, selected: &mut usize) {
        self.open = !self.open;
        if self.open {
            *selected = self.suggested().example;
        }
    }

    fn allowed(&self) -> f64 {
        self.pot * f64::from(LIMITS[self.limit]) / 10000.
    }

    fn cost(&self, group: &SizeChoice) -> String {
        // A whole-chip pot and a limit in basis points can require four
        // decimal places. Rounding outward must not cross a satisfied limit.
        let hi = group.cost.high;
        if hi <= self.allowed() && (hi * 1000.).ceil() / 1000. > self.allowed() {
            return format!("{:.4}", self.allowed());
        }
        ceiling(hi)
    }

    fn suggested(&self) -> &SizeChoice {
        // The reference uses every price and always costs zero.
        self.groups
            .iter()
            .find(|g| g.cost.high <= self.allowed())
            .unwrap()
    }

    pub(super) fn show(&mut self, ui: &Ui, r: Rect, report: &Report, selected: &mut usize) {
        let at = |x: f32, y: f32| pos2(r.left() + r.width() * x, r.top() + y);
        let title = match self.suggested().bets {
            0 => "Try checking every hand",
            1 => "Try one bet size",
            2 => "Try two bet sizes",
            3 => "Try three bet sizes",
            _ => "Keep all four for this limit",
        };
        let seat = if report.seat == Seat::Oop {
            "OOP"
        } else {
            "IP"
        };
        let info = format!(
            "{seat}   ·   Your limit is {} chips. The suggested menu gives up at most {}.",
            self.allowed(),
            self.cost(self.suggested())
        );
        heading(ui, at(0., 14.), title, 22., MINT);
        label(ui, at(0., 43.), &info, 15., TEXT);
        readout(ui, r.with_max_y(r.top() + 54.), "size tip", || {
            format!("{title}. {info}")
        });
        label(ui, at(0., 85.), "Max cost  ·  % of pot", 15., MUTED);
        let w = (r.width() - 182.) / LIMITS.len() as f32;
        for (i, pct) in LIMITS.into_iter().enumerate() {
            let b = rect(r.left() + 182. + i as f32 * w, r.top() + 67., w - 6., 36.);
            let active = self.limit == i;
            let text = format!("{}%", f64::from(pct) / 100.);
            let choice = button_response(ui, b, &text, active.then_some(BLUE));
            choice.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    choice.enabled(),
                    active,
                    format!("Allow {text} of pot"),
                )
            });
            ui.ctx()
                .accesskit_node_builder(choice.id, |node| node.set_selected(active));
            if choice.clicked() {
                self.limit = i;
                *selected = self.suggested().example;
                ui.ctx().request_discard("Change allowed cost");
            }
        }
        for (x, title) in [
            (0.02, "Bets"),
            (0.2, "Example  ·  chips"),
            (0.46, "Gain over one fewer"),
            (0.82, "Max cost"),
        ] {
            label(ui, at(x, 130.), title, 14., MUTED);
        }
        let current = report.rows[*selected].candidate.amounts.len();
        let last = self.groups.len() - 1;
        let next = if shortcut(ui, Key::ArrowDown) {
            Some((current + 1).min(last))
        } else if shortcut(ui, Key::ArrowUp) {
            Some(current.saturating_sub(1))
        } else if shortcut(ui, Key::Home) {
            Some(0)
        } else if shortcut(ui, Key::End) {
            Some(last)
        } else {
            None
        };
        if let Some(i) = next {
            *selected = self.groups[i].example;
            ui.memory_mut(|m| m.move_focus(FocusDirection::None));
        }
        let height = ((r.height() - 249.) / self.groups.len() as f32).min(59.);
        for c in &self.groups {
            let y = 146. + height * c.bets as f32;
            let area = Rect::from_min_size(at(0., y), vec2(r.width(), height - 4.));
            let choice = hit(ui, area, ("size group", c.bets));
            if next == Some(c.bets) {
                choice.request_focus();
            }
            if choice.clicked() {
                *selected = c.example;
            }
            let selected = *selected == c.example;
            let tip = c.bets == self.suggested().bets;
            let accent = if tip { MINT } else { BLUE };
            let bg = match (selected, tip) {
                (true, true) => rgb(23, 57, 61),
                (true, false) => rgb(35, 52, 79),
                _ if choice.hovered() => rgb(36, 45, 61),
                _ => WELL,
            };
            ui.painter().rect_filled(area, 8, bg);
            if selected || choice.has_focus() {
                outline(ui, area, 8, if choice.has_focus() { TEXT } else { accent });
            }
            let y = y + area.height() / 2.;
            let bet = &report.rows[c.example].candidate;
            let label_count = if tip {
                format!("{}   ·   Try", c.bets)
            } else {
                c.bets.to_string()
            };
            let chips = name(bet, true);
            let change = gain(c);
            let cost = self.cost(c);
            heading(
                ui,
                at(0.02, y),
                &label_count,
                15.,
                if tip { MINT } else { MUTED },
            );
            heading(ui, at(0.2, y), &chips, 15., TEXT);
            label(ui, at(0.46, y), &change, 15., TEXT);
            heading(
                ui,
                at(0.82, y),
                &cost,
                15.,
                if c.cost.high <= self.allowed() {
                    MINT
                } else {
                    TEXT
                },
            );
            choice.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    choice.enabled(),
                    selected,
                    format!(
                        "{} {}. {chips}. Gain over one fewer {change}. Max cost {cost} chips. {}",
                        c.bets,
                        if c.bets == 1 { "bet" } else { "bets" },
                        if tip { "Suggested." } else { "" }
                    ),
                )
            });
            ui.ctx()
                .accesskit_node_builder(choice.id, |node| node.set_selected(selected));
        }

        let group = &self.groups[report.rows[*selected].candidate.amounts.len()];
        let bet = &report.rows[*selected].candidate;
        let picked = match group.bets {
            0 => "Check only".into(),
            _ => format!("Bet {} chips", prices(bet)),
        };
        let peers = match (group.bets, group.contenders.len()) {
            (0, _) => "No opening bet".into(),
            (k, _) if k == last => "All available prices".into(),
            (_, 1) => "One clear leader at this count".into(),
            (_, n) => format!("{n} menus too close to separate"),
        };
        let caption = format!("{picked}   ·   {peers}");
        let detail = "Gain compares the best menus at each count. Max cost is what this example could give up against all prices. Choose All games to see each result.";
        let foot = at(0., 146. + height * self.groups.len() as f32 + 22.);
        heading(ui, foot, &caption, 17., TEXT);
        let note = r.with_min_y(foot.y + 19.);
        paragraph(ui, note, detail, MUTED);
        readout(ui, note, "cost and gain", || format!("{caption}. {detail}"));
    }
}
