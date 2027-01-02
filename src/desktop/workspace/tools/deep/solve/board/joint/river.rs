use super::*;
use wsolver::table::streets::Size;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum River {
    Same,
    Single,
    Forced,
    Cached,
}

impl River {
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Same => "River matches the turn",
            Self::Single => "River bets    ·    50%, no raises",
            Self::Forced => "River checks through",
            Self::Cached => "River checks through    ·    Cached",
        }
    }
    fn levels(self, turn: sizes::Menu) -> Vec<Level> {
        match self {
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
}

impl Game {
    fn choose(&mut self, menu: River) -> Result<(), &'static str> {
        self.prepared.set_river(menu.levels(self.turn_sizes))?;
        if menu == River::Cached {
            self.prepared.cache_checkdown(true)?;
        }
        self.info.river = menu;
        Ok(())
    }
    pub(super) fn river_editor(&mut self, ui: &Ui, head: Rect, area: Rect) {
        heading(ui, head.left_center(), "River bets", 20., TEXT);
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
