//! Choose a public card against both ranges. The selected Study hand is only an example.
mod decision;
mod engine;
mod explorer;
mod results;
use super::*;
use crate::desktop::model::Setup;
use chop_solver::cards::{Card, card_name};
use explorer::{Explorer, Mode};
use std::thread::JoinHandle;
use wsolver::Stop;

pub(super) struct Picker {
    line: Vec<String>,
    trail: String,
    amounts: String,
    selected: Option<Card>,
    check: Option<engine::Check>,
    child: Option<Setup>,
    note: String,
    explorer: Option<Explorer>,
    decision: Option<Box<decision::View>>,
}

const NO_HANDS: &str = "no compatible hands reach this line and card";

enum Action {
    Cancel,
    Solve,
    SolveAt(Card),
    Explore(Mode),
    Decision,
    Compare(Vec<String>, Option<[Card; 2]>),
    CloseDecision,
    Deck(Option<Card>),
}

impl Session {
    pub fn deal(
        &mut self,
        ctx: &Context,
        setup: &Setup,
        worker: &mut Option<JoinHandle<()>>,
        limits: &mut crate::desktop::limits::Panel,
    ) -> Option<(Setup, Option<Focus>)> {
        let picker = self.picker.as_mut()?;
        picker.poll_river(ctx, worker, limits, setup.limits.max_memory_mb);
        let modal = Modal::new(Id::unique("deal next card"))
            .backdrop_color(Color32::from_black_alpha(184))
            .frame(
                Frame::new()
                    .fill(PANEL)
                    .inner_margin(24)
                    .corner_radius(18)
                    .stroke(Stroke::new(1., LINE)),
            )
            .show(ctx, |ui| {
                if let Some(view) = &mut picker.decision {
                    let (_, r) = ui.allocate_space(vec2(916., 566.));
                    return view.show(ui, r, &self.study, &picker.trail, &picker.amounts, worker.is_none());
                }
                if self.study.stopped != Stop::Target {
                    let (_, r) = ui.allocate_space(vec2(480., 154.));
                    heading(ui, r.left_top() + vec2(0., 14.), "Provisional ranges", 22., GOLD);
                    paragraph(ui, r.with_min_y(r.top() + 44.),
                        "This solve missed its target. You can compare decisions using these estimates. Solve to target before dealing in Study.", TEXT);
                    if worker.is_none() && button(ui, rect(r.left(),r.bottom()-38.,160.,38.), "Decision report", None) {
                        return Some(Action::Decision);
                    }
                    let back = rect(r.right() - 146., r.bottom() - 38., 146., 38.);
                    return button(ui, back, "Back to Study", None).then_some(Action::Cancel);
                }
                if let Some(view) = &mut picker.explorer {
                    let (_, r) = ui.allocate_space(vec2(916., 566.));
                    return view.show(ui, r, &self.study, &picker.trail, &picker.amounts);
                }
                let (_, r) = ui.allocate_space(vec2(720., 520.));
                if worker.is_none() {
                    if button(ui, rect(r.left(), r.bottom()-38., 145., 38.), "Explore cards", None) {
                        return Some(Action::Explore(Mode::Equity));
                    }
                    if button(ui, rect(r.left()+155., r.bottom()-38., 158., 38.), "Decision report", None) {
                        return Some(Action::Decision);
                    }
                } else if picker.check.is_none() {
                    label(ui, r.left_bottom()-vec2(0.,19.), "Stopping report…", 14., MUTED);
                }
                picker.draw(ui, r, setup, &self.study)
            });
        if modal.should_close() || ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.picker = None;
            return None;
        }
        match modal.inner? {
            Action::Cancel => {
                self.picker = None;
                None
            }
            Action::Solve => Some((self.picker.take()?.child?, None)),
            // Leave the report in the parent session for Back. The next solve
            // drains the report worker even if its result arrived before exit.
            Action::SolveAt(card) => picker.decision.as_mut()?.open(setup, &self.study, card),
            Action::Explore(mode) => {
                picker.explorer = Some(Explorer::start(
                    ctx,
                    &self.study,
                    picker,
                    mode,
                    worker,
                    limits,
                ));
                ctx.request_discard("Opened card report");
                None
            }
            Action::Decision => {
                picker.decision = Some(Box::new(decision::View::new(&self.study, picker)));
                ctx.request_discard("Pick a decision");
                None
            }
            Action::CloseDecision => {
                picker.decision = None;
                ctx.request_discard("Return from decision comparison");
                None
            }
            Action::Compare(path, hand) => {
                let study = &self.study;
                let parent = study.solved.clone();
                let line = picker.line.clone();
                let options = wsolver::reports::Options {
                    threads: parent.tree().spot().threads,
                    max_seconds: explorer::REPORT_SECONDS,
                    strategy: Some(explorer::budget(study)),
                };
                picker.decision.as_mut()?.report = Some(explorer::State::start(
                    ctx,
                    worker,
                    limits,
                    move |cancel, proceed| {
                        let path: Vec<_> = path.iter().map(String::as_str).collect();
                        wsolver::reports::decisions::compare(
                            &parent, &line, &path, hand, options, cancel, proceed,
                        )
                    },
                ));
                ctx.request_discard("Run decision report");
                None
            }
            Action::Deck(card) => {
                picker.decision = None;
                picker.explorer = None;
                if let Some(card) = card {
                    picker.select(card, setup, &self.study);
                }
                ctx.request_discard("Returned to the deck");
                None
            }
        }
    }
}

impl Picker {
    pub(super) fn new(
        line: Vec<String>,
        node: &Decision,
        closing: String,
        pot: f32,
        stack: f32,
    ) -> Self {
        let trail = node
            .path
            .iter()
            .map(|(_, s)| s.as_str())
            .chain([closing.as_str()])
            .collect::<Vec<_>>()
            .join("   ›   ");
        Self {
            line,
            trail,
            amounts: format!(
                "Pot {} bb   ·   {} bb behind",
                display_chips(pot),
                display_chips(stack)
            ),
            selected: None,
            explorer: None,
            decision: None,
            check: None,
            child: None,
            note: "Choose a card. The hand in Study is only an example.".into(),
        }
    }

    fn select(&mut self, card: Card, setup: &Setup, study: &Study) {
        self.selected = Some(card);
        // Replacing the request cancels it and drops the old receiver.
        self.check = None;
        let name = card_name(card);
        // Materialize the exact ranges once per selection, never on a repaint.
        self.child = match setup.next_street(study, &self.line, card) {
            Ok(child) => {
                self.note = format!(
                    "{name} selected   ·   Remaining combos    OOP {}    IP {}",
                    child.oop.split(',').count(),
                    child.ip.split(',').count()
                );
                if study.board.len() == 4 && child.limits.compact.is_some() {
                    self.check = Some(engine::Check::Queued(child));
                    None
                } else {
                    Some(child)
                }
            }
            Err(error) => {
                self.note = if error == NO_HANDS {
                    format!(
                        "No compatible hands reach {name} on this line. Try another card or line."
                    )
                } else {
                    format!("Cannot deal {name} — {error}")
                };
                None
            }
        };
    }

    fn ink(&self) -> Color32 {
        if self.check.is_some() {
            GOLD
        } else if self.child.is_some() {
            MINT
        } else if self.selected.is_some() {
            CORAL
        } else {
            MUTED
        }
    }

    fn draw(&mut self, ui: &mut Ui, r: Rect, setup: &Setup, study: &Study) -> Option<Action> {
        let x = r.left();
        let y = r.top();
        let turn = study.board.len() == 3;
        heading(
            ui,
            pos2(x, y + 15.),
            if turn { "Deal turn" } else { "Deal river" },
            24.,
            TEXT,
        );
        right(ui, pos2(r.right(), y + 15.), &self.amounts, 16., TEXT);
        ui.painter().text(
            pos2(x, y + 49.),
            Align2::LEFT_CENTER,
            &self.trail,
            fit(ui, &self.trail, 15., r.width()),
            MINT,
        );
        label(
            ui,
            pos2(x, y + 83.),
            if turn {
                "Flop target met"
            } else {
                "Turn target met"
            },
            14.,
            MINT,
        );
        label(
            ui,
            pos2(x, y + 108.),
            "A fresh solve uses both ranges after these actions. Play may change.",
            15.,
            TEXT,
        );
        for (i, &c) in study.board.iter().enumerate() {
            card(
                ui,
                rect(r.right() - 196. + i as f32 * 50., y + 68., 42., 54.),
                c,
            );
        }
        ui.painter()
            .hline(r.x_range(), y + 139., Stroke::new(1., LINE));
        for row in 0..4 {
            for col in 0..13 {
                let c = (12 - col) * 4 + 3 - row;
                let tile = rect(x + col as f32 * 56., y + 157. + row as f32 * 64., 48., 56.);
                card(ui, tile, c);
                if study.board.contains(&c) {
                    ui.painter()
                        .rect_filled(tile, 7, Color32::from_black_alpha(184));
                    ui.interact(tile, ui.make_persistent_id(("board", c)), Sense::hover())
                        .on_hover_text("Already on the board");
                    continue;
                }
                let pick = hit(ui, tile, ("deal card", c));
                pick.widget_info(|| {
                    WidgetInfo::selected(Role::Button, true, self.selected == Some(c), card_name(c))
                });
                if pick.clicked() {
                    self.select(c, setup, study);
                    ui.ctx().request_discard("Selected next card");
                }
                if self.selected == Some(c) {
                    outline(ui, tile.expand(2.), 9, self.ink());
                    outline(ui, tile.shrink(1.), 6, self.ink());
                } else if pick.hovered() || pick.has_focus() {
                    outline(ui, tile.expand(2.), 9, MUTED);
                }
            }
        }
        let native = setup.limits.compact.is_some()
            && self
                .child
                .as_ref()
                .is_some_and(|child| child.limits.compact.is_none());
        let info = rect(x, y + 422., r.width(), 54.);
        let note = if self.check.is_some() {
            "Checking river solve limits…"
        } else {
            &self.note
        };
        paragraph(ui, info, note, if native { GOLD } else { self.ink() });
        readout(ui, info, "deal selection", || note.to_owned());
        let width = if native { 172. } else { 142. };
        let solve = rect(r.right() - width, r.bottom() - 38., width, 38.);
        if button(
            ui,
            rect(solve.left() - 116., solve.top(), 104., 38.),
            "Cancel",
            None,
        ) {
            return Some(Action::Cancel);
        }
        let title = if native {
            "Solve with Native"
        } else if turn {
            "Solve turn"
        } else {
            "Solve river"
        };
        if self.child.is_some() {
            if button(ui, solve, title, Some(MINT)) {
                return Some(Action::Solve);
            }
        } else {
            ui.painter().rect_filled(solve, 8, WELL);
            ui.painter().text(
                solve.center(),
                Align2::CENTER_CENTER,
                title,
                bold(14.),
                MUTED,
            );
        }
        None
    }
}
