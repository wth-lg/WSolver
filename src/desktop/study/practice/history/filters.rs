use super::*;

#[derive(Clone, Copy, PartialEq)]
enum Rating {
    Best,
    Close,
    Lower,
    Missed,
}

impl Grade {
    fn rating(self) -> Rating {
        match self {
            Self::Best => Rating::Best,
            Self::Close(_) => Rating::Close,
            Self::Lower(_) => Rating::Lower,
            Self::Missed => Rating::Missed,
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
pub(super) struct Filters {
    street: Option<usize>,
    ip: Option<bool>,
    grade: Option<Rating>,
    largest: bool,
}

impl Filters {
    pub(super) fn active(self) -> bool {
        self.street.is_some() || self.ip.is_some() || self.grade.is_some()
    }

    pub(super) fn same_selection(self, other: Self) -> bool {
        self.street == other.street && self.ip == other.ip && self.grade == other.grade
    }

    pub(super) fn select(self, answers: &[Answer]) -> Vec<(usize, &Answer)> {
        answers
            .iter()
            .enumerate()
            .filter(|(_, a)| {
                self.street.is_none_or(|n| n == a.board.len())
                    && self.ip.is_none_or(|ip| ip == a.ip)
                    && self.grade.is_none_or(|grade| grade == a.grade.rating())
            })
            .collect()
    }

    pub(super) fn sort(self, rows: &mut [(usize, &Answer)]) {
        if self.largest {
            // Stable sort keeps newer ties first. Missing estimates follow every graded loss.
            rows.sort_by(|(_, a), (_, b)| {
                b.grade
                    .loss()
                    .partial_cmp(&a.grade.loss())
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
        }
    }

    pub(super) fn show(&mut self, ui: &mut Ui, r: Rect, progress: bool) -> bool {
        let before = *self;
        let y = r.top() + 68.;
        let mut bar = ui.new_child(
            UiBuilder::new()
                .id_salt("history filters")
                .max_rect(rect(r.left(), y, r.width(), 34.))
                .layout(Layout::left_to_right(Align::Center)),
        );
        bar.spacing_mut().interact_size.y = 34.;
        bar.spacing_mut().button_padding = vec2(10., 5.);
        bar.spacing_mut().item_spacing.x = 10.;
        bar.visuals_mut().widgets.inactive.weak_bg_fill = rgb(34, 44, 60);
        bar.visuals_mut().widgets.inactive.bg_stroke = Stroke::new(1., LINE);
        picker(
            &mut bar,
            "All streets",
            &mut self.street,
            &[(3, "Flop"), (4, "Turn"), (5, "River")],
        );
        picker(
            &mut bar,
            "All positions",
            &mut self.ip,
            &[(false, "Out of position"), (true, "In position")],
        );
        picker(
            &mut bar,
            "All grades",
            &mut self.grade,
            &[
                (Rating::Best, "Best EV"),
                (Rating::Close, "Close"),
                (Rating::Lower, "Lower EV"),
                (Rating::Missed, "Ungraded"),
            ],
        );
        let reset = rect(bar.cursor().left(), y, 116., 34.);
        if button(ui, reset, "Reset filters", None) {
            *self = Self::default();
        }

        if progress {
            return *self != before;
        }
        let x = r.right() - 250.;
        ui.painter().rect_filled(rect(x, y, 250., 34.), 8, WELL);
        for (large, title, left, width) in [
            (false, "Latest", x + 2., 102.),
            (true, "Largest loss", x + 106., 142.),
        ] {
            let area = rect(left, y + 2., width, 30.);
            let response = hit(ui, area, title);
            if response.clicked() {
                self.largest = large;
            }
            let selected = large == self.largest;
            if selected {
                ui.painter().rect_filled(area, 6, rgb(26, 55, 60));
            }
            if response.has_focus() || response.hovered() {
                outline(ui, area, 6, MUTED);
            }
            ui.painter().text(
                area.center(),
                Align2::CENTER_CENTER,
                title,
                bold(14.),
                if selected { MINT } else { TEXT },
            );
        }
        *self != before
    }
}

fn picker<T: Copy + PartialEq>(
    ui: &mut Ui,
    all: &str,
    selected: &mut Option<T>,
    values: &[(T, &str)],
) {
    let title = values
        .iter()
        .find(|(v, _)| Some(*v) == *selected)
        .map_or(all, |(_, name)| *name);
    let col = if selected.is_some() { MINT } else { TEXT };
    let menu = ComboBox::from_id_salt(all)
        .width(154.)
        .selected_text(RichText::new(title).font(bold(14.)).color(col))
        .show_ui(ui, |ui| {
            let options = values.iter().map(|&(v, label)| (Some(v), label));
            for (value, label) in std::iter::once((None, all)).chain(options) {
                if ui
                    .selectable_value(selected, value, RichText::new(label).size(15.))
                    .clicked()
                {
                    ui.close();
                    return true;
                }
            }
            false
        });
    if menu.inner == Some(true) {
        menu.response.request_focus();
    }
}
