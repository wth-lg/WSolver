//! One bounded chip solve from a frozen, board-conditioned public line.
use super::{super::super::streets::Explorer, Comparison, Screen};
use crate::desktop::{fields, paint::*};
use eframe::egui::*;
use wsolver::table::{Action, Game, Node};

pub(super) struct Turn {
    values: [String; 3],
    pub screen: Screen<Explorer>,
}

impl Drop for Turn {
    fn drop(&mut self) {
        self.screen.stop();
    }
}

impl Turn {
    pub fn new(game: &Game, node: Node) -> Self {
        let largest = game
            .stacks
            .iter()
            .enumerate()
            .filter(|(i, _)| node.live_mask() & (1 << i) != 0)
            .map(|(i, &stack)| stack - game.ante - node.bets()[i])
            .max()
            .unwrap();
        let bet = game.big_blind.min(largest).to_string();
        Self {
            values: [bet.clone(), bet, "128".into()],
            screen: Screen::Edited,
        }
    }

    pub fn show(&mut self, ui: &mut Ui, row: Rect, area: Rect, gap: f32) -> bool {
        let x = row.left();
        heading(
            ui,
            row.left_center() + vec2(154., 0.),
            "Turn & river",
            19.,
            TEXT,
        );
        if let Screen::Ready(study) = &mut self.screen {
            label(
                ui,
                row.left_center() + vec2(295., 0.),
                format!(
                    "Chips   ·   Turn bet {}   ·   River bet {}",
                    self.values[0].trim(),
                    self.values[1].trim()
                ),
                15.,
                BLUE,
            );
            if button(
                ui,
                rect(row.right() - 270., row.top(), 126., 34.),
                "Bet settings",
                None,
            ) {
                self.screen = Screen::Edited;
                ui.ctx().request_discard("Change turn settings");
            } else {
                study.show(ui, row, area, gap);
            }
            return true;
        }
        label(
            ui,
            pos2(x + 295., row.center().y),
            "Chips   ·   Preflop fixed   ·   Flop checked through   ·   No raises   ·   2–6 seats up to 999 each",
            15.,
            BLUE,
        );
        false
    }

    pub fn edit(
        &mut self,
        ui: &mut Ui,
        r: Rect,
        game: &Game,
        line: &[(usize, Action)],
        result: &Comparison,
    ) {
        let x = r.left();
        let y = r.top();
        let w = (r.width() - 16.) / 3.;
        let mut enter = false;
        for (i, title) in ["Turn bet", "River bet", "Round limit"]
            .into_iter()
            .enumerate()
        {
            let dx = x + (w + 8.) * i as f32;
            label(ui, pos2(dx, y + 12.), title, 15., TEXT);
            let focus = ui.memory(|m| m.has_focus(ui.make_persistent_id(title)));
            if fields::input(
                ui,
                rect(dx, y + 32., w, 34.),
                title,
                &mut self.values[i],
                false,
            ) {
                self.screen = Screen::Edited;
            }
            enter |= ui.is_enabled()
                && focus
                && ui.input(|i| i.key_pressed(Key::Enter) && i.modifiers.is_none());
        }
        paragraph(
            ui,
            r.with_min_y(y + 78.),
            format!(
                "One opening bet per street in chips. Minimum {} unless all-in. Seats too short to bet can still call.",
                game.big_blind
            ),
            MUTED,
        );
        right(
            ui,
            pos2(r.right(), y + 156.),
            "1–512 rounds   ·   Up to 256 deals",
            14.,
            MUTED,
        );
        if button(ui, rect(x, y + 136., 134., 38.), "Train turn", Some(MINT)) || enter {
            self.screen = self
                .launch(game, line, result)
                .unwrap_or_else(Screen::Error);
            ui.ctx()
                .request_discard("Train from the fixed preflop line");
        }
    }

    fn launch(
        &self,
        game: &Game,
        line: &[(usize, Action)],
        result: &Comparison,
    ) -> Result<Screen<Explorer>, String> {
        if game.stacks.len() > 6 || game.stacks.iter().any(|&s| s > 999) {
            return Err("Turn play fits 2–6 seats with up to 999 chips each. Return to the hand and edit the setup.".into());
        }
        let n = result.post.scenarios.len();
        if n > 256 {
            return Err(format!(
                "{n} deals remain. Turn play fits up to 256. Return to the board and choose fewer rivers or train narrower ranges."
            ));
        }
        let number = |i: usize, max: u32, label: &str| {
            if self.values[i].len() > 8 {
                return Err(format!("{label} is too long. Enter 1 to {max}."));
            }
            self.values[i]
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|v| (1..=max).contains(v))
                .ok_or_else(|| format!("{label} needs a whole number from 1 to {max}."))
        };
        let bets = [number(0, 999, "Turn bet")?, number(1, 999, "River bet")?];
        let rounds = number(2, 512, "Round limit")?;
        let game = game.clone();
        let line = line.to_vec();
        // Copy the small joint posterior once. The labels are presentation only.
        let deals = result.post.scenarios.clone();
        let rivers = result
            .cards
            .iter()
            .filter(|c| c.chance[1] > 0.)
            .map(|c| (c.cards[0], c.percent(1, false)))
            .collect();
        Ok(Screen::launch(move |cancel| {
            Explorer::after_preflop(game, &line, deals, rivers, bets, rounds, cancel)
        }))
    }
}
