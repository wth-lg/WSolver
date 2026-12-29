//! In the lesson the first entrant raises and everyone else calls or folds.
//! A subset of earlier seats uniquely identifies a history.
use super::*;

#[derive(Clone, Copy)]
pub(super) struct Line {
    pub seat: usize,
    players: u8,
}

impl Line {
    pub(super) fn initial(seat: usize) -> Self {
        Self {
            seat,
            players: if seat >= 4 { 1 << 3 } else { 0 },
        }
    }
    fn action(self, i: usize) -> Action {
        let bit = 1 << i;
        if self.players & bit == 0 {
            Action::Fold
        } else if self.players & (bit - 1) == 0 {
            Action::RaiseTo(5)
        } else {
            Action::Call
        }
    }
    pub(super) fn node(self, tree: &Tree) -> usize {
        (0..self.seat)
            .fold(tree.root(), |p, i| {
                p.play(i, self.action(i)).expect("fixed lesson")
            })
            .index()
    }
    pub(super) fn play(self) -> &'static str {
        if self.players == 0 { "Raise" } else { "Call" }
    }
    pub(super) fn walk(self) -> bool {
        self.players == 0 && self.seat == 5
    }

    pub(super) fn describe(self) -> String {
        if self.seat == 0 {
            return "First to act. Fold or raise to 2.5 bb.".into();
        }
        if self.players == 0 {
            return "Everyone before you folded. Fold or raise to 2.5 bb.".into();
        }
        let raiser = NAMES[self.players.trailing_zeros() as usize].0;
        let callers = (0..self.seat)
            .filter(|&i| self.action(i) == Action::Call)
            .map(|i| NAMES[i].0)
            .collect::<Vec<_>>();
        let extra = match callers.len() {
            0 => String::new(),
            1 => format!(" {} calls.", callers[0]),
            _ => format!(" {} call.", callers.join(", ")),
        };
        let cost = match self.seat {
            4 => "2",
            5 => "1.5",
            _ => "2.5",
        };
        format!("{raiser} raises to 2.5 bb.{extra} Fold or call {cost} bb.")
    }

    pub(super) fn toggle(&mut self, ui: &Ui, row: Rect) -> bool {
        let w = ((row.width() + 6.) / 5.).min(134.);
        for (i, &(short, _)) in NAMES.iter().take(self.seat).enumerate() {
            let (name, col) = match self.action(i) {
                Action::Fold => ("Fold", None),
                Action::Call => ("Call", Some(MINT)),
                _ => ("Raise", Some(GOLD)),
            };
            let tile = rect(row.left() + i as f32 * w, row.top(), w - 6., row.height());
            let label = format!("{short}   {name}");
            let response = keyed_button(ui, tile, &label, col, ("change entrant", i));
            let action = if col.is_none() {
                "join the pot"
            } else {
                "fold"
            };
            response.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    response.enabled(),
                    format!("{label}. Switch to {action}."),
                )
            });
            if response.clicked() {
                self.players ^= 1 << i;
                response.request_focus();
                ui.ctx().request_discard("Review the new line");
                return true;
            }
            response.on_hover_text("The first player in raises. Other players in the pot call.");
        }
        false
    }
}

pub(super) fn won(ui: &Ui, r: Rect) {
    panel(ui, r);
    let box_ = Rect::from_center_size(r.center(), vec2(478., 212.));
    let at = |y| box_.min + vec2(0., y);
    let title = "Everyone folded to the big blind";
    let how = "You keep your big blind and collect the small blind. With no one left to play against, there is no decision to compare.";
    let edit = "Choose a player above to add a raise and see your options.";
    heading(ui, at(15.), title, 23., TEXT);
    heading(ui, at(67.), "+0.5 bb", 32., MINT);
    paragraph(ui, box_.with_min_y(at(107.).y), how, TEXT);
    paragraph(ui, box_.with_min_y(at(169.).y), edit, MUTED);
    readout(ui, r, "blind walk", || {
        format!("{title}. +0.5 bb. {how} {edit}")
    });
}
