use super::files::Entry;
use crate::desktop::{model::menus::STREETS, paint::*};
use eframe::egui::*;

#[derive(PartialEq, Clone)]
pub(super) struct Filters {
    query: String,
    street: &'static str,
    solver: &'static str,
    order: &'static str,
}

const STREETS_ALL: &str = "All streets";
const SOLVERS_ALL: &str = "All solvers";
const NAME: &str = "Name A–Z";
const POT: &str = "Largest pot";
const SIZE: &str = "Largest file";
const ORDER: [&str; 4] = ["File order", NAME, POT, SIZE];

impl Default for Filters {
    fn default() -> Self {
        Self {
            query: String::new(),
            street: STREETS_ALL,
            solver: SOLVERS_ALL,
            order: ORDER[0],
        }
    }
}

impl Filters {
    pub fn show(&mut self, ui: &mut Ui, r: Rect, rows: &[Entry]) -> bool {
        let before = self.clone();
        let field = r.with_max_x(r.right() - 610.);
        ui.painter().rect_filled(field, 8, WELL);
        let search = ui.put(
            field.shrink2(vec2(10., 4.)),
            TextEdit::singleline(&mut self.query)
                .id(ui.make_persistent_id("solution search"))
                .frame(Frame::NONE)
                .margin(0)
                .font(FontId::proportional(15.))
                .hint_text("Name or board")
                .char_limit(80)
                .desired_width(field.width() - 20.)
                .align(Align2::LEFT_CENTER),
        );
        outline(ui, field, 8, if search.has_focus() { MINT } else { LINE });

        let mut solvers = vec![SOLVERS_ALL, "Native", "Compact"];
        for method in rows
            .iter()
            .filter_map(|e| e.preview.as_ref()?.method)
            .chain([self.solver])
        {
            if !solvers.contains(&method) {
                solvers.push(method);
            }
        }
        solvers[3..].sort_unstable();
        let mut bar = ui.new_child(
            UiBuilder::new()
                .max_rect(r.with_min_x(field.right() + 10.))
                .layout(Layout::left_to_right(Align::Center)),
        );
        bar.visuals_mut().widgets.inactive.weak_bg_fill = WELL;
        bar.spacing_mut().interact_size.y = r.height();
        bar.spacing_mut().item_spacing.x = 10.;
        menu(
            &mut bar,
            140.,
            &mut self.street,
            &[STREETS_ALL, STREETS[0], STREETS[1], STREETS[2]],
        );
        menu(&mut bar, 168., &mut self.solver, &solvers);
        menu(&mut bar, 160., &mut self.order, &ORDER);
        if button(ui, r.with_min_x(r.right() - 98.), "Reset", None) {
            *self = Self::default();
        }
        *self != before
    }

    pub fn matches<'a>(&self, rows: &'a [Entry]) -> Vec<&'a Entry> {
        let query = self.query.trim().to_lowercase();
        let board = query.replace([',', ' ', '\t'], "");
        let mut shown: Vec<_> = rows
            .iter()
            .filter(|entry| {
                let Some(p) = &entry.preview else {
                    return self.street == STREETS_ALL
                        && self.solver == SOLVERS_ALL
                        && query.is_empty();
                };
                (self.street == STREETS_ALL || self.street == p.street)
                    && match self.solver {
                        SOLVERS_ALL => true,
                        "Native" => p.method.is_none(),
                        "Compact" => p.method.is_some(),
                        method => p.method == Some(method),
                    }
                    && (p.name_key.contains(&query)
                        || (!board.is_empty() && p.board_key.contains(&board)))
            })
            .collect();
        match self.order {
            NAME => shown.sort_by_key(|e| {
                e.preview
                    .as_ref()
                    .map_or((true, ""), |p| (false, p.name_key.as_str()))
            }),
            POT => shown.sort_by(|a, b| {
                let pot = |e: &Entry| e.preview.as_ref().and_then(|p| p.pot).unwrap_or_default();
                pot(b).total_cmp(&pot(a))
            }),
            SIZE => shown.sort_by_key(|e| std::cmp::Reverse(e.size)),
            _ => {}
        }
        shown
    }
}

fn menu(ui: &mut Ui, width: f32, current: &mut &'static str, choices: &[&'static str]) {
    let salt = choices[0];
    let open = ComboBox::is_open(ui.ctx(), ui.make_persistent_id(IdSalt::new(salt)));
    let response = ComboBox::from_id_salt(salt)
        .selected_text(RichText::new(*current).size(15.))
        .width(width)
        .height(380.)
        .show_ui(ui, |ui| {
            for &item in choices {
                let selected = *current == item;
                let choice = ui.selectable_label(selected, RichText::new(item).size(15.));
                if selected && !open {
                    choice.request_focus();
                }
                if choice.clicked() {
                    *current = item;
                    ui.close();
                    return true;
                }
            }
            false
        });
    if response.inner == Some(true) {
        response.response.request_focus();
    }
}
