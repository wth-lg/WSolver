//! Validate only the private copy. Training belongs to the normal Study handoff.
use super::{SEAT, move_name};
use crate::desktop::{
    model::Setup,
    paint::{GOLD, INK, MINT, MUTED, TEXT},
};
use eframe::egui::*;
use std::{
    sync::{
        Arc,
        mpsc::{self, Receiver, TryRecvError},
    },
    thread,
};
use wsolver::navigation::{Decision, Tree};

pub(super) struct Draft {
    setup: Setup,
    focus: bool,
    checking: Option<Receiver<Result<Preview, String>>>,
    result: Option<Result<Preview, String>>,
}

struct Preview {
    keep: bool,
    message: String,
}

fn menu(node: &Decision, paid: f32) -> String {
    node.choices
        .iter()
        .map(|choice| move_name(choice.action, paid))
        .collect::<Vec<_>>()
        .join("   ·   ")
}

fn check(original: &Tree, setup: &Setup) -> Result<Preview, String> {
    let changed = setup.tree()?;
    let line = &setup.line;
    let mut paid = [0.; 2];
    for (i, key) in line.iter().enumerate() {
        let old = original.decision(&line[..i])?;
        let new = changed.decision(&line[..i])?;
        let action = old.choice(key)?.action;
        let p = old.player;
        // In particular, "allin" can survive with a different commitment.
        if new.player != p || !new.choice(key).is_ok_and(|c| c.action == action) {
            return Ok(Preview {
                keep: false,
                message: format!(
                    "{} {} is unavailable. New choices   ·   {}",
                    SEAT[p],
                    move_name(action, paid[p]),
                    menu(new, paid[new.player])
                ),
            });
        }
        paid[p] = action.amount;
    }
    let decision = changed.decision(line)?;
    let p = decision.player;
    let start = if line.is_empty() {
        "Flop start"
    } else {
        "Same line and amounts"
    };
    Ok(Preview {
        keep: true,
        message: format!(
            "{start}   ·   {} can choose   {}",
            SEAT[p],
            menu(decision, paid[p])
        ),
    })
}

impl Draft {
    pub fn new(setup: Setup) -> Self {
        Self {
            setup,
            checking: None,
            result: None,
            focus: true,
        }
    }

    fn start(&mut self, ctx: &Context, tree: Arc<Tree>) {
        let (tx, rx) = mpsc::sync_channel(1);
        let setup = self.setup.clone();
        let wake = ctx.clone();
        self.result = None;
        match thread::Builder::new().spawn(move || {
            let _ = tx.send(check(&tree, &setup));
            wake.request_repaint();
        }) {
            Ok(_) => self.checking = Some(rx),
            Err(_) => self.result = Some(Err("Could not start the check. Try again.".into())),
        }
    }

    pub fn show(&mut self, ui: &mut Ui, tree: &Arc<Tree>, busy: bool) -> Option<Setup> {
        if let Some(rx) = &self.checking
            && let Some(result) = match rx.try_recv() {
                Ok(value) => Some(value),
                Err(TryRecvError::Disconnected) => {
                    Some(Err("Check interrupted. Try again.".into()))
                }
                Err(TryRecvError::Empty) => None,
            }
        {
            self.checking = None;
            self.result = Some(result);
        }
        ui.label(
            RichText::new("Edit a copy for Study")
                .size(21.)
                .strong()
                .color(TEXT),
        );
        ui.label("The line above is from the report. Check which moves remain before solving.");
        let p = usize::from(self.setup.line.first().is_some_and(|s| s == "check"));
        let (bets, label) = if let Some(pair) = self
            .setup
            .menus
            .as_mut()
            .and_then(|m| m.streets[0].as_mut())
        {
            (
                &mut pair[p].bets,
                format!("{} flop bets  ·  % pot or bb", SEAT[p]),
            )
        } else {
            (
                &mut self.setup.bets,
                "Both players’ flop bets  ·  % pot".to_owned(),
            )
        };
        let mut changed = false;
        ui.add_enabled_ui(self.checking.is_none(), |ui| {
            ui.horizontal(|ui| {
                for (title, field, width) in [
                    (label.as_str(), bets, 390.),
                    ("Starting stack  ·  bb", &mut self.setup.stack, 260.),
                ] {
                    ui.vertical(|ui| {
                        ui.set_width(width);
                        let id = ui.label(RichText::new(title).color(MUTED)).id;
                        let edit = ui
                            .add_sized(
                                [width, 36.],
                                TextEdit::singleline(field).font(FontId::proportional(17.)),
                            )
                            .labelled_by(id);
                        if self.focus {
                            edit.request_focus();
                            self.focus = false;
                        }
                        changed |= edit.changed();
                    });
                }
            });
        });
        if changed {
            self.result = None;
        }
        if let Some(result) = &self.result {
            match result {
                Ok(preview) => {
                    ui.colored_label(if preview.keep { MINT } else { GOLD }, &preview.message);
                }
                Err(e) => {
                    ui.colored_label(GOLD, e);
                }
            };
        }
        if busy {
            ui.colored_label(GOLD, "Study is busy. Finish the current solve first.");
        }
        ui.label(
            RichText::new(
                "Solving replaces Study. Reach and EV can change. This report stays unchanged.",
            )
            .color(MUTED),
        );
        ui.horizontal(|ui| {
            if ui.add_sized([104., 38.], Button::new("Cancel")).clicked() {
                ui.close();
            }
            if self.checking.is_some() {
                ui.label("Checking…");
                return None;
            }
            let ready = self.result.as_ref().and_then(|r| r.as_ref().ok());
            if ui
                .add_enabled(
                    ready.is_none(),
                    Button::new("Check change").min_size(vec2(138., 38.)),
                )
                .clicked()
            {
                self.start(ui.ctx(), tree.clone());
                return None;
            }
            let preview = ready?;
            let title = if preview.keep {
                "Solve this line"
            } else {
                "Solve from flop start"
            };
            let solve = Button::new(RichText::new(title).color(INK))
                .fill(MINT)
                .min_size(vec2(198., 38.));
            if ui.add_enabled(!busy, solve).clicked() {
                let mut setup = self.setup.clone();
                if !preview.keep {
                    setup.line.clear();
                }
                return Some(setup);
            }
            None
        })
        .inner
    }
}
