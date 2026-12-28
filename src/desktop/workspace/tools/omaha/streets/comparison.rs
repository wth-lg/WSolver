//! Two alternative holdings at the same public decision. Only changing the pair
//! reads the frozen policy again. No opposing cards enter the comparison.
use super::{
    super::report::pct,
    practice::repeated,
    spots::Origin,
    view::{SEAT, line_text, shortcut},
    *,
};
use chop_solver::cards::{Card, card_name};
use wsolver::{
    equity::omaha::{
        Category,
        postflop::navigation::{
            Explorer, Holding, Next, Position, RiverComparison, RiverHand, Step,
        },
    },
    pot_limit::Action,
};

pub(super) const COMPARE: &str = "Compare calls";
const BACK: &str = "Back to hand";

pub(super) struct Comparison {
    board: Vec<Card>,
    reach: f64,
    raises: bool,
    choices: Vec<[Card; 4]>,
    price: Result<RiverComparison, &'static str>,
    last_frame: u64,
}

fn eligible(h: &Holding<'_>) -> bool {
    h.share > 0. && h.metrics.action_ev.is_some()
}

fn price(
    game: &Explorer,
    line: &[Step],
    seat: usize,
    pair: [[Card; 4]; 2],
) -> Result<RiverComparison, &'static str> {
    game.compare_river(line, seat, pair, 4096, &false.into())?
        .map(|p| p.next)
        .ok_or("Comparison cancelled.")
}

impl Comparison {
    pub fn available(pos: &Position<'_>, selected: usize) -> bool {
        let Next::Act { actions, hands, .. } = &pos.next else {
            return false;
        };
        pos.board.len() == 5
            && pos.reach > 0.
            && matches!(
                actions.as_slice(),
                [(Action::Fold, _), (Action::Call(_), _), ..]
            )
            && hands.get(selected).is_some_and(eligible)
            && hands
                .iter()
                .enumerate()
                .any(|(i, h)| i != selected && eligible(h))
    }

    pub fn start(
        ui: &Ui,
        game: &Explorer,
        line: &[Step],
        pos: &Position<'_>,
        selected: usize,
    ) -> Option<Box<Self>> {
        let Next::Act {
            seat,
            hands,
            actions,
        } = &pos.next
        else {
            return None;
        };
        let first = hands.get(selected).filter(|h| eligible(h))?.combo.cards;
        let choices: Vec<_> = hands
            .iter()
            .filter(|h| eligible(h))
            .map(|h| h.combo.cards)
            .collect();
        let second = *choices.iter().find(|&&c| c != first)?;
        ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(BACK)));
        Some(Box::new(Self {
            board: pos.board.to_vec(),
            reach: pos.reach,
            raises: actions.len() > 2,
            choices,
            price: price(game, line, *seat, [first, second]),
            last_frame: ui.ctx().cumulative_frame_nr(),
        }))
    }

    pub fn show(
        &mut self,
        ui: &Ui,
        body: Rect,
        gap: f32,
        game: &Explorer,
        line: &[Step],
        source: &Spot,
    ) -> bool {
        let frame = ui.ctx().cumulative_frame_nr();
        if frame > self.last_frame + 1 || shortcut(ui, Key::Escape) {
            return false;
        }
        self.last_frame = frame;
        let top = body.with_max_y(body.top() + 136.);
        panel(ui, top);
        if button(
            ui,
            rect(top.right() - 158., top.top() + 15., 142., 34.),
            BACK,
            None,
        ) && !repeated(ui)
        {
            return false;
        }
        let p = match &self.price {
            Ok(p) => p,
            Err(e) => {
                paragraph(ui, top.shrink(20.).with_max_x(top.right() - 170.), e, GOLD);
                readout(ui, top, "comparison error", || e.to_string());
                return true;
            }
        };
        let aces = source.origin == Origin::Aces;
        let title = if aces {
            "One ace changes the river call"
        } else {
            "Compare river calls"
        };
        let title = format!("{title}   ·   {} to act", SEAT[p.seat]);
        let at = |y| top.min + vec2(264., y);
        heading(ui, at(29.), &title, 21., TEXT);
        cards(ui, top.min + vec2(18., 15.), 39., &self.board, &[]);
        let cost = format!(
            "Call {} chips for a pot of {}   ·   You need {} of the pot to break even",
            p.call,
            p.contested,
            pct(p.required_pot_share)
        );
        heading(ui, at(60.), &cost, 16., GOLD);
        let mut rules = vec![format!("{} each after matching", p.matched)];
        if p.refund > 0 {
            rules.push(format!(
                "{} gets {} unmatched chips back",
                SEAT[1 - p.seat],
                p.refund
            ));
        }
        if p.contested % 2 == 1 {
            rules.push(format!("Tie pays you {} (odd chip to OOP)", p.tie_award));
        }
        if self.raises {
            rules.push("Raising could be better. See Back to hand.".into());
        }
        let rules = rules.join("   ·   ");
        label(ui, at(84.), &rules, 14., TEXT);
        let path = format!(
            "{}   ·   Chance of this line {}   ·   {}   ·   {}",
            line_text(line),
            pct(self.reach),
            source.training.summary(),
            if matches!(game.solution().stopped, Stop::Target) {
                "Target met"
            } else {
                "Provisional"
            }
        );
        paragraph(
            ui,
            top.shrink2(vec2(18., 0.)).with_min_y(top.top() + 98.),
            &path,
            MUTED,
        );
        readout(ui, top, "river comparison", || {
            format!(
                "{title}. Board {}. {cost}. {rules}. {path}",
                card_names(&self.board)
            )
        });

        let footer = body.with_min_y(body.bottom() - 78.);
        let width = (body.width() - gap) * 0.5;
        for (i, h) in p.hands.iter().enumerate() {
            let r = rect(
                body.left() + i as f32 * (width + gap),
                top.bottom() + gap,
                width,
                footer.top() - top.bottom() - 2. * gap,
            );
            panel(ui, r);
            hand(ui, r.shrink(18.), i, h);
            if self.choices.len() > 2
                && let Some(pair) = pick(ui, r, &self.choices, p, i)
            {
                self.price = price(game, line, p.seat, pair);
                ui.ctx().request_discard("Change river holding");
                return true;
            }
        }
        panel(ui, footer);
        let insight = if aces {
            "You have a pair of kings either way. Only the ace of spades blocks a likely flush, so you win often enough to call."
        } else {
            "Your opponent can’t hold your cards. Each possible hand counts by its starting weight and how often it takes this line."
        };
        let note = "Win, tie and loss reflect how often each opposing hand reaches this spot. Call vs fold is the average change in chips.";
        heading(ui, footer.min + vec2(18., 24.), insight, 15., MINT);
        label(ui, footer.min + vec2(18., 52.), note, 14., TEXT);
        readout(ui, footer, "river explanation", || {
            format!("{insight} {note}")
        });
        true
    }
}

fn pick(
    ui: &Ui,
    r: Rect,
    choices: &[[Card; 4]],
    p: &RiverComparison,
    i: usize,
) -> Option<[[Card; 4]; 2]> {
    let mut pair = p.hands.each_ref().map(|h| h.cards);
    let current = choices.iter().position(|c| *c == pair[i])?;
    let count = choices.len();
    let side = if i == 0 { "left" } else { "right" };
    let name = format!("Hand {} of {count}", current + 1);
    right(ui, r.right_top() + vec2(-18., 30.), &name, 14., MUTED);
    for (title, offset, step) in [("Previous", 176., count - 1), ("Next", 92., 1)] {
        let b = rect(r.right() - offset, r.top() + 46., 74., 29.);
        let response = keyed_button(ui, b, title, None, ("river hand", i, title));
        response.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                true,
                format!("{title} hand on the {side}. {name}"),
            )
        });
        if response.clicked() && !repeated(ui) {
            let mut n = (current + step) % count;
            if choices[n] == pair[1 - i] {
                n = (n + step) % count;
            }
            pair[i] = choices[n];
            return Some(pair);
        }
    }
    None
}

fn hand(ui: &Ui, r: Rect, i: usize, h: &RiverHand) {
    use Category::*;
    let category = match h.best.category {
        HighCard => "High card",
        OnePair => "One pair",
        TwoPair => "Two pair",
        ThreeOfAKind => "Three of a kind",
        Straight => "Straight",
        Flush => "Flush",
        FullHouse => "Full house",
        FourOfAKind => "Four of a kind",
        StraightFlush => "Straight flush",
    };
    let names = |c: &[Card]| {
        c.iter()
            .copied()
            .map(card_name)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let witness = format!(
        "{category}   ·   {} in hand  +  {} on board",
        names(&h.best.hole),
        names(&h.best.board)
    );
    let w = (r.height() * 0.16).min(54.);
    cards(ui, r.min, w, &h.cards, &h.best.hole);
    let at = |n: f32| r.min + vec2(0., w * 1.36 + 21. + n * (r.height() - w * 1.36 - 34.) / 6.);
    let amount = decimal(h.call_minus_fold, 2);
    let delta = format!(
        "{}{} chips",
        if h.call_minus_fold > 0. { "+" } else { "" },
        amount
    );
    let values = format!(
        "Net from start    Fold {}    ·    Call {}",
        decimal(h.fold_ev, 2),
        decimal(h.call_ev, 2)
    );
    let mix = format!(
        "Strategy    Fold {}    ·    Call {}",
        pct(h.fold_frequency),
        pct(h.call_frequency)
    );
    let support = format!(
        "{} of your range here   ·   {} possible opposing hand{}",
        pct(h.share),
        h.opponents,
        if h.opponents == 1 { "" } else { "s" }
    );
    let outcomes = format!(
        "Win {}    Tie {}    Lose {}",
        pct(h.win),
        pct(h.tie),
        pct(h.loss)
    );
    let share = format!(
        "Showdown share {}   ·   Wins plus half the ties",
        pct(h.showdown_share)
    );
    heading(ui, at(0.), &witness, 15., TEXT);
    label(ui, at(1.), &support, 14., MUTED);
    heading(ui, at(2.), &outcomes, 16., TEXT);
    label(ui, at(3.), &share, 14., MUTED);
    ui.painter()
        .hline(r.x_range(), at(3.5).y, Stroke::new(1., LINE));
    heading(ui, at(4.25), "Call vs fold", 17., TEXT);
    heading(
        ui,
        at(4.25) + vec2(132., 0.),
        &delta,
        22.,
        if h.call_minus_fold < 0. { GOLD } else { MINT },
    );
    label(ui, at(5.2), &values, 15., TEXT);
    label(ui, at(6.), &mix, 14., MUTED);
    readout(ui, r, ("river hand", i), || {
        format!(
            "{}. {category}. {} in hand, {} on board. {support}. {outcomes}. {share}. Call versus fold {delta}. {values}. {mix}",
            card_names(&h.cards),
            card_names(&h.best.hole),
            card_names(&h.best.board)
        )
    });
}
