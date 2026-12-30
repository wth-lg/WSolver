//! A single decision from the public action explorer. Compare only
//! against fresh deals after the player has answered.
mod lesson;
mod pair;
mod save;
mod session;
use super::super::super::methods::name;
use super::{Action, Arc, FULL, Practice, SHORT, Screen, Study, bb, key, review, table, verb};
use crate::desktop::paint::*;
use chop_solver::equity::combo_index;
use eframe::egui::*;
use wsolver::table::sampled::six::flop::{Assessment, PriceSource};

pub(in super::super) struct Drill {
    line: Vec<(usize, Action)>,
    round: u32,
    example: [u8; 2],
    choosing: Option<pair::Picker>,
    set: session::Set,
    saving: Option<Box<save::Form>>,
    source: Option<crate::desktop::store::drills::Entry>,
    from_library: bool,
    paused: Option<Saved>,
    continuation: Option<Box<super::Game>>,
    log: Option<super::timeline::Log>,
    deal: Screen<Practice>,
    result: Screen<Assessment>,
    detail: bool,
}

struct Saved {
    deal: Screen<Practice>,
    result: Screen<Assessment>,
    detail: bool,
}

impl Drop for Drill {
    fn drop(&mut self) {
        self.deal.stop();
        self.result.stop();
    }
}

impl Drill {
    pub(in super::super) fn new(
        study: &Arc<Study>,
        line: &[(usize, Action)],
        example: [u8; 2],
    ) -> Self {
        Self::at(line, example, draw(study, line, 0, None))
    }

    fn at(line: &[(usize, Action)], example: [u8; 2], deal: Screen<Practice>) -> Self {
        Self {
            line: line.to_vec(),
            paused: None,
            log: None,
            continuation: None,
            round: 0,
            example,
            choosing: None,
            set: session::Set::default(),
            saving: None,
            source: None,
            from_library: false,
            deal,
            detail: false,
            result: Screen::First,
        }
    }

    pub(in super::super) fn resumed(
        entry: crate::desktop::store::drills::Entry,
        round: u32,
        hand: Practice,
        answers: &[Assessment],
        repeat: bool,
    ) -> Self {
        let e = &entry.exercise;
        let mut game = Self::at(
            e.bookmark.decisions(),
            e.example,
            Screen::Ready(Box::new(hand)),
        );
        game.round = round;
        game.set = session::Set::resumed(e, answers, repeat);
        if !repeat && answers.len() == wsolver::table::sampled::six::flop::Exercise::SIZE {
            game.result = Screen::Ready(Box::new(answers[answers.len() - 1]));
        }
        game.source = Some(entry);
        game.from_library = true;
        game
    }

    pub(in super::super) fn origin(&self) -> Option<&crate::desktop::store::drills::Entry> {
        self.source.as_ref()
    }

    fn pause(&mut self, question: Screen<Practice>) {
        self.paused = Some(Saved {
            deal: std::mem::replace(&mut self.deal, question),
            result: std::mem::take(&mut self.result),
            detail: std::mem::take(&mut self.detail),
        });
    }

    pub(in super::super) fn show(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        left: Rect,
        side: Rect,
        board: [u8; 3],
        study: &Arc<Study>,
    ) -> bool {
        if let Some(game) = &mut self.continuation {
            if !matches!(
                game.show(ui, row, left, side, board, study),
                super::Page::Play
            ) {
                self.continuation = None;
                ui.ctx().request_discard("Return to your original choice");
            }
            return false;
        }
        if self.deal.running(
            ui,
            row,
            left.union(side),
            "Dealing…",
            "Matching the public actions and board",
        ) || self.result.running(
            ui,
            row,
            left.union(side),
            "Reviewing your move…",
            "Comparing both actions on two fresh sets of deals",
        ) {
            return false;
        }
        if let Some(log) = &mut self.log {
            if log.show(ui, row, left, side) {
                self.log = None;
                ui.ctx().request_discard("Resume the question");
            }
            return false;
        }
        if let Some(pick) = &mut self.choosing {
            let known = study.plan().start().community();
            let public = [&board[..], &known[3..]].concat();
            match pick.show(ui, row, left.union(side), &public, self.example) {
                pair::Edit::Wait => return false,
                pair::Edit::Back => {}
                pair::Edit::Use(id) => {
                    let question = draw(study, &self.line, self.round, Some(id));
                    self.pause(question);
                }
            }
            self.choosing = None;
            ui.ctx().request_discard("Return from deck");
            return false;
        }
        if let Some(form) = &mut self.saving {
            if form.show(ui, row, left.union(side), &mut self.source) {
                self.saving = None;
                ui.ctx().request_discard("Return to practice");
            }
            return false;
        }
        let revisit = self.paused.is_some();
        let fixed = revisit && self.set.selected().is_none();
        if !revisit {
            if let (Screen::Ready(h), Screen::Ready(m)) = (&self.deal, &self.result) {
                self.set.record(self.round, h.cards(h.hero()).unwrap(), **m);
            }
            if self.set.selected().is_none()
                && let Screen::Ready(h) = &self.deal
                && (button(
                    ui,
                    rect(row.right() - 795., row.top(), 111., row.height()),
                    "Save drill",
                    None,
                ) || key(ui, Key::D))
            {
                let questions = self.set.questions(self.round, h.cards(h.hero()).unwrap());
                let draft = study.bookmark(board, &self.line).map(|bookmark| {
                    wsolver::table::sampled::six::flop::Exercise {
                        bookmark,
                        example: self.example,
                        questions,
                    }
                });
                self.saving = Some(Box::new(save::Form::open(draft)));
                ui.ctx().request_discard("Save this drill");
                return false;
            }
            if self.set.results(ui, row, left, side, study, board) {
                if let Some((_, round)) = self.set.selected()
                    && (button(
                        ui,
                        rect(row.right() - 309., row.top(), 149., row.height()),
                        "Retry hand",
                        Some(BLUE),
                    ) || key(ui, Key::R))
                {
                    self.pause(draw(study, &self.line, round, None));
                    ui.ctx().request_discard("Try the selected deal again");
                }
                return false;
            }
        }
        let title = if fixed {
            "Your hand   ·   Outside set".to_owned()
        } else if revisit {
            format!("Retry hand {}", self.set.selected().unwrap().0 + 1)
        } else {
            self.set.caption()
        };
        let narrow = !revisit && row.width() < 1080.;
        let shown = if narrow {
            title.replace("Practice here   ·   ", "Hand ")
        } else {
            title.clone()
        };
        heading(ui, row.left_center(), &shown, 18., TEXT);
        readout(
            ui,
            row.with_max_x(row.left() + if narrow { 180. } else { 272. }),
            "practice line",
            || title.clone(),
        );
        let back = if fixed {
            "Back to drill"
        } else if revisit {
            "Back to results"
        } else if self.from_library {
            "Saved drills"
        } else {
            "Back to line"
        };
        if button(ui, row.with_min_x(row.right() - 143.), back, None) || key(ui, Key::Escape) {
            if let Some(saved) = self.paused.take() {
                self.deal = saved.deal;
                self.result = saved.result;
                self.detail = saved.detail;
                ui.ctx().request_discard("Return to first choices");
                return false;
            }
            return true;
        }
        if let Screen::Error(msg) = &self.deal {
            failure(ui, left.union(side), msg);
            if revisit {
                return false;
            }
            if button(
                ui,
                rect(row.right() - 305., row.top(), 154., row.height()),
                "Try new deal",
                Some(BLUE),
            ) || key(ui, Key::N)
            {
                self.round = self.round.wrapping_add(1);
                self.deal = draw(study, &self.line, self.round, None);
                ui.ctx().request_discard("Draw another deal");
            }
            return false;
        }
        let Screen::Ready(h) = &self.deal else {
            return true;
        };
        table::draw(ui, left, h, board);
        match &self.result {
            Screen::Ready(m) => {
                let advance = rect(row.right() - 557., row.top(), 125., row.height());
                let miss = self.set.next_miss();
                let label = if revisit {
                    "Next miss"
                } else {
                    self.set.advance_label()
                };
                if (!revisit || miss.is_some())
                    && (button(ui, advance, label, Some(MINT)) || key(ui, Key::N))
                {
                    let round = if let Some(i) = miss {
                        self.set.miss(i)
                    } else {
                        self.round = self.set.next(self.round);
                        self.round
                    };
                    self.deal = draw(study, &self.line, round, None);
                    self.result = Screen::First;
                    self.detail = false;
                    ui.ctx().request_discard("Next question");
                    return false;
                }
                if button(
                    ui,
                    rect(row.right() - 424., row.top(), 111., row.height()),
                    "Try again",
                    None,
                ) || key(ui, Key::R)
                {
                    if !revisit {
                        self.set.retry();
                    }
                    self.result = Screen::First;
                    self.detail = false;
                    ui.ctx().request_discard("Retry the same hand");
                    return false;
                }
                let toggle = if self.detail {
                    "Back to lesson"
                } else {
                    "See estimates"
                };
                if button(
                    ui,
                    rect(row.right() - 305., row.top(), 154., row.height()),
                    toggle,
                    Some(BLUE),
                ) || key(ui, Key::E)
                {
                    self.detail = !self.detail;
                    ui.ctx().request_discard("Change review detail");
                }
                if self.detail {
                    let index = self.set.selected().map_or(0, |(i, _)| i);
                    review::show_move(m, ui, side, index, name(study.rule()));
                } else {
                    if lesson::show(ui, side, h, m, name(study.rule())) {
                        self.continuation = Some(Box::new(super::Game::from_answer(h, m.chosen)));
                        ui.ctx().request_discard("Play the sampled hand");
                    }
                }
            }
            Screen::Error(msg) => {
                failure(ui, side, msg);
                if button(
                    ui,
                    rect(row.right() - 305., row.top(), 154., row.height()),
                    "Try again",
                    None,
                ) || key(ui, Key::R)
                {
                    self.result = Screen::First;
                    ui.ctx().request_discard("Resume the hand");
                }
            }
            _ => {
                if button(
                    ui,
                    rect(row.right() - 309., row.top(), 158., row.height()),
                    "Action history",
                    None,
                ) || key(ui, Key::H)
                {
                    self.log = Some(super::timeline::Log::new(study.plan().start(), h, board));
                    ui.ctx().request_discard("Review the public history");
                    return false;
                }
                if !revisit
                    && (button(
                        ui,
                        rect(row.right() - 466., row.top(), 149., row.height()),
                        "Choose pair",
                        Some(BLUE),
                    ) || key(ui, Key::C))
                {
                    self.choosing = Some(pair::Picker::default());
                    ui.ctx().request_discard("Choose private cards");
                    return false;
                }
                let tip = if fixed {
                    "Practice only. This choice stays out of your set."
                } else if revisit {
                    "Retry for practice. Your first answer stays on record."
                } else {
                    self.set.tip()
                };
                if let Some(choice) = ask(ui, side, h, study, tip) {
                    let [a, b] = h.cards(h.hero()).unwrap();
                    let id = combo_index(a, b) as u16;
                    let index = h.node().index();
                    let fit = Arc::clone(study);
                    self.result = Screen::launch(move |stop| {
                        fit.assess(index, id, choice, PriceSource::Line, stop)?
                            .ok_or("Review stopped.".into())
                    });
                    ui.ctx().request_discard("Check the selected move");
                }
            }
        }
        false
    }
}

fn draw(
    study: &Arc<Study>,
    line: &[(usize, Action)],
    round: u32,
    known: Option<u16>,
) -> Screen<Practice> {
    let fit = Arc::clone(study);
    let line = line.to_vec();
    Screen::launch(move |stop| {
        fit.practice_at(&line, round, known, stop)?
            .ok_or("Deal stopped.".into())
    })
}

fn failure(ui: &Ui, r: Rect, msg: &str) {
    panel(ui, r);
    paragraph(ui, r.shrink(23.), msg, CORAL);
    readout(ui, r, "decision error", || msg.to_owned());
}

fn ask(ui: &mut Ui, r: Rect, h: &Practice, study: &Study, help: &str) -> Option<Action> {
    panel(ui, r);
    let b = r.shrink(20.);
    let pt = |x, y| b.min + vec2(x, y);
    let hero = h.hero();
    let mine = h.cards(hero).unwrap();
    let node = h.node();
    for (i, v) in mine.into_iter().enumerate() {
        card(
            ui,
            Rect::from_min_size(pt(i as f32 * 60., 0.), vec2(54., 76.)),
            v,
        );
    }
    let title = format!("Play as {}", FULL[hero]);
    heading(ui, pt(131., 23.), &title, 20., TEXT);
    let left = study.plan().start().game().stacks[hero] - node.committed()[hero];
    let pot: u32 = node.committed().iter().sum();
    let money = format!("{} bb left   ·   Pot {} bb", bb(left), bb(pot));
    label(ui, pt(131., 55.), &money, 15., MUTED);
    let strength = lesson::hand(h);
    let stripe = Rect::from_min_size(pt(0., 94.), vec2(b.width(), 36.));
    ui.painter().rect_filled(stripe, 7, WELL);
    label(
        ui,
        stripe.left_center() + vec2(12., 0.),
        "You have",
        14.,
        MUTED,
    );
    right(
        ui,
        stripe.right_center() - vec2(12., 0.),
        strength,
        15.,
        MINT,
    );
    let history = if h.history().is_empty() {
        "You act first on this street.".to_string()
    } else {
        h.history()
            .iter()
            .map(|&(s, a)| format!("{} {}", SHORT[s], verb(a)))
            .collect::<Vec<_>>()
            .join("  ·  ")
    };
    paragraph(
        ui,
        b.with_min_y(pt(0., 145.).y).with_max_y(pt(0., 211.).y),
        &history,
        TEXT,
    );
    let cost = node.bets().iter().copied().max().unwrap() - node.bets()[hero];
    let prompt = if cost == 0 {
        "Check for free or bet?".into()
    } else {
        format!("Call {} bb or fold?", bb(cost))
    };
    heading(ui, pt(0., 234.), &prompt, 22., TEXT);
    let tip = if cost == 0 {
        let next = node.play(hero, Action::Check).unwrap();
        if let Some(who) = next.actor() {
            format!(
                "Check and {} acts next. If someone bets, you will face another choice.",
                SHORT[who]
            )
        } else if node.board_len() == 5 {
            "Check to see the showdown. If you bet, each opponent can call or fold.".into()
        } else {
            "Your check ends this round. If you bet, each opponent can call or fold.".into()
        }
    } else {
        format!(
            "Calling adds {} bb to a {} bb pot. You put in {:.1}% of the new pot before any further calls.",
            bb(cost),
            bb(pot),
            100. * f64::from(cost) / f64::from(pot + cost)
        )
    };
    paragraph(ui, b.with_min_y(pt(0., 263.).y), &tip, MUTED);
    let buttons = b.with_min_y(b.bottom() - 50.);
    label(ui, buttons.left_top() - vec2(0., 24.), help, 14., MUTED);
    readout(
        ui,
        b.with_max_y(buttons.top() - 2.),
        "decision question",
        || {
            format!(
                "{title}. {}. {money}. You have {strength}. {}. {prompt} {tip} {help}",
                card_names(&mine),
                history.trim_end_matches('.')
            )
        },
    );
    for (i, (a, _)) in node.choices().enumerate() {
        let tile = if i == 0 {
            buttons.with_max_x(b.center().x - 5.)
        } else {
            buttons.with_min_x(b.center().x + 5.)
        };
        let label = if a == Action::Call {
            format!("Call {} bb", bb(cost))
        } else {
            verb(a)
        };
        if button(ui, tile, &label, Some([BLUE, MINT][i])) || key(ui, [Key::Num1, Key::Num2][i]) {
            return Some(a);
        }
    }
    None
}
