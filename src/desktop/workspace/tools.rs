mod boards;
mod cash;
mod deck;
mod deep;
mod flop_lab;
mod heads_up;
mod lab;
mod multi;
mod omaha;
mod preflop;
mod shove;
mod table;
mod three;
mod tournament;

use crate::desktop::{model::Setup, paint::*};
use eframe::egui::*;

#[derive(Default, PartialEq, Clone, Copy)]
pub(super) enum Tool {
    #[default]
    Tournament,
    Preflop,
    HeadsUp,
    Shove,
    Table,
    Late,
    Limps,
    ThreeBets,
    Deep,
    TurnLab,
    FlopLab,
    FlopDrill,
    ThroughDrill,
    CallDrill,
    JointStudy,
    SavedDrills,
    Defend,
    Cash,
    Three,
    ThreeStudy,
    Omaha,
    OmahaRiver,
    OmahaPreflop,
    OmahaLesson,
    Lab,
}

#[derive(Default)]
pub(super) struct Tools {
    active: Tool,
    tournament: tournament::Tournament,
    preflop: preflop::Preflop,
    heads_up: heads_up::Charts,
    shove: shove::PushFold,
    table: table::Table,
    flop_lab: Option<Box<flop_lab::Panel>>,
    turn_lab: Option<Box<deep::Lesson>>,
    deep: Option<Box<deep::Panel>>,
    cash: cash::Cash,
    three: three::Three,
    multi: Option<Box<multi::Workspace>>,
    omaha: omaha::Omaha,
    lab: Option<Box<lab::Lab>>,
}

impl Tools {
    pub(super) fn lesson_notice(&self) -> Option<&'static str> {
        self.multi
            .as_deref()
            .and_then(multi::Workspace::lesson_notice)
    }

    pub(super) fn open_accuracy(&mut self) {
        self.select(Tool::ThreeStudy);
        if self.lesson_notice().is_none() {
            self.multi.get_or_insert_default().open_accuracy();
        }
    }

    pub(super) fn open_raise_sizes(&mut self) {
        self.select(Tool::Limps);
        self.table.open_raise_sizes();
    }

    pub(super) fn open_sizing(&mut self) {
        self.select(Tool::ThreeStudy);
        if self.lesson_notice().is_none() {
            self.multi.get_or_insert_default().open_sizing();
        }
    }

    pub(super) fn open_river(&mut self) {
        self.select(Tool::ThreeStudy);
        if self.lesson_notice().is_none() {
            self.multi.get_or_insert_default().open_river();
        }
    }

    pub(super) fn open_all_in(&mut self) {
        self.select(Tool::ThreeStudy);
        if self.lesson_notice().is_none() {
            self.multi.get_or_insert_default().open_all_in();
        }
    }

    pub(super) fn method_notice(&self, long: bool) -> Option<(bool, &'static str)> {
        self.lab.as_deref().and_then(|lab| lab.method_notice(long))
    }

    pub(super) fn import_tournament(&mut self) {
        self.select(Tool::Tournament);
        self.tournament.open_import();
    }

    pub(super) fn compare_methods(&mut self, ui: &Ui, long: bool) {
        self.select(Tool::Lab);
        self.lab.get_or_insert_default().compare_methods(ui, long);
    }

    pub(super) fn omaha_size_notice(&self) -> Option<&'static str> {
        self.omaha.size_notice()
    }

    pub(super) fn omaha_menu_notice(&self) -> Option<&'static str> {
        self.omaha.menu_notice()
    }

    pub(super) fn omaha_locks(&mut self) {
        self.select(Tool::Omaha);
        self.omaha.open_locks();
    }

    pub(super) fn omaha_menu(&mut self) {
        self.select(Tool::Omaha);
        self.omaha.open_menu();
    }

    pub(super) fn omaha_group_notice(&self) -> Option<&'static str> {
        self.omaha.group_notice()
    }

    pub(super) fn omaha_groups(&mut self) {
        self.select(Tool::Omaha);
        self.omaha.open_groups();
    }

    pub(super) fn omaha_sizes(&mut self) {
        self.select(Tool::Omaha);
        self.omaha.open_sizes();
    }

    pub(super) fn omaha_setups(&mut self) {
        self.select(Tool::Omaha);
        self.omaha.open_setups();
    }

    pub(super) fn select(&mut self, tool: Tool) {
        if self.heads_up.visit.is_some() {
            // Leaving the lesson should keep its source chart.
            self.heads_up.visit = None;
        } else if self.active == Tool::HeadsUp && tool != self.active {
            self.heads_up.leave();
        }
        if tool == Tool::SavedDrills {
            self.table.refresh_drills();
        }
        self.active = tool;
        if tool == Tool::HeadsUp {
            self.heads_up.focus = true;
        }
        if tool == Tool::Late {
            self.table.focus_late();
        }
        if tool == Tool::OmahaLesson {
            self.omaha.lesson.focus_prompt = true;
        } else if tool == Tool::OmahaPreflop {
            self.omaha.preflop.focus_prompt = true;
        }
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        body: Rect,
        gap: f32,
        study: &Setup,
        busy: bool,
    ) -> Option<Setup> {
        let strip = body.with_max_y(body.top() + 26. + gap);
        let compact = strip.width() < 1160.;
        let mut x = strip.left();
        for (tool, name, text_width) in [
            (Tool::Tournament, "Tournament ICM", 120.),
            (Tool::Preflop, "Preflop", 66.),
            (Tool::Shove, "Push / fold", 82.),
            (Tool::Table, "Table", 48.),
            (Tool::Cash, "Cash games", 92.),
            (Tool::Three, "Three-way", 82.),
            (Tool::Omaha, "Omaha", 62.),
            (Tool::Lab, "Solver lab", 76.),
        ] {
            let tab = rect(
                x,
                strip.top(),
                text_width + if compact { 0. } else { 16. },
                strip.height(),
            );
            let response = hit(ui, tab, ("tool", name));
            let active = self.active == tool
                || (tool == Tool::Table
                    && matches!(
                        self.active,
                        Tool::Late
                            | Tool::Limps
                            | Tool::ThreeBets
                            | Tool::FlopDrill
                            | Tool::ThroughDrill
                            | Tool::CallDrill
                            | Tool::JointStudy
                            | Tool::SavedDrills
                            | Tool::Deep
                            | Tool::TurnLab
                            | Tool::FlopLab
                            | Tool::Defend
                    ))
                || (tool == Tool::Three && self.active == Tool::ThreeStudy)
                || (tool == Tool::Preflop && self.active == Tool::HeadsUp)
                || (tool == Tool::Omaha
                    && matches!(
                        self.active,
                        Tool::OmahaRiver | Tool::OmahaLesson | Tool::OmahaPreflop
                    ));
            let color = nav_tab(ui, &response, name, active);
            if response.clicked() && !active {
                self.select(tool);
                ui.ctx().request_discard("Switch tools");
            }
            ui.painter().text(
                tab.center() - vec2(0., 1.),
                Align2::CENTER_CENTER,
                name,
                bold(if compact { 14. } else { 15. }),
                color,
            );
            x = tab.right() + if compact { 4. } else { 6. };
        }
        let body = body.with_min_y(strip.bottom() + gap);
        if self.active == Tool::HeadsUp
            && self
                .heads_up
                .show_lesson(ui, strip.with_min_x(x + gap), body, gap, &mut self.table)
        {
            return None;
        }
        let description = match self.active {
            Tool::Tournament => self.tournament.modes(ui, strip.with_min_x(x + gap)),
            Tool::Preflop | Tool::HeadsUp => {
                if let Some(mode) = modes(
                    ui,
                    strip.with_min_x(x + gap),
                    self.active,
                    "Preflop mode",
                    &[
                        (
                            Tool::Preflop,
                            "Raise or shove",
                            0.46,
                            "Heads-up chip EV in big blinds. No limps, flats, postflop or ICM.",
                        ),
                        (
                            Tool::HeadsUp,
                            "Heads-up charts",
                            0.54,
                            "Explore every starting hand with limps, raises and all-ins.",
                        ),
                    ],
                ) {
                    self.select(mode);
                    ui.ctx().request_discard("Switch preflop mode");
                    return None;
                }
                ""
            }
            Tool::Lab => "Heads-up  ·  No rake or locks  ·  Opening strategy only",
            Tool::Table
            | Tool::Late
            | Tool::Limps
            | Tool::ThreeBets
            | Tool::FlopDrill
            | Tool::ThroughDrill
            | Tool::CallDrill
            | Tool::JointStudy
            | Tool::SavedDrills
            | Tool::Deep
            | Tool::TurnLab
            | Tool::FlopLab
            | Tool::Defend => {
                let r = strip.with_min_x(x + gap);
                let narrow = r.width() < 452.;
                let open = r.with_min_x(r.right() - if narrow { 111. } else { 146. });
                let main = self.active == Tool::Table;
                let title = if main {
                    "Button & blinds"
                } else {
                    "Back to Table"
                };
                if button(ui, open, title, main.then_some(MINT)) {
                    self.select(if main { Tool::Late } else { Tool::Table });
                    ui.ctx().request_discard("Changed table study");
                    return None;
                }
                if main {
                    let width = if narrow {
                        (open.left() - r.left() - 18.) / 3.
                    } else {
                        96.
                    };
                    let drill = r
                        .with_min_x(open.left() - 6. - width)
                        .with_max_x(open.left() - 6.);
                    let over = drill.translate(vec2(-width - 6., 0.));
                    let pots = over.translate(vec2(-width - 6., 0.));
                    if button(ui, pots, "Limp pots", None) {
                        self.select(Tool::Limps);
                        ui.ctx().request_discard("Open six-seat pot");
                        return None;
                    }
                    if button(ui, over, "3-bet pots", Some(GOLD)) {
                        self.select(Tool::ThreeBets);
                        ui.ctx().request_discard("Open a squeeze");
                        return None;
                    }
                    if button(ui, drill, "Defend BB", Some(BLUE)) {
                        self.select(Tool::Defend);
                        ui.ctx().request_discard("Defend the big blind");
                        return None;
                    }
                    if pots.left() - r.left() >= 210. {
                        label(ui, r.left_center(), self.table.caption(), 14., MUTED);
                    }
                } else {
                    let status = if self.active == Tool::FlopLab {
                        "Flop lab   ·   No rake"
                    } else if self.active == Tool::TurnLab {
                        "Turn lab   ·   No rake"
                    } else if self.active == Tool::Deep {
                        if self.deep.as_ref().is_some_and(|d| d.on_board()) {
                            "Postflop   ·   No rake"
                        } else {
                            "Preflop   ·   No rake"
                        }
                    } else if matches!(
                        self.active,
                        Tool::Late
                            | Tool::Limps
                            | Tool::ThreeBets
                            | Tool::FlopDrill
                            | Tool::ThroughDrill
                            | Tool::CallDrill
                            | Tool::JointStudy
                            | Tool::SavedDrills
                    ) {
                        "100 bb each   ·   No rake"
                    } else {
                        "Big blind   ·   No rake"
                    };
                    let font = if r.width() < 364. { 13. } else { 15. };
                    let shortcut = match self.active {
                        Tool::ThreeBets => Some(("Play a flop", Tool::FlopDrill)),
                        Tool::FlopDrill
                        | Tool::ThroughDrill
                        | Tool::CallDrill
                        | Tool::JointStudy
                        | Tool::Limps => Some(("Saved drills", Tool::SavedDrills)),
                        Tool::SavedDrills => Some(("Call or fold?", Tool::CallDrill)),
                        _ => None,
                    };
                    if self.active == Tool::Deep {
                        let play = open.translate(vec2(-open.width() - 7., 0.));
                        if self.deep.get_or_insert_default().setups(ui, play) {
                            return None;
                        }
                        if play.left() - r.left() >= 163. {
                            label(ui, r.left_center(), status, font, MUTED);
                        }
                    } else if let Some((caption, next)) = shortcut {
                        let play = open.translate(vec2(-open.width() - 7., 0.));
                        if button(ui, play, caption, Some(BLUE)) {
                            self.select(next);
                            ui.ctx().request_discard("Switch table practice");
                            return None;
                        }
                        if play.left() - r.left() >= 198. {
                            label(ui, r.left_center(), status, font, MUTED);
                        }
                    } else {
                        label(ui, r.left_center(), status, font, MUTED);
                    }
                }
                ""
            }
            Tool::Omaha | Tool::OmahaRiver | Tool::OmahaLesson | Tool::OmahaPreflop => {
                if let Some(mode) = omaha_mode(ui, strip.with_min_x(x + gap), self.active) {
                    self.select(mode);
                    ui.ctx().request_discard("Switch Omaha mode");
                    return None;
                }
                ""
            }
            Tool::Three | Tool::ThreeStudy => {
                if let Some(mode) = modes(
                    ui,
                    strip.with_min_x(x + gap),
                    self.active,
                    "Three-way mode",
                    &[
                        (
                            Tool::Three,
                            "Quick solve",
                            0.45,
                            "Turn or river. No rake or raises.",
                        ),
                        (
                            Tool::ThreeStudy,
                            "Three-way study",
                            0.55,
                            "Explore a whole postflop hand with uneven stacks, raises and side pots.",
                        ),
                    ],
                ) {
                    self.select(mode);
                    ui.ctx().request_discard("Change three-way mode");
                    return None;
                }
                ""
            }
            Tool::Cash => {
                self.cash.modes(ui, strip.with_min_x(x + gap));
                ""
            }
            Tool::Shove => "Two active seats. Ties restore both stacks.",
        };
        if !description.is_empty() {
            let caption = ui.painter().layout(
                description.into(),
                FontId::proportional(if strip.width() < 1120. { 14. } else { 15. }),
                MUTED,
                strip.right() - x - gap,
            );
            ui.painter().galley(
                pos2(x + gap, strip.center().y - caption.size().y / 2.),
                caption,
                MUTED,
            );
        }
        match self.active {
            Tool::Tournament => self.tournament.show(ui, body, gap, study),
            Tool::HeadsUp => return self.heads_up.show(ui, body, gap, busy),
            Tool::Preflop => self.preflop.show(ui, body, gap),
            Tool::Shove => self.shove.show(ui, body, gap),
            Tool::Table => self.table.show(ui, body, gap, None),
            Tool::Late => self.table.show_late(ui, body, gap),
            Tool::Limps => self.table.limps(ui, body, gap),
            Tool::ThreeBets => self.table.squeeze(ui, body, gap),
            Tool::FlopDrill => self.table.flop_drill(ui, body, gap, table::Lesson::Flop),
            Tool::ThroughDrill => self.table.flop_drill(ui, body, gap, table::Lesson::Through),
            Tool::JointStudy => self.table.flop_drill(ui, body, gap, table::Lesson::Joint),
            Tool::CallDrill => self.table.flop_drill(ui, body, gap, table::Lesson::Call),
            Tool::SavedDrills => self.table.saved_drills(ui, body),
            Tool::FlopLab => self.flop_lab.get_or_insert_default().show(ui, body, gap),
            Tool::TurnLab => self.turn_lab.get_or_insert_default().show(ui, body, gap),
            Tool::Deep => self.deep.get_or_insert_default().show(ui, body, gap),
            Tool::Defend => self.table.defend(ui, body, gap),
            Tool::Cash => self.cash.show(ui, body, gap, study),
            Tool::Three => self.three.show(ui, body, gap),
            Tool::ThreeStudy => self.multi.get_or_insert_default().show(ui, body, gap),
            Tool::Omaha | Tool::OmahaRiver => {
                self.omaha.show(ui, body, gap, self.active == Tool::Omaha)
            }
            Tool::OmahaLesson => self.omaha.lesson.show(ui, body, gap),
            Tool::OmahaPreflop => self.omaha.preflop.show(ui, body, gap),
            Tool::Lab => self.lab.get_or_insert_default().show(ui, body, study),
        }
        None
    }
}

// Keep the same targets and focus IDs when the window changes size.
fn omaha_mode(ui: &Ui, area: Rect, current: Tool) -> Option<Tool> {
    let items = [
        (
            Tool::Omaha,
            "Explore streets",
            0.34,
            "Play through a solved hand in chips or tournament prizes.",
        ),
        (
            Tool::OmahaLesson,
            "Try Omaha",
            0.24,
            "Learn to use two hole cards and three board cards.",
        ),
        (
            Tool::OmahaRiver,
            "Quick river",
            0.24,
            "Compare bets on a single Omaha river.",
        ),
        (
            Tool::OmahaPreflop,
            "Preflop",
            0.18,
            "Face a shove on the button with four cards.",
        ),
    ];
    modes(ui, area, current, "Omaha mode", &items)
}

fn modes(
    ui: &Ui,
    area: Rect,
    current: Tool,
    family: &str,
    items: &[(Tool, &str, f32, &str)],
) -> Option<Tool> {
    let group = area.with_max_x(area.left() + area.width().min(436.));
    let p = ui.painter();
    p.rect_filled(group, 10, PANEL);
    outline(ui, group, 10, rgb(66, 82, 102));
    let width = group.width() - 4. * (items.len() - 1) as f32;
    let mut left = area.left();
    for &(mode, name, share, hint) in items {
        let r = rect(left, area.top(), width * share, area.height());
        let selected = mode == current;
        let b = hit(ui, r, (family, name));
        let color = nav_tab(ui, &b, &format!("{family}, {name}"), selected);
        ui.ctx()
            .accesskit_node_builder(b.id, |n| n.set_description(hint));
        if mode != items[0].0 {
            p.vline(
                left - 2.,
                r.center().y - 8. ..=r.center().y + 8.,
                Stroke::new(1., LINE),
            );
        }
        p.text(
            r.center() - vec2(0., 1.),
            Align2::CENTER_CENTER,
            name,
            bold(if group.width() < 346. { 13. } else { 14. }),
            color,
        );
        if b.clicked() && !selected {
            return Some(mode);
        }
        b.on_hover_text(hint);
        left = r.right() + 4.;
    }
    None
}
