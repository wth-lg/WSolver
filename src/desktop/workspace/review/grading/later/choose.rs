use super::*;
use wsolver::postflop::update::{Method, Predictive, Schedule};

fn hint(trial: Trial) -> &'static str {
    match trial {
        Trial::Regular(Method::Standard(m)) => match m {
            Schedule::Stock => "Start here. Later rounds carry more weight.",
            Schedule::Hs15 => "Shifts the weights as training nears its round limit.",
            Schedule::Hs30 => "Gives early play even less weight than HS-15.",
            Schedule::CfrPlus => "Clears negative regrets after each round.",
            Schedule::DcfrPlus => "Clears negative regrets and discounts positive ones.",
            Schedule::Dcfr => "Gives earlier rounds more weight than Stock does.",
        },
        Trial::Regular(Method::Predictive(m)) => match m {
            Predictive::PcfrPlus => "Uses the latest regret to forecast the next update.",
            Predictive::PdcfrPlus => "Forecasts the next update and discounts past regrets.",
            Predictive::Half => "Experimental. Halves the PCFR+ forecast.",
        },
        Trial::Wop => "Experimental. Averages from round 501 onward.",
    }
}

impl Comparison {
    pub(super) fn choose(&mut self, ui: &mut Ui, r: Rect, grade: &Analysis) -> Option<usize> {
        let p = r.min;
        let title = self.first.map_or_else(
            || "Choose a method".to_owned(),
            |i| format!("Compare {} with another method", self.slots[i].method.title),
        );
        heading(ui, p + vec2(0., 17.), &title, 23., TEXT);
        readout(ui, rect(p.x, p.y, 610., 34.), "method title", || {
            title.clone()
        });
        if self.first.is_none()
            && button(
                ui,
                rect(r.right() - 301., p.y, 138., 34.),
                "All methods",
                Some(MINT),
            )
            && !repeating(ui)
        {
            self.open_survey(ui.ctx());
            return None;
        }
        if button(
            ui,
            rect(r.right() - 152., p.y, 152., 34.),
            "Back to prices",
            None,
        ) && !repeating(ui)
        {
            self.first = None;
            self.choosing = false;
            ui.ctx().request_discard("Back to prices");
            return None;
        }
        let text = "Regret measures what a different move could have earned you. Each method learns from regret a little differently.";
        label(ui, p + vec2(0., 58.), text, 16., MUTED);
        readout(
            ui,
            rect(p.x, p.y + 42., r.width(), 32.),
            "later choice",
            || text.into(),
        );
        let width = (r.width() - 16.) / 2.;
        for (i, slot) in self.slots.iter().enumerate() {
            let at = p + vec2((i % 2) as f32 * (width + 16.), 88. + (i / 2) as f32 * 81.);
            let area = Rect::from_min_size(at, vec2(width, 71.));
            let m = slot.method;
            let note = hint(m.trial);
            let selected = i == self.active;
            let (state, ink) = match slot.answer(self.goal) {
                Some(Ok(_)) if selected => ("Current", MINT),
                Some(Ok(_)) => ("View result", MINT),
                Some(Err(_)) => ("Try again", GOLD),
                None => ("Solve", BLUE),
            };
            let b = hit(ui, area, ("later method", m.key));
            b.widget_info(|| {
                WidgetInfo::labeled(Role::Button, true, format!("{}. {state}. {note}", m.title))
            });
            let hot = b.hovered() || b.has_focus();
            let fill = if selected {
                rgb(24, 57, 61)
            } else if hot {
                rgb(34, 44, 60)
            } else {
                WELL
            };
            ui.painter().rect_filled(area, 10, fill);
            outline(
                ui,
                area,
                10,
                if b.has_focus() {
                    TEXT
                } else if selected {
                    MINT
                } else if hot {
                    BLUE
                } else {
                    LINE
                },
            );
            heading(ui, at + vec2(15., 21.), m.title, 17., TEXT);
            right(ui, at + vec2(width - 15., 21.), state, 14., ink);
            label(ui, at + vec2(15., 48.), note, 14., MUTED);
            if b.clicked() && !repeating(ui) {
                return Some(i);
            }
        }
        let text = format!(
            "Target {}% of pot   ·   Up to {} rounds or {} seconds each   ·   Same ranges and sizes   ·   Results last until you return to the grade.",
            self.goal.percent(grade),
            grade.spot["max_iterations"],
            grade.spot["max_seconds"]
        );
        label(ui, p + vec2(0., 523.), &text, 14., MUTED);
        readout(ui, r.with_min_y(p.y + 504.), "method limits", || {
            text.clone()
        });
        None
    }
}
