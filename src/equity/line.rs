//! Exact check-down equity after the actions leading to a solved decision.
//! See [Solved::line_equity].

use super::{Equity, Options, check_cancel, merge, parse_board, showdown};
use crate::navigation::Solved;
use std::sync::atomic::AtomicBool;

impl Solved {
    /// Enumerate all legal remaining boards, with no further bets or rake.
    /// Uses the reported strategies, including any locks or provisional play.
    /// An unknown decision is an error. An unreachable one returns `Ok(None)`.
    /// A live hand whose deal share underflows to zero returns an error.
    ///
    /// Players are OOP then IP. Each player's live combos are in class order,
    /// then physical combo index, so match to [Self::distribution] by cards.
    /// Zero-mass hands are omitted. Each hand retains its starting weight.
    /// Row reach is its share of legal deals at this decision. Sum the row
    /// reaches in an equity interval to measure its share of a player's range.
    /// Win, tie and loss are conditional on the row. [super::Outcome::equity]
    /// credits half of every tie.
    ///
    /// Runs synchronously in a private pool. The evaluation limit counts
    /// distinct live hand and final board pairs across both seats. Set
    /// `cancel` to stop between boards with an error and no partial results.
    pub fn line_equity(
        &self,
        index: usize,
        options: Options,
        cancel: &AtomicBool,
    ) -> Result<Option<Equity>, String> {
        check_cancel(cancel)?;
        let Some(deals) = self.distribution(index)? else {
            return Ok(None);
        };
        // A positive reach can have zero share because every opponent is
        // blocked, or because normalization rounded a legal deal to zero.
        for (seat, range) in deals.hands.iter().enumerate() {
            for hand in range.iter().filter(|h| h.reach > 0. && h.probability == 0.) {
                if deals.hands[1 - seat]
                    .iter()
                    .any(|other| other.reach > 0. && !hand.combo.overlaps(&other.combo))
                {
                    return Err("conditional deal probability too small for f64".into());
                }
            }
        }
        // Two weights, check, bet and at most eight raises give up to 12
        // f32 factors per deal. Scaling both reaches by 2^400 cancels in
        // normalization and keeps even (2^-149)^12 * 2^800 normal in f64.
        // The sum stays below 2^833 (fewer than 2^33 hand pairs × boards).
        let scale = 2_f64.powi(400);
        let hands = merge(deals.hands.map(|range| {
            range
                .into_iter()
                // The sweep applies blockers. Use marginal mass only for membership.
                .filter(|h| h.probability > 0.)
                .map(move |h| (h.combo, h.reach * scale))
        }));
        let board = parse_board(&self.tree().spot().board)?;
        showdown(board, &hands, options, cancel).map(Some)
    }
}

#[test]
fn rare_bet_keeps_the_original_weight_and_the_live_opponent() -> Result<(), String> {
    let spot = crate::from_json(
        br#"{
        "board":"Qs 9h 4d 2c 6s","pot":10,"stack":40,
        "oop_range":"AsAd:1e-25,KhKc:0.5","ip_range":"AsAh,TsTd:0.5",
        "river":{"bet":[50],"allin":false},"raise_cap":0,
        "target_exploitability":1,"max_iterations":2,
        "locks":[
            {"line":[],"hands":"AA","strategy":{"bet:5":1e-25,"check":1}},
            {"line":[],"hands":"KK","strategy":{"bet:5":1}}
        ]
    }"#,
    )?;
    let solved = crate::navigation::Tree::new(spot)?.solve()?;
    let node = solved.tree().decision(&["bet:5"])?;
    let result = solved
        .line_equity(node.index, Options::default(), &false.into())?
        .unwrap();
    let aces = &result.players[0].combos[0];
    assert_eq!(aces.hand.weight, 1e-25);
    // Only TT can face the aces. KK can face both hands.
    let rare = f64::from(1e-25_f32).powi(2) * 0.5;
    assert!((aces.reach / (rare / (0.75 + rare)) - 1.).abs() < 1e-12);
    assert_eq!(aces.outcome.win, 1.);
    Ok(())
}
