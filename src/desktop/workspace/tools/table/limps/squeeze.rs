//! The squeeze has its own game and retains its place while visiting other tools.
mod editor;
use super::{Game, Lesson, Line, Screen, Setup, Tree, seats, train};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::sync::LazyLock;
use wsolver::table::sampled::{
    Options,
    six::{Situation::*, ThreeBet},
};

impl Setup for ThreeBet {
    const THREE_BETS: bool = true;
    const SPOTS: [&'static str; 4] = ["First to act", "Defend BB", "Squeeze", "Face 3-bet"];
    const RETURN: &'static str = "Back to squeeze";
    fn prepare(self) -> (Game, Options) {
        (self.game(), self.options())
    }
    fn removed(self, line: &Line) -> Option<usize> {
        self.removed(line)
    }
    fn preset(self, i: usize) -> Line {
        self.line([FirstIn, Defend, Squeeze, FaceSqueeze][i])
    }
}

#[derive(Default)]
pub(in super::super) struct Panel {
    screen: Screen<Lesson<ThreeBet>>,
    pick: Option<usize>,
    practice: bool,
    after_call: Option<super::super::Lesson>,
    editor: Option<editor::Editor>,
}

impl Drop for Panel {
    fn drop(&mut self) {
        self.screen.stop();
    }
}

impl Panel {
    pub(in super::super) fn after_call(lesson: super::super::Lesson) -> Self {
        let mut panel = Self::default();
        panel.start_flop(lesson);
        panel
    }
    fn start_flop(&mut self, lesson: super::super::Lesson) {
        self.after_call = Some(lesson);
        self.screen = train(ThreeBet::default(), None);
    }
    pub(in super::super) fn show(&mut self, ui: &mut Ui, body: Rect, gap: f32) {
        let row = body.with_max_y(body.top() + 36.);
        let area = body.with_min_y(row.bottom() + gap);
        let left = area.with_max_x(area.left() + area.width() * 0.524);
        let right = area.with_min_x(left.right() + gap);
        let screen = &mut self.screen;
        if let Some(edit) = &mut self.editor {
            if edit.pending.running(
                ui,
                row,
                area,
                "Training six seats…",
                "Rebuilding with the selected totals",
            ) {
                return;
            }
            if matches!(edit.pending, Screen::Ready(_)) {
                *screen = std::mem::take(&mut edit.pending);
                self.editor = None;
                ui.ctx().request_discard("Load new size menu");
            } else {
                let old = match &*screen {
                    Screen::Ready(p) => Some(p.as_ref()),
                    _ => None,
                };
                if edit.show(ui, row, area, gap, old) {
                    self.editor = None;
                    ui.ctx().request_discard("Return to 3-bet study");
                }
                return;
            }
        }
        if screen.running(
            ui,
            row,
            area,
            "Training six seats…",
            "Dealing 491,520 hands on this Mac",
        ) {
            return;
        }
        if let Some(lesson) = self.after_call
            && let Screen::Error(message) = screen
        {
            panel(ui, area);
            paragraph(ui, area.shrink(24.), message.as_str(), CORAL);
            readout(ui, area, "flop drill error", || message.clone());
            if button(
                ui,
                row.with_max_x(row.left() + 186.),
                "Retry flop practice",
                Some(MINT),
            ) {
                self.start_flop(lesson);
                ui.ctx().request_discard("Repeat flop practice");
            }
            return;
        }
        if let Screen::Ready(study) = screen {
            if let Some(lesson) = self.after_call.take() {
                study.line = study.totals.line(Caller);
                study.line.push((3, super::Action::Call));
                study.flop = Some(super::flop::Panel::practice(
                    &study.profile,
                    &study.line,
                    lesson,
                ));
            }
            if std::mem::take(&mut self.practice) {
                study.start_practice();
            }
            if !study.review(ui, row, left, right) {
                if button(ui, row.with_max_x(row.left() + 94.), "Raise sizes", None) {
                    self.editor = Some(editor::Editor::new(study.totals));
                    ui.ctx().request_discard("Edit sizes");
                    return;
                }
                study.show(ui, row, left, right);
            }
            return;
        }
        static TABLE: LazyLock<Tree> =
            LazyLock::new(|| Tree::new(&ThreeBet::default().game(), 2048).unwrap());
        let game = ThreeBet::default();
        let line = game.line(Squeeze);
        heading(ui, row.left_center(), "3-bet pots", 20., TEXT);
        if button(
            ui,
            row.with_min_x(row.right() - 148.),
            "Raise sizes",
            Some(BLUE),
        ) {
            self.editor = Some(editor::Editor::new(game));
            ui.ctx().request_discard("Set sizes");
            return;
        }
        seats::draw(ui, left, TABLE.replay(&line).unwrap(), &line, true);
        let error = if let Screen::Error(e) = screen {
            Some(e.as_str())
        } else {
            None
        };
        self.practice = button(
            ui,
            row.with_min_x(row.right() - 306.)
                .with_max_x(row.right() - 158.),
            "Practice squeeze",
            None,
        );
        if self.practice || intro(ui, right, &mut self.pick, error) {
            *screen = train(game, None);
            ui.ctx().request_discard("Train the squeeze");
        }
    }
}

fn intro(ui: &Ui, r: Rect, pick: &mut Option<usize>, error: Option<&str>) -> bool {
    panel(ui, r);
    let b = r.shrink(23.);
    let at = |y| b.min + vec2(0., y);
    heading(ui, at(10.), "BIG BLIND   /   3-BET POTS", 13., MINT);
    heading(ui, at(49.), "Try a squeeze", 26., TEXT);
    let start = "The cutoff (CO) raises to 2.5 big blinds (bb). The button (BTN) calls. You already have 1 bb in the pot.";
    paragraph(ui, b.with_min_y(at(78.).y), start, TEXT);
    heading(ui, at(153.), "How much more to raise to 10 bb?", 18., TEXT);
    readout(ui, b.with_max_y(at(168.).y), "starting bet", || {
        format!("{start} How much more to raise to 10 bb?")
    });
    let w = (b.width() - 16.) / 3.;
    for (i, title) in ["1.5 bb", "9 bb", "10 bb"].into_iter().enumerate() {
        let active = Some(i) == *pick;
        if button(
            ui,
            rect(b.left() + i as f32 * (w + 8.), at(180.).y, w, 44.),
            title,
            active.then_some(if i == 1 { MINT } else { GOLD }),
        ) {
            *pick = Some(i);
            ui.ctx().request_discard("Explain the blind");
        }
    }
    let answer = match *pick {
        Some(0) => "That pays for a call. To raise to 10 bb, add 9 bb to your blind.",
        Some(1) => "Exactly. Your 1 bb counts. The cutoff and button each face another 7.5 bb.",
        Some(_) => "10 bb is the total. Subtract your 1 bb blind and add 9 bb.",
        None => "Choose an amount to see how your blind counts toward the raise.",
    };
    let ink = match pick {
        Some(1) => MINT,
        Some(_) => GOLD,
        None => MUTED,
    };
    let hint = b.with_min_y(at(244.).y).with_max_y(b.bottom() - 116.);
    paragraph(ui, hint, answer, ink);
    readout(ui, hint, "blind credit", || answer.into());
    let note = error.unwrap_or("Train on 491,520 deals. No limps, 4-bets, rake or postflop bets.");
    let note_box = b.with_min_y(b.bottom() - 103.).with_max_y(b.bottom() - 54.);
    paragraph(
        ui,
        note_box,
        note,
        if error.is_some() { CORAL } else { MUTED },
    );
    readout(ui, note_box, "study rules", || note.into());
    button(
        ui,
        b.with_min_y(b.bottom() - 46.),
        if error.is_some() {
            "Retry training"
        } else {
            "Train the squeeze"
        },
        Some(MINT),
    )
}
