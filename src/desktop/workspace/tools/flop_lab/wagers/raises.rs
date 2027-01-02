use super::*;
const OPTIONS: [(&str, Option<Size>); 8] = [
    ("Off", None),
    ("2×", Some(Size::Times(200))),
    ("2.5×", Some(Size::Times(250))),
    ("3×", Some(Size::Times(300))),
    ("4×", Some(Size::Times(400))),
    ("50% pot", Some(Size::Pot(5000))),
    ("Pot", Some(Size::Pot(10000))),
    ("All-in", Some(Size::AllIn)),
];

fn change(menu: &mut Vec<Level>, size: Option<Size>) -> Option<&'static str> {
    let Some(choice) = size else {
        menu.truncate(1);
        return None;
    };
    let Some(level) = menu.get_mut(1) else {
        menu.push(Level {
            common: vec![choice],
            overrides: vec![],
        });
        return None;
    };
    if level.common.contains(&choice) {
        level.common.retain(|&v| v != choice);
        if level.common.is_empty() {
            menu.pop();
        }
    } else if level.common.len() == 2 {
        return Some("Two raise sizes per street. Select one again to remove it.");
    } else {
        level.common.push(choice)
    }
    None
}

impl Editor {
    pub(super) fn raises(&mut self, ui: &mut Ui, a: Rect) {
        let top = a.with_max_y(a.top() + 39.);
        heading(
            ui,
            top.left_center(),
            "One raise per street, up to two sizes",
            19.,
            TEXT,
        );
        if button(
            ui,
            top.with_min_x(a.right() - 211.),
            "Match flop raises",
            None,
        ) {
            let copy = self.streets[0].get(1).cloned();
            for menu in &mut self.streets[1..] {
                menu.truncate(1);
                menu.extend(copy.clone());
            }
            self.hint = None;
            ui.ctx().request_discard("Copy only the raise menu");
        }
        let stride = ((a.height() - 142.) / 3.).min(156.);
        let mut report = String::new();
        for (i, street) in ["Flop", "Turn", "River"].into_iter().enumerate() {
            let menu = &mut self.streets[i];
            let y = top.bottom() + 24. + i as f32 * stride;
            let value = menu
                .get(1)
                .map_or_else(|| "Off".to_owned(), setup::size_list);
            let title = format!(
                "{street}   ·   Bet {}   ·   Raise {value}",
                setup::size_list(&menu[0])
            );
            heading(ui, pos2(a.left(), y), &title, 16., TEXT);
            report.push_str(&format!("{title}. "));
            let step = (a.width() + 9.) / 8.;
            for (j, (name, size)) in OPTIONS.into_iter().enumerate() {
                let r = rect(
                    a.left() + j as f32 * step,
                    y + 22.,
                    step - 9.,
                    (stride - 45.).min(55.),
                );
                let on = match (menu.get(1), size) {
                    (None, None) => true,
                    (Some(l), Some(v)) => l.common.contains(&v),
                    _ => false,
                };
                let action = keyed_button(ui, r, name, on.then_some(MINT), ("Raise size", i, j));
                action.widget_info(|| {
                    WidgetInfo::selected(Role::CheckBox, true, on, format!("{street} raise {name}"))
                });
                if action.clicked() {
                    self.hint = change(menu, size);
                    ui.ctx().request_discard("Edit these raise sizes");
                }
            }
        }
        let note=self.hint.unwrap_or("A 3× raise makes a 10 bb bet cost 30 bb in total. A pot raise calls first, then adds the new pot. Off leaves fold or call. Only legal sizes appear in the solution. More sizes can use much more memory.");
        paragraph(
            ui,
            a.with_min_y(a.bottom() - 74.),
            note,
            if self.hint.is_some() { TEXT } else { MUTED },
        );
        readout(ui, a, "Raise summary", || format!("{report}{note}"));
    }
}
