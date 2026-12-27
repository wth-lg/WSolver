use super::*;
use equity::features::{self, Category, Detail, Hand};
use std::collections::BTreeMap;

struct Holding {
    index: usize,
    combo: Combo,
    features: Hand,
}

#[derive(Default)]
struct Group {
    hands: Vec<Row<Holding>>,
    share: f64,
    equity: f64,
}

impl Group {
    fn name(&self) -> &'static str {
        let hand = &self.hands[0].hand.features;
        match hand.category {
            Category::OnePair => "One pair",
            Category::ThreeOfAKind => "Three of a kind",
            _ => hand.label(),
        }
    }
}

pub(super) struct Breakdown {
    groups: Vec<Group>,
    // Keep the exact same selection when switching between the grid and categories.
    positions: Vec<(usize, usize)>,
}

impl Breakdown {
    pub(super) fn new(board: &[Card], player: &equity::Player) -> Result<Self, String> {
        let mut groups = BTreeMap::<Category, Group>::new();
        for (index, row) in player.combos.iter().enumerate() {
            let hand = features::describe(board, row.hand.cards)?;
            let group = groups.entry(hand.category).or_default();
            // Reach already contains both range weights and card removal.
            group.share += row.reach;
            group.equity += row.reach * row.outcome.equity();
            group.hands.push(Row {
                hand: Holding {
                    index,
                    combo: row.hand,
                    features: hand,
                },
                reach: row.reach,
                outcome: row.outcome,
            });
        }
        let mut groups: Vec<_> = groups.into_values().rev().collect();
        let mut positions = vec![(0, 0); player.combos.len()];
        for (i, group) in groups.iter_mut().enumerate() {
            group.equity /= group.share;
            for (j, row) in group.hands.iter().enumerate() {
                positions[row.hand.index] = (i, j);
            }
        }
        Ok(Self { groups, positions })
    }

    pub(super) fn show(
        &self,
        ui: &mut Ui,
        r: Rect,
        detail: Rect,
        current: usize,
        river: bool,
        mut reveal: bool,
    ) -> usize {
        let (mut selected, mut combo) = self.positions[current];
        let live = r.width() * 0.475;
        let share = r.width() * 0.75;
        heading(ui, r.min + vec2(6., 10.), "Made hand", 15., TEXT);
        for (x, title) in [
            (live, "Combos"),
            (share, "Deal share"),
            (r.width() - 6., "Equity"),
        ] {
            right(ui, r.min + vec2(x, 10.), title, 13., MUTED);
        }
        // Leave space for two visible holdings even on a compact river with seven groups.
        let step = ((r.height() - 209.) / self.groups.len() as f32).min(38.);
        let mut y = r.top() + 28.;
        for (i, group) in self.groups.iter().enumerate() {
            let tile = rect(r.left(), y, r.width(), step - 3.);
            let b = hit(ui, tile, ("made hand", i));
            if b.clicked() && i != selected {
                selected = i;
                combo = 0;
                reveal = true;
            }
            b.widget_info(|| {
                WidgetInfo::selected(Role::RadioButton, true, i == selected, group.name())
            });
            let color = if i == selected { MINT } else { TEXT };
            if i == selected || b.hovered() || b.has_focus() {
                ui.painter().rect_filled(tile, 6, rgb(33, 69, 74));
                outline(ui, tile, 6, color);
            }
            let p = tile.left_center();
            label(ui, p + vec2(6., 0.), group.name(), 14., color);
            right(ui, p + vec2(live, 0.), group.hands.len(), 14., TEXT);
            right(ui, p + vec2(share, -2.), pct(group.share), 14., TEXT);
            right(
                ui,
                tile.right_center() - vec2(6., 0.),
                pct(group.equity),
                14.,
                MINT,
            );
            let bar = rect(r.left() + share - 64., tile.bottom() - 6., 64., 3.);
            ui.painter().rect_filled(bar, 2, LINE);
            ui.painter().rect_filled(
                bar.with_max_x(bar.left() + 64. * group.share as f32),
                2,
                BLUE,
            );
            y += step;
        }
        paragraph(
            ui,
            rect(r.left(), y + 6., r.width(), 52.),
            "Deal share counts all legal deals by weight.\nEquity is the group’s average share of the pot.",
            MUTED,
        );
        let group = &self.groups[selected];
        heading(
            ui,
            pos2(r.left(), y + 60.),
            format!("{} combinations", group.name()),
            16.,
            TEXT,
        );
        right_label(ui, r, y - r.top() + 60., "Select a hand");
        combo_table(
            ui,
            r.with_min_y(y + 80.),
            &group.hands,
            &mut combo,
            reveal,
            |h| (&h.combo.cards, h.combo.weight as f64),
        );
        let row = &group.hands[combo];
        explain(ui, detail, row, river);
        row.hand.index
    }
}

fn explain(ui: &Ui, r: Rect, row: &Row<Holding>, river: bool) {
    let cards = row.hand.combo.cards;
    let hand = row.hand.features;
    let at = |y| r.min + vec2(0., y);
    heading(ui, at(12.), cards.map(card_name).join("  "), 20., TEXT);
    right(
        ui,
        r.right_top() + vec2(0., 12.),
        format!("{} equity", pct(row.outcome.equity())),
        16.,
        MINT,
    );
    heading(ui, at(46.), hand.label(), 18., TEXT);
    let share = format!("{} of all legal deals", pct(row.reach));
    let why = match hand.detail {
        Some(Detail::Overpair) => "Your pair is higher than every board card.",
        Some(Detail::Underpair) => "Your pair is lower than every board card.",
        Some(Detail::TopPair) => "You paired the highest board card.",
        Some(Detail::MiddlePair) => "You paired a card between the high and low.",
        Some(Detail::BottomPair) => "You paired the lowest board card.",
        Some(Detail::Set) => "Your pocket pair matches a board card.",
        Some(Detail::Trips) => "One hole card matches a pair on the board.",
        _ if hand.plays_board() => "Neither hole card improves the board.",
        _ => &share,
    };
    label(ui, at(69.), why, 13., MUTED);
    heading(ui, at(99.), "Best five", 15., TEXT);
    let used = match hand.hole_cards_used {
        0 => "Plays the board",
        1 => "1 hole card outlined",
        _ => "2 hole cards outlined",
    };
    right(ui, r.right_top() + vec2(0., 99.), used, 14., MINT);
    let width = ((r.width() - 40.) / 5.).min(62.);
    let height = (r.height() * 0.157).min(82.);
    for (i, c) in hand.best_five.into_iter().enumerate() {
        let tile = rect(
            r.left() + 3. + i as f32 * (width + 8.),
            r.top() + 119.,
            width,
            height,
        );
        card(ui, tile, c);
        if cards.contains(&c) {
            outline(ui, tile.expand(3.), 9, MINT);
        }
    }
    let y = r.top() + height + 150.;
    if river {
        heading(
            ui,
            pos2(r.left(), y),
            "River  ·  No cards to come",
            16.,
            TEXT,
        );
        outcomes(ui, rect(r.left(), y + 24., r.width(), 30.), row.outcome);
        return;
    }
    next_cards(ui, r.with_min_y(y), hand.draws);
}

fn next_cards(ui: &Ui, r: Rect, draws: features::Draws) {
    let y = r.top();
    let count = (draws.completions() | draws.redraws).count_ones();
    heading(ui, pos2(r.left(), y), "Next card", 17., TEXT);
    right(
        ui,
        pos2(r.right(), y),
        if draws.redraws == 0 {
            format!("{count} distinct completions")
        } else {
            format!("{count} distinct cards")
        },
        15.,
        MINT,
    );
    let shared = draws.straight & draws.flush;
    let shared_note = if shared == draws.straight_flush {
        "   ·   Straight flush"
    } else {
        ""
    };
    let mut top = y + 32.;
    for (title, mask, suffix) in [
        ("Straight", draws.straight, ""),
        ("Flush", draws.flush, ""),
        ("Shared", shared, shared_note),
        ("Redraw", draws.redraws, ""),
    ] {
        if mask == 0 {
            continue;
        }
        label(
            ui,
            pos2(r.left(), top),
            format!("{title}  {}{suffix}", mask.count_ones()),
            14.,
            TEXT,
        );
        let names = (0..52)
            .filter(|&c| mask & (1u64 << c) != 0)
            .map(card_name)
            .collect::<Vec<_>>();
        right(ui, pos2(r.right(), top), names.join("  "), 14., MINT);
        top += 25.;
    }
    if count == 0 {
        label(
            ui,
            pos2(r.left(), top),
            "No immediate straight or flush draw.",
            14.,
            TEXT,
        );
        top += 25.;
    }
    let note = if draws.redraws != 0 {
        "Redraws improve a made straight or flush. "
    } else if shared != 0 {
        "Shared cards count once. "
    } else {
        ""
    };
    paragraph(
        ui,
        r.with_min_y(top - 2.),
        format!(
            "{note}Board-only draws are excluded. Draws ignore opposing cards. Equity uses both ranges. An improvement can still lose."
        ),
        MUTED,
    );
}
