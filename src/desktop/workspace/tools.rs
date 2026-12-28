mod cash;
mod lab;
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
    Shove,
    Table,
    Cash,
    Three,
    Omaha,
    OmahaRiver,
    OmahaLesson,
    Lab,
}

#[derive(Default)]
pub(super) struct Tools {
    active: Tool,
    tournament: tournament::Tournament,
    preflop: preflop::Preflop,
    shove: shove::PushFold,
    table: table::Table,
    cash: cash::Cash,
    three: three::Three,
    omaha: omaha::Omaha,
    lab: Option<Box<lab::Lab>>,
}

impl Tools {
    pub(super) fn select(&mut self, tool: Tool) {
        self.active = tool;
        if tool == Tool::OmahaLesson {
            self.omaha.lesson.focus_prompt = true;
        }
    }

    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32, study: &Setup) {
        let strip = body.with_max_y(body.top() + 26. + gap);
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
                text_width + if strip.width() < 1120. { 10. } else { 16. },
                strip.height(),
            );
            let response = hit(ui, tab, ("tool", name));
            let active = self.active == tool
                || (tool == Tool::Omaha
                    && matches!(self.active, Tool::OmahaRiver | Tool::OmahaLesson));
            response.widget_info(|| WidgetInfo::selected(Role::Tab, true, active, name));
            if response.clicked() && !active {
                self.select(tool);
                ui.ctx().request_discard("Switch tools");
            }
            let fill = if active { rgb(24, 57, 61) } else { PANEL };
            ui.painter().rect_filled(tab, 9, fill);
            if response.hovered() || response.has_focus() {
                outline(ui, tab, 9, MINT);
            }
            ui.painter().text(
                tab.center(),
                Align2::CENTER_CENTER,
                name,
                bold(if strip.width() < 1120. { 14. } else { 15. }),
                if active { MINT } else { TEXT },
            );
            x = tab.right() + 6.;
        }
        let description = match self.active {
            Tool::Tournament => {
                self.tournament.modes(ui, strip.with_min_x(x + gap));
                ""
            }
            Tool::Preflop => "HU chip EV in bb. No limps, flats, postflop or ICM.",
            Tool::Lab => "Heads-up  ·  No rake or locks  ·  Opening strategy only",
            Tool::Table => self.table.caption(),
            Tool::Omaha | Tool::OmahaRiver | Tool::OmahaLesson => {
                // Keep the two other destinations in the space beside the tool tabs.
                let mut left = x + gap;
                for (tool, name, width) in [
                    (Tool::Omaha, "Explore streets", 125.),
                    (Tool::OmahaLesson, "Try Omaha", 102.),
                    (Tool::OmahaRiver, "Quick river", 102.),
                ] {
                    if self.active == tool {
                        continue;
                    }
                    let r = rect(left, strip.top(), width, strip.height());
                    if omaha::lesson::action(ui, r, name, tool == Tool::OmahaLesson) {
                        self.select(tool);
                        ui.ctx().request_discard("Switch Omaha mode");
                        return;
                    }
                    left += width + 8.;
                }
                ""
            }
            Tool::Three => "All seats contest the starting pot   ·   No rake or raises.",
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
        let body = body.with_min_y(strip.bottom() + gap);
        match self.active {
            Tool::Tournament => self.tournament.show(ui, body, gap),
            Tool::Preflop => self.preflop.show(ui, body, gap),
            Tool::Shove => self.shove.show(ui, body, gap),
            Tool::Table => self.table.show(ui, body, gap),
            Tool::Cash => self.cash.show(ui, body, gap, study),
            Tool::Three => self.three.show(ui, body, gap),
            Tool::Omaha | Tool::OmahaRiver => {
                self.omaha.show(ui, body, gap, self.active == Tool::Omaha)
            }
            Tool::OmahaLesson => self.omaha.lesson.show(ui, body, gap),
            Tool::Lab => self.lab.get_or_insert_default().show(ui, body, study),
        }
    }
}
