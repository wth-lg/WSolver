//! Support depends on cards and positive factors, independently of the output precision.
use super::{Combo, Solved};
use chop_solver::{
    cards::{Card, card_name, parse_card},
    solve::ComboReport,
};
use std::fmt::Write;

const PRECISION: &str =
    "Too little precision to carry every reached hand. Try another line or card.";

struct Hand {
    combo: Combo,
    reach: f64,
}

impl Solved {
    pub(super) fn reached(
        &self,
        line: &[impl AsRef<str>],
        card: Card,
    ) -> Result<[String; 2], String> {
        // Reports for the same seat use the same physical combo order.
        let mut actions = [Vec::new(), Vec::new()];
        for (i, key) in line.iter().enumerate() {
            let node = self.tree.decision(&line[..i])?;
            let column = node.choice(key.as_ref())?.column;
            actions[node.player].push((self.solution.nodes[node.index].combos.as_slice(), column));
        }
        let [oop, ip] = actions.each_ref().map(|steps| replay(steps, card));
        let mut ranges = [oop?, ip?];
        let [a, b] = &mut ranges;
        a.retain(|x| b.iter().any(|y| !x.combo.overlaps(&y.combo)));
        if a.is_empty() {
            return Err("no compatible hands reach this line and card".into());
        }
        b.retain(|y| a.iter().any(|x| !x.combo.overlaps(&y.combo)));

        // Check only supported hands. With positive factors, even a zero here
        // would mean the replay itself ran out of precision.
        if ranges.iter().flatten().any(|h| !h.reach.is_normal()) {
            return Err(PRECISION.into());
        }

        // Preserve existing strings within one f32 epsilon per action plus
        // one for Compact's conversion between normalized and original units.
        for (side, steps) in ranges.iter_mut().zip(actions) {
            let tolerance = (steps.len() + 1) as f64 * f64::from(f32::EPSILON);
            if !side
                .iter()
                .all(|h| accurate(h.combo.weight, h.reach, tolerance))
            {
                rescale(side)?;
            }
        }
        if !pairs_fit(&ranges) {
            for side in &mut ranges {
                rescale(side)?;
            }
            if !pairs_fit(&ranges) {
                return Err(PRECISION.into());
            }
        }
        Ok(ranges.map(text))
    }
}

fn replay(steps: &[(&[ComboReport], usize)], card: Card) -> Result<Vec<Hand>, String> {
    let &(last, column) = steps.last().ok_or("missing prior action")?;
    let mut hands = Vec::with_capacity(last.len());
    'hand: for (i, row) in last.iter().enumerate() {
        let (a, b) = row
            .cards
            .split_at_checked(2)
            .ok_or("expected two hole cards")?;
        let cards = [parse_card(a)?, parse_card(b)?];
        if cards.contains(&card) {
            continue;
        }
        let mut reach = f64::from(row.weight);
        for &(rows, k) in steps {
            let p = rows[i].strategy[k];
            if p == 0. {
                continue 'hand;
            }
            reach *= f64::from(p);
        }
        // This candidate is only for compatibility. A rounded zero still has support.
        let weight = row.reach * row.strategy[column];
        hands.push(Hand {
            combo: Combo { cards, weight },
            reach,
        });
    }
    Ok(hands)
}

fn accurate(weight: f32, exact: f64, tolerance: f64) -> bool {
    weight > 0. && (f64::from(weight) - exact).abs() <= tolerance * exact
}

// The receiving tree multiplies weights in f32. Only inspect individual
// pairs near underflow, where the two minima might block one another.
fn pairs_fit(ranges: &[Vec<Hand>; 2]) -> bool {
    let [a, b] = ranges.each_ref().map(|side| {
        side.iter()
            .map(|h| f64::from(h.combo.weight))
            .fold(1., f64::min)
    });
    if a * b >= f64::from(f32::MIN_POSITIVE) {
        return true;
    }
    ranges[0].iter().all(|x| {
        ranges[1].iter().all(|y| {
            let product = f64::from(x.combo.weight) * f64::from(y.combo.weight);
            x.combo.overlaps(&y.combo) || accurate(product as f32, product, f64::from(f32::EPSILON))
        })
    })
}

fn rescale(side: &mut [Hand]) -> Result<(), String> {
    let max = side.iter().map(|h| h.reach).fold(0., f64::max);
    for h in side {
        let ratio = h.reach / max;
        h.combo.weight = ratio as f32;
        if !accurate(h.combo.weight, ratio, f64::from(f32::EPSILON)) {
            return Err(PRECISION.into());
        }
    }
    Ok(())
}

fn text(hands: Vec<Hand>) -> String {
    let mut out = String::new();
    for h in hands {
        if !out.is_empty() {
            out.push(',');
        }
        let [a, b] = h.combo.cards.map(card_name);
        write!(out, "{a}{b}:{}", h.combo.weight).unwrap();
    }
    out
}

#[test]
fn a_tiny_locked_check_cannot_silently_remove_aces() -> Result<(), String> {
    let spot = crate::from_json(
        br#"{
        "board":"Qs 9h 4d 2c", "pot":10, "stack":20,
        "oop_range":"AsAd:1e-30,JhJd,6d6c", "ip_range":"AhAc,TsTd",
        "turn":{"bet":[50],"allin":false}, "river":{"bet":[50],"allin":false},
        "raise_cap":0, "max_iterations":1, "target_exploitability":0,
        "locks":[
            {"line":[],"hands":"AsAd","strategy":{"check":1e-20,"bet:5":1}},
            {"line":[],"hands":"6d6c","strategy":{"bet:5":1}},
            {"line":[],"hands":"JhJd","strategy":{"check":1}},
            {"line":["check"],"strategy":{"check":1}}
        ]
    }"#,
    )?;
    let solved = super::Tree::new(spot)?.solve()?;
    let line = ["check", "check"];
    // The aces still have opponents, but their weight relative to JJ is below f32.
    let river = solved.next_spot(&line, parse_card("7c")?);
    let error = river.expect_err("cannot return only the jacks");
    assert!(error.contains("precision"), "{error}");
    // Blocking JJ makes the same tiny check the entire surviving range.
    assert_eq!(
        solved.next_spot(&line, parse_card("Jh")?)?.oop_range,
        "AsAd:1"
    );
    Ok(())
}
