//! Match the reconciled preflop ledger once, on the receipt worker.
use super::*;
use crate::desktop::model::{class, class_index};
use chop_solver::{cards::parse_board, range::parse_range};
use history::Kind;
use std::collections::BTreeMap;

pub(super) struct Arrival {
    pub start: Start,
    pub offer: Result<Offer, String>,
}

impl Arrival {
    pub fn new(start: Start) -> Self {
        let offer = Offer::checked(&start);
        Self { start, offer }
    }
}

#[derive(Clone, Copy)]
enum Line {
    BigBlind,
    SmallBlind,
}

impl Line {
    fn matched(r: &Receipt) -> Result<Self, String> {
        use Kind::*;
        let [sb, bb, utg, hj, co, btn] = &r.seats[..] else {
            return Err("The examples need six dealt players.".into());
        };
        // The receipt starts left of the button. Use half-blinds in whole cents.
        let u = r.small_blind;
        if btn.seat != r.button
            || r.ip != *btn
            || 2 * u != r.big_blind
            || r.seats.iter().any(|s| s.stack != 200 * u)
        {
            return Err(
                "The examples need 100 bb stacks, half and full blinds and a live button.".into(),
            );
        }
        let open = Raise { to: 5 * u };
        let raise = Raise { to: 18 * u };
        let mut actions = r.actions.iter().map(|a| (a.seat, &a.kind, a.amount));
        let first = [
            (sb.seat, &SmallBlind, u),
            (bb.seat, &BigBlind, 2 * u),
            (utg.seat, &Fold, 0),
            (hj.seat, &Fold, 0),
            (co.seat, &Fold, 0),
            (btn.seat, &open, 5 * u),
        ];
        if actions.by_ref().take(first.len()).eq(first) {
            if r.oop == *bb
                && r.pot == 11 * u
                && actions
                    .clone()
                    .eq([(sb.seat, &Fold, 0), (bb.seat, &Call, 3 * u)])
            {
                return Ok(Self::BigBlind);
            }
            if r.oop == *sb
                && r.pot == 38 * u
                && actions.eq([
                    (sb.seat, &raise, 17 * u),
                    (bb.seat, &Fold, 0),
                    (btn.seat, &Call, 13 * u),
                ])
            {
                return Ok(Self::SmallBlind);
            }
        }
        Err("This preflop line differs from the two 100 bb examples.".into())
    }

    // Recover the original class weights from the physical setups. No pair
    // can hit all three disjoint boards. Recheck every surviving combination
    // on each board before offering the shorter, editable notation.
    fn ranges(self) -> Result<[String; 2], String> {
        let mut classes = [BTreeMap::new(), BTreeMap::new()];
        let mut seen = Vec::new();
        let mut samples = Vec::new();
        for source in self.sources() {
            let s: Setup =
                serde_json::from_str(source).map_err(|_| "The reference setup is unavailable.")?;
            let board = parse_board(&s.board)?;
            if board.len() != 3 || board.iter().any(|c| seen.contains(c)) {
                return Err("The reference flops overlap.".into());
            }
            seen.extend_from_slice(&board);
            let hands = [parse_range(&s.oop, &[])?, parse_range(&s.ip, &[])?];
            for (all, seat) in classes.iter_mut().zip(&hands) {
                for h in seat {
                    all.insert(class_index(h.cards), h.weight);
                }
            }
            samples.push((board, hands));
        }
        let ranges = classes.map(|seat| {
            seat.into_iter()
                .map(|(id, w)| {
                    let name = class(id);
                    if w == 1. { name } else { format!("{name}:{w}") }
                })
                .collect::<Vec<_>>()
                .join(", ")
        });
        for (board, hands) in samples {
            for (text, expected) in ranges.iter().zip(hands) {
                if parse_range(text, &board)? != expected {
                    return Err("The reference weights do not match.".into());
                }
            }
        }
        Ok(ranges)
    }

    fn sources(self) -> [&'static str; 3] {
        macro_rules! setup {
            ($name:literal) => {
                include_str!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/assets/cash/sixmax100-v1/",
                    $name,
                    ".json"
                ))
            };
        }
        match self {
            Self::BigBlind => [
                setup!("btn-bb-open-call-1"),
                setup!("btn-bb-open-call-2"),
                setup!("btn-bb-open-call-3"),
            ],
            Self::SmallBlind => [
                setup!("btn-sb-3bet-call-1"),
                setup!("btn-sb-3bet-call-2"),
                setup!("btn-sb-3bet-call-3"),
            ],
        }
    }
}

pub(super) struct Offer {
    line: Line,
    pub ranges: [String; 2],
    counts: [usize; 2],
    hero: String,
}

impl Offer {
    fn checked(start: &Start) -> Result<Self, String> {
        let r = start.receipt();
        let line = Line::matched(r)?;
        if start.recorded_fees() != 0 {
            return Err("Both examples require a hand without rake or jackpot fees.".into());
        }
        let (id, cards) = start
            .dealt_hero()
            .ok_or("The replay has no dealt hero hand.")?;
        let side = [r.oop, r.ip]
            .iter()
            .position(|p| p.seat == *id)
            .ok_or("The hero folded before the flop.")?;
        let hand = [parse_card(&cards[0])?, parse_card(&cards[1])?];
        let ranges = line.ranges()?;
        let board = parse_board(&r.board.join(" "))?;
        let hands = [
            parse_range(&ranges[0], &board)?,
            parse_range(&ranges[1], &board)?,
        ];
        let counts = hands.each_ref().map(Vec::len);
        let weight = hands[side]
            .iter()
            .find(|pair| hand.iter().all(|&c| pair.holds(c)))
            .ok_or_else(|| format!("Your {} has zero weight in this example.", cards.join(" ")))?
            .weight;
        let hero = format!(
            "Your {} in seat {id} has weight {weight} in the {} range.",
            cards.join(" "),
            ["OOP", "IP"][side]
        );
        Ok(Self {
            line,
            ranges,
            counts,
            hero,
        })
    }

    pub fn show(&self, ui: &mut Ui, r: &Receipt, focus: bool) -> bool {
        ui.spacing_mut().item_spacing.y = 6.;
        let line = match self.line {
            Line::BigBlind => "Small blind folded. Big blind called 1.5 bb.",
            Line::SmallBlind => {
                "Small blind raised to 9 bb. Big blind folded. Button called 6.5 bb."
            }
        };
        ui.label(RichText::new("Recorded hand").font(bold(17.)));
        ui.label(
            "Six seats at 100 bb each, no rake. After three folds, the button opened to 2.5 bb.",
        );
        ui.label(line);
        ui.add_space(6.);
        ui.label(
            RichText::new("Assumed ranges   ·   No rake in this model")
                .font(bold(17.))
                .color(MINT),
        );
        ui.label("The replay cannot tell us the players’ ranges. This example uses the 100 bb cash study weights.");
        ui.label(
            "AA counts each pair of aces once. AA:0.25 gives each pair a quarter of that weight.",
        );
        ui.columns(2, |cols| {
            for (i, (role, p)) in [("OOP", r.oop), ("IP", r.ip)].into_iter().enumerate() {
                let col = &mut cols[i];
                col.strong(format!("{role}   ·   {}", seat(r, p.seat)));
                col.colored_label(
                    MINT,
                    format!("{} hands available on this flop", self.counts[i]),
                );
                col.colored_label(MUTED, &self.ranges[i]);
            }
        });
        ui.colored_label(GOLD, &self.hero);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(
                "Edit after filling. Folded cards and later play are ignored. No hand is graded.",
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let fill = control(ui, "Fill both ranges", Some(MINT));
                if focus {
                    ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Fill both ranges")));
                }
                fill
            })
            .inner
        })
        .inner
    }
}
