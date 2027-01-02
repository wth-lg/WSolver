use super::*;
use wsolver::table::streets::Size;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum River {
    Same,
    Single,
    Forced,
    Cached,
    Custom(sizes::Menu),
}

impl River {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Custom(_) => "Custom river bets",
            Self::Same => "River matches the turn",
            Self::Single => "River bets    ·    50%, no raises",
            Self::Forced => "River checks through",
            Self::Cached => "River checks through    ·    Cached",
        }
    }
    pub(super) fn levels(self, turn: sizes::Menu) -> Vec<Level> {
        match self {
            Self::Custom(menu) => menu.levels(2),
            Self::Same => turn.levels(2),
            Self::Single => vec![Level {
                common: vec![Size::Pot(5000)],
                ..Level::default()
            }],
            Self::Forced | Self::Cached => vec![],
        }
    }
}

#[derive(Default)]
pub(super) struct Editor {
    error: Option<&'static str>,
    draft: Option<sizes::Menu>,
}

impl Game {
    fn choose(&mut self, menu: River) -> Result<(), &'static str> {
        self.prepared.set_menus(
            self.turn_sizes.levels(2),
            menu.levels(self.turn_sizes),
            menu == River::Cached,
        )?;
        self.info.river = menu;
        Ok(())
    }
    pub(super) fn river_editor(&mut self, ui: &Ui, head: Rect, area: Rect) {
        if let Some(mut draft) = self.editor.as_ref().and_then(|e| e.draft) {
            heading(ui, head.left_center(), "Custom river bets", 20., TEXT);
            draft.controls(ui,head,area,2,Some("These choices apply only to the river. Use up to four sizes and an all-in. Check memory before training."));
            if button(
                ui,
                rect(head.right() - 334., head.top(), 148., head.height()),
                "Discard",
                None,
            ) || key(ui, Key::Escape)
            {
                self.editor = Some(Editor::default());
                ui.ctx().request_discard("Discard custom sizes");
            } else if button(
                ui,
                head.with_min_x(head.right() - 175.),
                "Use river sizes",
                Some(MINT),
            ) {
                match self.choose(River::Custom(draft)) {
                    Ok(()) => self.editor = None,
                    Err(e) => {
                        self.editor = Some(Editor {
                            error: Some(e),
                            draft: None,
                        })
                    }
                }
                ui.ctx().request_discard("Apply river sizes");
            } else {
                self.editor.as_mut().unwrap().draft = Some(draft);
            }
            return;
        }
        heading(ui, head.left_center(), "River bets", 20., TEXT);
        let custom = if let River::Custom(levels) = self.info.river {
            Some(levels)
        } else {
            None
        };
        if button(
            ui,
            rect(head.right() - 335., head.top(), 172., head.height()),
            "Custom sizes",
            custom.is_some().then_some(MINT),
        ) {
            self.editor.as_mut().unwrap().draft = Some(custom.unwrap_or(self.turn_sizes));
            ui.ctx().request_discard("Edit only the river");
            return;
        }

        if button(ui, head.with_min_x(head.right() - 152.), "Cancel", None) || key(ui, Key::Escape)
        {
            self.editor = None;
            ui.ctx().request_discard("Cancel river change");
            return;
        }
        panel(ui, area);
        let b = area.shrink(22.);
        let x = b.left();
        let y = b.top();
        heading(
            ui,
            pos2(x, y + 12.),
            "What happens after the turn?",
            20.,
            TEXT,
        );
        let text = "The game changes with every menu. Solve both streets again to see how a later bet changes the turn.";
        paragraph(ui, b.with_min_y(y + 46.), text, MUTED);
        readout(ui, b.with_max_y(y + 83.), "future game", || text.into());
        let h = ((b.height() - 143.) / 4.).min(91.);
        for (index, (menu, label, help)) in [
            (
                River::Same,
                "Match turn",
                "Use the same opening bets and raises on both streets.",
            ),
            (
                River::Single,
                "Half pot",
                "Allow either player to bet half the pot. The other player can fold or call.",
            ),
            (
                River::Forced,
                "Checkdown",
                "Deal every river without further betting. Use less memory on wide ranges.",
            ),
            (
                River::Cached,
                "Cache showdowns",
                "Save win, loss and tie probabilities for a quicker checkdown solve.",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let y = y + 90. + index as f32 * h;
            let slot = rect(x, y, 211., h - 10.);
            let right = rect(x + 231., slot.center().y - 15., b.width() - 231., 47.);
            let active = menu == self.info.river;
            paragraph(ui, right, help, if active { MINT } else { TEXT });
            readout(ui, right, ("river menu", index), || {
                if active {
                    format!("Current. {help}")
                } else {
                    help.to_owned()
                }
            });
            if button(ui, slot, label, active.then_some(MINT)) {
                match self.choose(menu) {
                    Ok(()) => self.editor = None,
                    Err(e) => self.editor.as_mut().unwrap().error = Some(e),
                }
                ui.ctx().request_discard("Update the river budget");
                return;
            }
        }
        let foot = self.editor.as_ref().unwrap().error;
        let msg = foot.map_or_else(|| format!("Turn   ·   {}", self.info.menu), str::to_owned);
        let r = b.with_min_y(b.bottom() - 43.);
        paragraph(ui, r, &msg, if foot.is_some() { CORAL } else { MUTED });
        readout(ui, r, "river issue", || msg.clone());
    }
}

impl Game {
    pub(super) fn turn_editor(&mut self, ui: &Ui, head: Rect, area: Rect) -> bool {
        let Some(mut draft) = self.turn_edit.take() else {
            return false;
        };
        let river = self.info.river;
        heading(ui, head.left_center(), "Turn bets", 20., TEXT);
        let hint = if river == River::Same {
            "River bets match the turn. Both streets will use these sizes."
        } else {
            "Only turn bets will change. The river keeps its own settings."
        };
        draft.controls(ui, head, area, 2, Some(hint));
        if button(
            ui,
            rect(head.right() - 334., head.top(), 148., head.height()),
            "Discard",
            None,
        ) || key(ui, Key::Escape)
        {
            ui.ctx().request_discard("Discard turn sizes");
        } else if button(
            ui,
            head.with_min_x(head.right() - 175.),
            "Use turn sizes",
            Some(MINT),
        ) {
            match self.prepared.set_menus(
                draft.levels(2),
                river.levels(draft),
                river == River::Cached,
            ) {
                Ok(_) => {
                    self.info.menu = draft.summary(2);
                    self.turn_sizes = draft;
                }
                Err(e) => self.turn_error = Some(e),
            }
            ui.ctx().request_discard("Update budget for both streets");
        } else {
            self.turn_edit = Some(draft)
        }
        true
    }
}
