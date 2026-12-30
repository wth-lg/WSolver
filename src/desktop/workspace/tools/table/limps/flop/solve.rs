//! Compare a learned frequency with two separate checks on new deals.
mod compare;
mod path;
mod range;
mod replies;
use super::super::methods::{grouped, name};
use super::super::{color, rate};
use super::{FULL, Flop, Screen, bb, ledger};
use crate::desktop::paint::*;
use chop_solver::equity::combo_index;
use eframe::egui::*;
use std::sync::{Arc, atomic::AtomicBool};
use wsolver::table::sampled::six::{
    Rule, Sampling,
    flop::{Prices, Study},
};

#[derive(Clone, Copy)]
struct Moves {
    left: &'static str,
    right: &'static str,
    gap: &'static str,
    first: Color32,
    second: Color32,
}
impl Moves {
    fn new(p: &Prices) -> Self {
        let [a, b] = [p.actions[0], p.actions[1]];
        let (left, right, gap) = if b == wsolver::table::Action::Call {
            ("Fold", "Call", "Call − fold")
        } else {
            ("Check", "Bet", "Bet − check")
        };
        Self {
            left,
            right,
            gap,
            first: color(a),
            second: color(b),
        }
    }
    fn wager(self, study: &Study, p: &Prices) -> String {
        let n = study.plan().tree().node(p.node).unwrap();
        let next = n.choices().nth(1).unwrap().1;
        format!(
            "{} {} bb",
            self.right,
            bb(next.committed()[p.actor] - n.committed()[p.actor])
        )
    }
}

pub(super) struct ResultView {
    study: Arc<Study>,
    back: &'static str,
    game: Option<super::play::Game>,
    prices: [Prices; 2],
    bet: u32,
    pub(super) hand: [u8; 2],
    pending: Screen<Selection>,
    range: range::Panel,
    compare: compare::Panel,
    replies: replies::Panel,
    path: Option<path::Path>,
}

struct Selection {
    study: Arc<Study>,
    cards: [u8; 2],
    prices: [Prices; 2],
}

impl Drop for ResultView {
    fn drop(&mut self) {
        self.pending.stop();
    }
}

pub(super) enum Launch {
    Play { through: bool },
    Call,
    Joint([u8; 3]),
    Solve,
}

pub(super) fn train(
    f: Flop,
    hand: [u8; 2],
    setup: super::settings::Setup,
    mode: Launch,
    stop: &AtomicBool,
) -> Result<ResultView, String> {
    let id = combo_index(hand[0], hand[1]) as u16;
    if !f.prior(f.first(), id).is_some_and(|r| r.likelihood > 0.) {
        return Err("This seat never plays the line with those cards. Change the hand or undo a preflop move.".into());
    }
    let bet = setup.bet(&f);
    let plan = Arc::new(f.plan(&[bet], &[])?);
    let opts = plan.options();
    let study = plan
        .train(opts, setup.rule, Sampling::Balanced, stop)?
        .ok_or("Training stopped.")?;
    let prices = study.price_twice(0, id, stop)?.ok_or("Pricing stopped.")?;
    let study = Arc::new(study);
    let game = if let Launch::Play { through } = mode {
        let mut p = study.practice(1, Some(id), stop)?.ok_or("Stopped.")?;
        p.play_to_river(through)?;
        Some(super::play::Game::new(p, 1))
    } else {
        None
    };
    let mut view = Selection {
        study,
        prices,
        cards: hand,
    }
    .view(bet, "Flop setup");
    view.game = game;
    view.path = match mode {
        Launch::Call => Some(path::Path::facing_bet(&view.study, hand, None)?),
        Launch::Joint(board) => Some(path::Path::facing_bet(&view.study, hand, Some(board))?),
        _ => None,
    };
    Ok(view)
}

impl Selection {
    fn view(self, bet: u32, back: &'static str) -> ResultView {
        ResultView {
            study: self.study,
            back,
            game: None,
            prices: self.prices,
            bet,
            hand: self.cards,
            pending: Screen::First,
            range: range::Panel::default(),
            compare: compare::Panel::default(),
            replies: replies::Panel::default(),
            path: None,
        }
    }
    fn price(study: Arc<Study>, cards: [u8; 2], stop: &AtomicBool) -> Result<Self, String> {
        let id = combo_index(cards[0], cards[1]) as u16;
        let prices = study.price_twice(0, id, stop)?.ok_or("Pricing stopped.")?;
        Ok(Self {
            study,
            cards,
            prices,
        })
    }
}
impl ResultView {
    pub(super) fn opening(
        study: Arc<Study>,
        cards: [u8; 2],
        stop: &AtomicBool,
    ) -> Result<Self, String> {
        let bet = study
            .plan()
            .tree()
            .root()
            .choices()
            .find_map(|(a, _)| match a {
                wsolver::table::Action::RaiseTo(n) => Some(n),
                _ => None,
            })
            .ok_or("No opening wager.")?;
        Ok(Selection::price(study, cards, stop)?.view(bet, "Back to review"))
    }
    pub(super) fn rule(&self) -> Rule {
        self.study.rule()
    }
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        left: Rect,
        side: Rect,
        board: [u8; 3],
    ) -> bool {
        if let Some(game) = &mut self.game {
            match game.show(ui, row, left, side, board, &self.study) {
                super::play::Page::Setup => return true,
                super::play::Page::Solve => {
                    self.game = None;
                    ui.ctx().request_discard("See opening prices");
                }
                super::play::Page::Deal(next) => {
                    self.hand = next.hand.cards(next.hand.hero()).unwrap();
                    self.prices = next.prices;
                    *game = super::play::Game::new(next.hand, next.round);
                    ui.ctx().request_discard("Play the next deal");
                }
                super::play::Page::Play => {}
            }
            return false;
        }
        if let Some(path) = &mut self.path {
            if path.show(ui, row, left, side, board, &self.study) {
                self.path = None;
                ui.ctx().request_discard("Return to the opening strategy");
            }
            return false;
        }
        let (title, detail) = if self.compare.active {
            (
                "Loading another method…",
                "Training the selected rule and checking the same cards again",
            )
        } else {
            (
                "Checking these suits…",
                "Using the same trained strategy with this hand held fixed",
            )
        };
        if self
            .pending
            .running(ui, row, left.union(side), title, detail)
        {
            return false;
        }
        match std::mem::take(&mut self.pending) {
            Screen::Ready(result) => {
                if self.rule() != result.study.rule() {
                    self.replies = replies::Panel::default();
                    self.range = range::Panel::default();
                    self.compare.active = false;
                }
                self.study = result.study;
                self.hand = result.cards;
                self.prices = result.prices;
                self.range.close();
            }
            Screen::Error(message) if self.compare.active => {
                self.compare.failure = Some(message);
            }
            Screen::Error(message) => {
                self.range.failure = Some(message);
            }
            _ => {}
        }
        let cards = [&board[..], &self.study.plan().start().community()[3..]].concat();
        if self
            .compare
            .show(ui, row, left.union(side), &cards, self.hand, &self.study)
        {
            if let Some(rule) = self.compare.apply.take() {
                let previous = self.study.clone();
                let cards = self.hand;
                let bet = self.bet;
                self.pending = Screen::launch(move |stop| {
                    let plan = Arc::new(previous.plan().start().plan(&[bet], &[])?);
                    let trained = plan
                        .train(previous.options(), rule, previous.sampling(), stop)?
                        .ok_or("Training stopped.")?;
                    Selection::price(Arc::new(trained), cards, stop)
                });
                ui.ctx().request_discard("Apply the selected CFR method");
            }
            return false;
        }
        if self
            .replies
            .show(ui, row, left.union(side), &cards, &self.study)
        {
            return false;
        }
        if self.range.show(ui, row, left, side, &cards, &self.study) {
            if let Some(cards) = self.range.take_request() {
                let study = self.study.clone();
                self.pending = Screen::launch(move |stop| Selection::price(study, cards, stop));
                ui.ctx().request_discard("Price this exact pair");
            }
            return false;
        }
        let f = self.study.plan().start();
        let title = format!(
            "{}   ·   {} training deals",
            name(self.study.rule()),
            grouped(self.study.accepted())
        );
        heading(
            ui,
            row.left_center(),
            &title,
            if row.width() < 1070. { 15. } else { 17. },
            TEXT,
        );
        readout(
            ui,
            row.with_max_x(row.right() - 701.),
            "flop method",
            || title.clone(),
        );
        if button(ui, row.with_min_x(row.right() - 130.), self.back, None) {
            return true;
        }
        if button(
            ui,
            rect(row.right() - 263., row.top(), 125., row.height()),
            "Range grid",
            Some(BLUE),
        ) {
            self.range.open(&self.study, self.hand, 0, "Back to hand");
            ui.ctx()
                .request_discard("Price the range with all six seats");
            return false;
        }
        if button(
            ui,
            rect(row.right() - 399., row.top(), 128., row.height()),
            "Test replies",
            None,
        ) {
            self.replies.open(&self.study);
            ui.ctx().request_discard("Fit one reply at a time");
            return false;
        }
        if button(
            ui,
            rect(row.right() - 542., row.top(), 135., row.height()),
            "Compare six",
            None,
        ) {
            self.compare.open(&self.study, self.bet);
            ui.ctx()
                .request_discard("Compare update rules on the same board");
            return false;
        }
        if button(
            ui,
            rect(row.right() - 693., row.top(), 143., row.height()),
            "Follow actions",
            Some(MINT),
        ) {
            self.path = Some(path::Path::new(self.hand));
            ui.ctx().request_discard("Explore actions");
            return false;
        }
        ledger(ui, left, f, board);
        Self::comparison(ui, side, &self.study, self.hand, &self.prices);
        false
    }

    fn comparison(ui: &Ui, r: Rect, study: &Study, hand: [u8; 2], prices: &[Prices; 2]) {
        panel(ui, r);
        let b = r.shrink(20.);
        let at = |y| b.min + vec2(0., y);
        let origin = &prices[0];
        let m = Moves::new(origin);
        let id = combo_index(hand[0], hand[1]) as u16;
        let row = study.hand(origin.node, id).unwrap();
        let n = row.coverage.counterfactual;
        let actor = FULL[origin.actor];
        let bet = m.wager(study, origin);
        for (i, c) in hand.into_iter().enumerate() {
            card(ui, rect(b.left() + i as f32 * 46., b.top(), 41., 58.), c);
        }
        heading(
            ui,
            at(14.) + vec2(100., 0.),
            format!("{actor} to act"),
            21.,
            TEXT,
        );
        let count = format!(
            "Trained mix   ·   {} supporting deals",
            grouped(u64::from(n))
        );
        label(ui, at(42.) + vec2(100., 0.), &count, 14., MUTED);
        let mut spoken = format!("{actor} to act. {}. {count}.", card_names(&hand));
        let p = ui.painter();
        let trained = n > 0;
        let mix = row.strategy();
        if trained {
            let check = format!("{}   {}", m.left, rate(mix[0]));
            let wager = format!("{bet}   {}", rate(mix[1]));
            heading(ui, at(88.), &check, 16., m.first);
            right(ui, pos2(b.right(), at(88.).y), &wager, 16., m.second);
            let track = rect(b.left(), at(106.).y, b.width(), 10.);
            let split = b.left() + b.width() * mix[0] as f32;
            if mix[0] > 0. {
                p.rect_filled(track.with_max_x(split), 4, m.first);
            }
            if mix[1] > 0. {
                p.rect_filled(track.with_min_x(split), 4, m.second);
            }
            spoken.push_str(&format!(" Trained frequency. {check}. {wager}."));
        } else {
            let missing = "No trained frequency for this hand.";
            label(ui, at(88.), missing, 15., GOLD);
            spoken.push_str(missing);
        }
        let x = |fraction: f32, y: f32| at(y) + vec2(b.width() * fraction, 0.);
        heading(ui, at(149.), "Net bb", 14., MUTED);
        for (i, title) in [m.left, m.right, m.gap, "± SE"].iter().enumerate() {
            right(ui, x([0.34, 0.54, 0.82, 1.][i], 149.), *title, 14., MUTED);
        }
        let mut signs = [0i8; 2];
        let mut weak = !trained;
        for (i, price) in prices.iter().enumerate() {
            let y = 183. + i as f32 * 60.;
            let sample = format!("Set {}", i + 1);
            heading(ui, at(y), &sample, 15., TEXT);
            let Some(v) = &price.total.conditional else {
                label(ui, x(0.2, y), "No sample for this choice", 14., GOLD);
                spoken.push_str(&format!(" {sample} has no sample."));
                weak = true;
                continue;
            };
            let delta = v.difference(1, 0).unwrap();
            let values = [v.values[0].ticks, v.values[1].ticks, delta.ticks]
                .map(|t| format!("{:+.3}", t / 2.));
            let se = delta
                .standard_error
                .map_or("—".into(), |t| format!("{:.3}", t / 2.));
            for (val, col) in values.iter().zip([0.34, 0.54, 0.82]) {
                right(ui, x(col, y), val, 15., TEXT);
            }
            right(ui, x(1., y), &se, 15., TEXT);
            let missing = v.prefix_fallback + v.actor_fallback + v.suffix_fallback > 0;
            let pct = if missing && v.supported_share >= 0.99995 {
                "<100".to_string()
            } else {
                format!("{:.2}", 100. * v.supported_share)
            };
            let support = format!(
                "{:.0} effective   ·   {pct}% supported",
                v.effective_samples
            );
            label(ui, at(y + 21.), &support, 13., MUTED);
            spoken.push_str(&format!(
                " {sample}. {} {}, {bet} {}, {} {}, standard error {se}. {support}.",
                m.left,
                values[0],
                values[1],
                if m.right == "Call" {
                    "call minus fold"
                } else {
                    "bet minus check"
                },
                values[2]
            ));
            weak |= missing || v.effective_samples < 200. || delta.standard_error.is_none();
            if delta
                .standard_error
                .is_some_and(|s| delta.ticks.abs() > 2. * s)
            {
                signs[i] = if delta.ticks > 0. { 1 } else { -1 };
            }
        }
        let (advice, ink) = if weak {
            (
                "Limited support. Some moves lack samples or used a fallback. Take these prices as a rough guide.",
                GOLD,
            )
        } else if signs[0] == 0 || signs[0] != signs[1] {
            (
                "Too close to call. The two sets need to agree by more than two standard errors each.",
                TEXT,
            )
        } else if m.right == "Call" {
            let call = signs[0] > 0;
            if call != (mix[1] > mix[0]) && (mix[0] - mix[1]).abs() > 0.0001 {
                (
                    "The higher price and the more frequent move disagree. More training can change the mix.",
                    GOLD,
                )
            } else if call {
                (
                    "Calling earned more on both sets of cards against this strategy.",
                    MINT,
                )
            } else {
                (
                    "Folding earned more on both sets of cards against this strategy.",
                    MINT,
                )
            }
        } else {
            match signs[0] > 0 {
                true if mix[1] < mix[0] => (
                    "Checks more often, but betting earned more in both sets. More training could change the mix.",
                    GOLD,
                ),
                false if mix[1] > mix[0] => (
                    "Bets more often, but checking earned more in both sets. More training could change the mix.",
                    GOLD,
                ),
                true => (
                    "Betting earned more on both sets of cards against this strategy.",
                    MINT,
                ),
                _ => (
                    "Checking earned more on both sets of cards against this strategy.",
                    MINT,
                ),
            }
        };
        paragraph(ui, b.with_min_y(at(292.).y), advice, ink);
        let note = "Net includes all earlier bets. Standard error (SE) estimates how much the gap can vary on new cards with the same strategy.";
        paragraph(ui, b.with_min_y(b.bottom() - 67.), note, MUTED);
        readout(ui, b, "flop prices", || format!("{spoken} {advice} {note}"));
    }
}
