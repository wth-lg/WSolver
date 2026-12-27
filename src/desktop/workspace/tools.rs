mod preflop;
mod tournament;

use crate::desktop::paint::*;
use eframe::egui::*;

#[derive(Default, PartialEq, Clone, Copy)]
enum Tool {
    #[default]
    Tournament,
    Preflop,
}

#[derive(Default)]
pub(super) struct Tools {
    active: Tool,
    tournament: tournament::Tournament,
    preflop: preflop::Preflop,
}

impl Tools {
    pub fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let strip = body.with_max_y(body.top() + 26. + gap);
        let mut x = strip.left();
        for (tool, name, width) in [
            (Tool::Tournament, "Tournament ICM", 156.),
            (Tool::Preflop, "Preflop", 102.),
        ] {
            let tab = rect(x, strip.top(), width, strip.height());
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
                "Heads-up chip EV   ·   Raise or fold, shove or fold, call or fold. No flats, limps or postflop."
            }
        };
        label(ui, pos2(x + gap, strip.center().y), description, 15., MUTED);
        let body = body.with_min_y(strip.bottom() + gap);
        match self.active {
            Tool::Tournament => self.tournament.show(ui, body, gap),
            Tool::Preflop => self.preflop.show(ui, body, gap),
        }
    }
}
