mod cash;
mod omaha;
mod preflop;
mod shove;
mod table;
mod three;
mod tournament;

use crate::desktop::paint::*;
use eframe::egui::*;

#[derive(Default, PartialEq, Clone, Copy)]
enum Tool {
    #[default]
    Tournament,
    Preflop,
    Shove,
    Table,
    Cash,
    Three,
    Omaha,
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
}

impl Tools {
    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let strip = body.with_max_y(body.top() + 26. + gap);
        let mut x = strip.left();
        for (tool, name, text_width) in [
            (Tool::Tournament, "Tournament ICM", 120.),
            (Tool::Preflop, "Preflop", 66.),
            (Tool::Shove, "Push / fold", 82.),
            (Tool::Table, "Table", 48.),
            (Tool::Cash, "Cash river", 78.),
            (Tool::Three, "Three-way", 82.),
            (Tool::Omaha, "Omaha river", 96.),
        ] {
            let tab = rect(
                x,
                strip.top(),
                text_width + 2. * gap.min(8.),
                strip.height(),
            );
            let response = hit(ui, tab, ("tool", name));
            let active = self.active == tool;
            response.widget_info(|| WidgetInfo::selected(Role::Tab, true, active, name));
            if response.clicked() {
                self.active = tool;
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
                bold(15.),
                if active { MINT } else { TEXT },
            );
            x = tab.right() + 6.;
        }
        let description = match self.active {
            Tool::Tournament => {
                "Explore prize value. In an all-in, each seat risks the smaller stack."
            }
            Tool::Preflop => {
                "Heads-up chip EV in big blinds   ·   No limps, flat calls, postflop play or ICM."
            }
            Tool::Table => "Restricted preflop   ·   No rake",
            Tool::Omaha => "PLO4 high  ·  Heads-up, no raises or rake.",
            Tool::Three => "All seats contest the starting pot   ·   No rake or raises.",
            Tool::Cash => "Fixed river   ·   No raises   ·   Blank bet means check only.",
            Tool::Shove => {
                "Two active seats   ·   Other stacks sit out. Ties restore the starting stacks."
            }
        };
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
        let body = body.with_min_y(strip.bottom() + gap);
        match self.active {
            Tool::Tournament => self.tournament.show(ui, body, gap),
            Tool::Preflop => self.preflop.show(ui, body, gap),
            Tool::Shove => self.shove.show(ui, body, gap),
            Tool::Table => self.table.show(ui, body, gap),
            Tool::Cash => self.cash.show(ui, body, gap),
            Tool::Three => self.three.show(ui, body, gap),
            Tool::Omaha => self.omaha.show(ui, body, gap),
        }
    }
}
