//! Play from the first seat or continue an answered drill.
mod deal;
mod showdown;
pub(super) mod spot;
mod streets;
mod table;
pub(super) mod timeline;
use deal::Next;
mod review;
use super::Screen;
use super::{FULL, SHORT, bb};
use crate::desktop::paint::*;
use eframe::egui::*;
use std::sync::Arc;
use wsolver::table::sampled::six::flop::Study;
use wsolver::table::{Action, sampled::six::flop::Practice};

pub(super) struct Game {
    hand: Practice,
    result: Option<usize>,
    log: Option<timeline::Log>,
    round: u32,
    from_drill: bool,
    next: Screen<Next>,
    more: Screen<Practice>,
    review: Screen<review::Report>,
    error: Option<&'static str>,
}
pub(super) enum Page {
    Setup,
    Play,
    Solve,
    Deal(Box<Next>),
}

fn verb(a: Action) -> String {
    match a {
        Action::Check => "Check".into(),
        Action::Fold => "Fold".into(),
        Action::Call => "Call".into(),
        Action::RaiseTo(x) => format!("Bet {} bb", bb(x)),
    }
}

fn key(ui: &Ui, k: Key) -> bool {
    ui.is_enabled()
        && ui.memory(|m| m.allows_interaction(ui.layer_id()))
        && ui.input_mut(|input| input.consume_key(Modifiers::NONE, k))
}

impl Drop for Game {
    fn drop(&mut self) {
        self.review.stop();
        self.next.stop();
        self.more.stop();
    }
}
impl Game {
    pub(super) fn new(hand: Practice, round: u32) -> Self {
        Self {
            hand,
            round,
            from_drill: false,
            result: None,
            log: None,
            next: Screen::First,
            more: Screen::First,
            error: None,
            review: Screen::First,
        }
    }
    fn from_answer(hand: &Practice, choice: Action) -> Self {
        let mut g = Self::new(hand.clone(), 1);
        g.from_drill = true;
        g.error = g
            .hand
            .play_to_river(true)
            .and_then(|_| g.play(choice))
            .err();
        g
    }

    fn play(&mut self, a: Action) -> Result<(), &'static str> {
        self.hand.choose(a)?;
        self.replies()
    }

    fn replies(&mut self) -> Result<(), &'static str> {
        while self
            .hand
            .node()
            .actor()
            .is_some_and(|s| s != self.hand.hero())
        {
            self.hand.reply()?;
        }
        Ok(())
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        left: Rect,
        side: Rect,
        board: [u8; 3],
        study: &Arc<Study>,
    ) -> Page {
        if self.more.running(
            ui,
            row,
            left.union(side),
            "Preparing the next street…",
            "Keeping all six private hands. Training only from public actions and cards.",
        ) {
            return Page::Play;
        }
        if matches!(self.more, Screen::Ready(_))
            && let Screen::Ready(next) = std::mem::take(&mut self.more)
        {
            self.hand = *next;
            self.error = self.replies().err();
        }
        if self.next.running(
            ui,
            row,
            left.union(side),
            "Dealing again…",
            "Keeping this flop and the same trained strategy",
        ) {
            return Page::Play;
        }
        if matches!(self.next, Screen::Ready(_))
            && let Screen::Ready(next) = std::mem::take(&mut self.next)
        {
            return Page::Deal(next);
        }
        if self.review.running(
            ui,
            row,
            left.union(side),
            "Reviewing each move…",
            "Checking your choices on two separate sets of deals",
        ) {
            return Page::Play;
        }
        if let Screen::Ready(report) = &mut self.review {
            if report.show(ui, row, left, side) {
                self.review = Screen::First;
                ui.ctx().request_discard("Return to the deal");
            }
            return Page::Play;
        }
        if let Some(selected) = &mut self.result {
            if showdown::show(ui, row, left, side, &self.hand, selected) {
                self.result = None;
                ui.ctx().request_discard("Return to the hand");
            }
            return Page::Play;
        }
        if let Some(history) = &mut self.log {
            if history.show(ui, row, left, side) {
                self.log = None;
                ui.ctx().request_discard("Resume the practice hand");
            }
            return Page::Play;
        }
        if button(
            ui,
            rect(row.right() - 506., row.top(), 168., row.height()),
            "Action history",
            None,
        ) || key(ui, Key::H)
        {
            self.log = Some(timeline::Log::new(study.plan().start(), &self.hand, board));
            ui.ctx().request_discard("Replay the action");
            return Page::Play;
        }
        if let Some(pay) = self.hand.payments()
            && button(
                ui,
                rect(row.right() - 309., row.top(), 161., row.height()),
                "Why this result?",
                Some(BLUE),
            )
        {
            self.result = pay
                .iter()
                .zip(self.hand.node().committed())
                .position(|(&value, &paid)| value + i64::from(paid) > 0);
            ui.ctx().request_discard("Explain the payout");
            return Page::Play;
        }
        let caption = if self.hand.playing_through() {
            "Through the river"
        } else {
            "Flop practice"
        };
        let round = if self.from_drill {
            "Playing this deal".into()
        } else {
            format!("{caption}   ·   Deal {}", self.round)
        };
        if self.hand.past().next().is_none()
            && self.hand.history().is_empty()
            && self.hand.node().actor().is_some()
        {
            streets::toggle(ui, row, &mut self.hand);
        }
        heading(ui, row.left_center(), &round, 19., TEXT);
        readout(ui, row.with_max_x(row.left() + 363.), "flop round", || {
            round.clone()
        });
        if button(
            ui,
            row.with_min_x(row.right() - 140.),
            if self.from_drill {
                "Back to drill"
            } else {
                "Flop setup"
            },
            None,
        ) || key(ui, Key::Escape)
        {
            return Page::Setup;
        }
        let h = &self.hand;
        table::draw(ui, left, h, board);
        panel(ui, side);
        let b = side.shrink(20.);
        let at = |y| b.min + vec2(0., y);
        let hero = h.hero();
        let mine = h.cards(hero).unwrap();
        let n = h.node();
        for (i, v) in mine.into_iter().enumerate() {
            card(ui, rect(b.left() + i as f32 * 60., b.top(), 54., 76.), v);
        }
        let title = if let Some(pay) = h.payments() {
            format!("Net {:+.1} bb", pay[hero] as f64 / 2.)
        } else {
            if h.waiting() {
                "Round complete"
            } else {
                "Your move"
            }
            .into()
        };
        heading(ui, at(24.) + vec2(133., 0.), &title, 24., TEXT);
        let seat = if let Some(pay) = h.payments() {
            format!(
                "{}   ·   End {:.1} bb",
                FULL[hero],
                100. + pay[hero] as f64 / 2.
            )
        } else {
            format!(
                "{}   ·   {} bb left",
                FULL[hero],
                bb(200 - n.committed()[hero])
            )
        };
        label(ui, at(56.) + vec2(133., 0.), &seat, 15., MUTED);
        let mut spoken = format!("{title}. {seat}. {}.", card_names(&mine));
        let line = if h.history().is_empty() {
            "You go first. Nobody has bet yet.".into()
        } else {
            h.history()
                .iter()
                .map(|&(s, a)| format!("{} {}", SHORT[s], verb(a)))
                .collect::<Vec<_>>()
                .join("  ·  ")
        };
        let strip = b.with_min_y(at(98.).y).with_max_y(at(193.).y);
        paragraph(ui, strip, &line, TEXT);
        spoken.push_str(&format!(" {}. ", line.trim_end_matches('.')));
        let buttons = b.with_min_y(b.bottom() - 49.);
        if let Some(message) = self.error {
            paragraph(ui, b.with_min_y(at(205.).y), message, CORAL);
            spoken.push_str(message);
        } else if h.waiting() {
            let down = streets::ready(ui, b, h, &mut self.more, &mut spoken);
            readout(ui, b.with_max_y(buttons.top() - 3.), "next card", || {
                spoken.clone()
            });
            if down {
                self.error = self.hand.check_down().err();
                self.more = Screen::First;
                ui.ctx().request_discard("Finish with no later bets");
            }
            return Page::Play;
        } else if let Some(fallback) = h.fallback() {
            let note = if fallback {
                "An earlier move or reply used equal chances because it lacked samples. This hand is for illustration."
            } else if n.live_mask() & (1 << hero) == 0 && n.live_mask().count_ones() > 1 {
                "You folded. The other players finished this round and checked through to showdown. Net includes every chip you put in."
            } else {
                "Net counts every chip you put in, including preflop. A win or loss on one deal tells you little about a decision."
            };
            paragraph(
                ui,
                b.with_min_y(at(205.).y),
                note,
                if fallback { GOLD } else { MUTED },
            );
            spoken.push_str(note);
            if self.from_drill {
                let hint = if let Screen::Error(msg) = &self.review {
                    msg.as_str()
                } else {
                    "This is one outcome. Your score compares both moves across many other deals."
                };
                paragraph(
                    ui,
                    b.with_min_y(buttons.top() - 92.)
                        .with_max_y(buttons.top() - 7.),
                    hint,
                    MUTED,
                );
                spoken.push_str(&format!(" {hint}"));
                readout(
                    ui,
                    b.with_max_y(buttons.top() - 4.),
                    "practice outcome",
                    || spoken.clone(),
                );
                if button(ui, buttons, "Review my moves", Some(MINT)) {
                    self.review = review::open(h, board, true);
                    ui.ctx().request_discard("Review moves since entry");
                }
                return Page::Play;
            }
            let next = buttons.translate(vec2(0., -58.));
            let hint = next.translate(vec2(0., -51.));
            let (msg, ink) = match (&self.review, &self.next) {
                (Screen::Error(e), _) | (_, Screen::Error(e)) => (e.as_str(), CORAL),
                _ => (
                    "Keep this flop. R repeats your pair. N draws from your range.",
                    MUTED,
                ),
            };
            paragraph(ui, hint, msg, ink);
            spoken.push_str(&format!(" {msg}"));
            let keep = button(ui, next.with_max_x(b.center().x - 4.), "Same pair", None)
                || key(ui, Key::R);
            if button(
                ui,
                next.with_min_x(b.center().x + 4.),
                "Next hand",
                Some(BLUE),
            ) || key(ui, Key::N)
                || keep
            {
                self.review = Screen::First;
                self.next = deal::launch(
                    Arc::clone(study),
                    self.round,
                    keep.then_some(mine),
                    h.playing_through(),
                );
                ui.ctx().request_discard("Deal another hand");
                return Page::Play;
            }
            if button(
                ui,
                buttons.with_max_x(b.center().x - 4.),
                if h.past().next().is_some() {
                    "Flop prices"
                } else {
                    "See opening prices"
                },
                None,
            ) {
                return Page::Solve;
            }
            if button(
                ui,
                buttons.with_min_x(b.center().x + 4.),
                "Review my moves",
                Some(MINT),
            ) {
                self.next = Screen::First;
                self.review = review::open(h, board, false);
                ui.ctx().request_discard("Review my decisions");
            }
        } else {
            let cost = n.bets().iter().copied().max().unwrap() - n.bets()[hero];
            let pot: u32 = n.committed().iter().sum();
            let tip = if cost == 0 && h.playing_through() {
                streets::tip(n.board_len()).to_owned()
            } else if cost == 0 {
                "Check for free or bet. If everyone checks, see the last two cards. There are no raises or later bets.".to_string()
            } else {
                format!(
                    "Call {} bb to stay in the hand. The pot grows from {} to {} bb. Fold and you give up the pot.",
                    bb(cost),
                    bb(pot),
                    bb(pot + cost)
                )
            };
            paragraph(ui, b.with_min_y(at(205.).y), &tip, MUTED);
            spoken.push_str(&tip);
            if cost != 0 {
                let fraction = cost as f32 / (pot + cost) as f32;
                let track = rect(b.left(), buttons.top() - 69., b.width(), 8.);
                let share = format!("You add {:.1}% of the pot after calling", fraction * 100.);
                label(ui, track.left_top() - vec2(0., 18.), &share, 14., TEXT);
                ui.painter().rect_filled(track, 4, rgb(47, 65, 82));
                ui.painter().rect_filled(
                    track.with_max_x(track.left() + track.width() * fraction),
                    4,
                    MINT,
                );
                spoken.push_str(&format!(" {share}."));
            }
            label(
                ui,
                buttons.left_top() - vec2(0., 23.),
                "Press 1 or 2, or choose a move",
                14.,
                MUTED,
            );
            let actions = n.choices().map(|(a, _)| a).collect::<Vec<_>>();
            for (i, a) in actions.into_iter().enumerate() {
                let tile = if i == 0 {
                    buttons.with_max_x(buttons.center().x - 5.)
                } else {
                    buttons.with_min_x(buttons.center().x + 5.)
                };
                let label = if a == Action::Call {
                    format!("Call {} bb", bb(cost))
                } else {
                    verb(a)
                };
                if button(ui, tile, &label, Some([BLUE, MINT][i]))
                    || key(ui, [Key::Num1, Key::Num2][i])
                {
                    self.error = self.play(a).err();
                    ui.ctx().request_discard("Advance the hand");
                    return Page::Play;
                }
            }
        }
        readout(
            ui,
            b.with_max_y(buttons.top() - if h.payments().is_some() { 62. } else { 4. }),
            "flop drill",
            || spoken.clone(),
        );
        Page::Play
    }
}
