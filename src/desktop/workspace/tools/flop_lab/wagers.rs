use super::*;
use wsolver::table::streets::{Level, Size};

mod raises;

pub(super) struct Editor {
    raising: bool,
    streets: [Vec<Level>; 3],
    multiple: bool,
    hint: Option<&'static str>,
}
fn toggle(menu: &mut Vec<Level>, size: Size, multiple: bool) -> Option<&'static str> {
    if !multiple || menu.is_empty() {
        let opening = Level {
            common: vec![size],
            overrides: vec![],
        };
        if let Some(s) = menu.first_mut() {
            *s = opening
        } else {
            menu.push(opening)
        }
        return None;
    }
    let list = &mut menu[0].common;
    if list.contains(&size) {
        if list.len() == 1 {
            return Some("Keep at least one bet. Add another size first.");
        }
        list.retain(|v| *v != size);
    } else {
        if list.len() >= 3 {
            return Some("Three bets per street. Remove one before adding another.");
        }
        list.push(size);
        list.sort_by_key(|v| {
            if let Size::Pot(p) = v {
                u32::from(*p)
            } else {
                u32::MAX
            }
        });
    }
    None
}
impl Editor {
    pub(super) fn new(d: &FlopStudy) -> Self {
        Self {
            raising: false,
            multiple: [&d.source.rounds[0].levels, &d.turn, &d.river]
                .iter()
                .any(|s| s.first().is_some_and(|l| l.common.len() > 1)),
            hint: None,
            streets: [
                d.source.rounds[0].levels.clone(),
                d.turn.clone(),
                d.river.clone(),
            ],
        }
    }
    pub(super) fn apply(self, mut d: FlopStudy) -> Result<felt::Snapshot, String> {
        let [flop, turn, river] = self.streets;
        d.source.rounds[0].levels = flop;
        d.turn = turn;
        d.river = river;
        felt::Snapshot::new(d)
    }
    pub(super) fn show(&mut self, ui: &mut Ui, head: Rect, area: Rect) -> Option<bool> {
        heading(
            ui,
            head.left_center(),
            if self.raising {
                "Raise sizes"
            } else {
                "Bet sizes"
            },
            22.,
            TEXT,
        );
        if button(
            ui,
            rect(head.right() - 504., head.top(), 181., head.height()),
            if self.raising {
                "Opening bets"
            } else {
                "Raise sizes"
            },
            None,
        ) {
            self.hint = None;
            self.raising = !self.raising;
            ui.ctx().request_discard("Edit the response to a bet");
        }
        if button(
            ui,
            rect(head.right() - 314., head.top(), 145., head.height()),
            "Cancel",
            None,
        ) || key(ui, Key::Escape)
        {
            return Some(false);
        }
        if button(
            ui,
            head.with_min_x(head.right() - 160.),
            "Use sizes",
            Some(MINT),
        ) {
            return Some(true);
        }
        panel(ui, area);
        let a = area.shrink(22.);
        if self.raising {
            self.raises(ui, a);
            return None;
        }
        let top = a.with_max_y(a.top() + 39.);
        heading(
            ui,
            top.left_center(),
            if self.multiple {
                "Up to three sizes per street"
            } else {
                "Choose a size for each street"
            },
            19.,
            TEXT,
        );
        if button(
            ui,
            rect(a.right() - 385., top.top(), 165., top.height()),
            if self.multiple {
                "Replace sizes"
            } else {
                "Add sizes"
            },
            None,
        ) {
            self.multiple = !self.multiple;
            self.hint = None;
            ui.ctx().request_discard("Switch wager selection");
        }
        if button(
            ui,
            top.with_min_x(a.right() - 211.),
            "Match flop size",
            None,
        ) {
            self.hint = None;
            let opening = self.streets[0][0].clone();
            for s in &mut self.streets[1..] {
                s[0] = opening.clone();
            }
            ui.ctx().request_discard("Use this size on every street");
        }
        let stride = ((a.height() - 142.) / 3.).min(156.);
        let mut report = String::new();
        for (i, street) in ["Flop", "Turn", "River"].into_iter().enumerate() {
            let y = top.bottom() + 24. + i as f32 * stride;
            let menu = &mut self.streets[i];
            let value = setup::size_list(&menu[0]);
            let raises = menu.get(1).map_or_else(String::new, |level| {
                format!("   ·   Raise {}", setup::size_list(level))
            });
            let title = format!("{street}   ·   {value}{raises}");
            heading(ui, pos2(a.left(), y), &title, 16., TEXT);
            report.push_str(&format!("{title}. "));
            let step = (a.width() + 9.) / 8.;
            for (j, pct) in [25u16, 33, 50, 75, 100, 125, 150, 0]
                .into_iter()
                .enumerate()
            {
                let (name, size) = if pct == 0 {
                    ("All-in".to_owned(), Size::AllIn)
                } else {
                    (format!("{pct}%"), Size::Pot(100 * pct))
                };
                let r = rect(
                    a.left() + j as f32 * step,
                    y + 22.,
                    step - 9.,
                    (stride - 45.).min(55.),
                );
                let on = matches!(menu.first(),Some(s) if s.common.contains(&size));
                let response = keyed_button(ui, r, &name, on.then_some(MINT), ("Flop bets", i, j));
                response.widget_info(|| {
                    WidgetInfo::selected(
                        if self.multiple {
                            Role::CheckBox
                        } else {
                            Role::RadioButton
                        },
                        true,
                        on,
                        format!("{street} {name}"),
                    )
                });
                if response.clicked() {
                    self.hint = toggle(menu, size, self.multiple);
                    ui.ctx().request_discard("Change this street");
                }
            }
        }
        let note = self.hint.unwrap_or(if self.multiple {
            "Select again to remove a size. Each player gets the same choices. Percentages use the current pot. Bets round to chips and stop at the stack. More choices can use much more memory."
        }else{
            "Choosing a size replaces that street’s menu. Add sizes lets you combine bets. A percentage uses the current pot. Bets round to chips and stop at the stack."
        });
        paragraph(
            ui,
            a.with_min_y(a.bottom() - 74.),
            note,
            if self.hint.is_some() { TEXT } else { MUTED },
        );
        readout(ui, a, "Flop wager summary", || format!("{report}{note}"));
        None
    }
}
