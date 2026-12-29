use super::*;
use chop_solver::cards::parse_card;
use wsolver::navigation::distribution::Distribution;

pub(super) struct Holding {
    cards: [Card; 2],
    name: String,
    seat: usize,
    initial: f64,
    pub(super) selected: bool,
}

impl Holding {
    pub(super) fn new(study: &Study, seat: usize, name: &str) -> Option<Self> {
        let (a, b) = name.split_at_checked(2)?;
        let cards = [parse_card(a).ok()?, parse_card(b).ok()?];
        // The legal starting deals are identical in both solves. Locks only change actions.
        let initial = share(&study.solved.distribution(0).ok()??, seat, cards);
        Some(Self {
            cards,
            name: name.to_owned(),
            seat,
            initial,
            selected: false,
        })
    }

    pub(super) fn measure(&self, line: &Distribution<'_>) -> Option<Mix> {
        if self.initial <= 0. || self.seat == line.decision.player {
            return None;
        }
        let actions = line.actions_given(self.cards)?;
        // P(line | hand) = P(hand | line) * P(line) / P(hand at street start).
        let reach = share(line, self.seat, self.cards) / self.initial * line.probability;
        Some(Mix {
            reach: reach.min(1.),
            frequencies: actions.into_iter().map(|a| a.probability).collect(),
        })
    }

    pub(super) fn explain(&self) -> String {
        let seat = ["first", "second"][self.seat];
        format!(
            "The {seat} player holds {}. The other player can’t hold either card and responds without seeing them. Changes are in percentage points (pp).",
            self.name
        )
    }
    pub(super) fn filter(&self) -> Option<[Card; 2]> {
        self.selected.then_some(self.cards)
    }

    pub(super) fn available(&self) -> bool {
        self.initial > 0.
    }

    pub(super) fn switch(&mut self, ui: &Ui, p: Pos2, s: f32) {
        for (i, name) in ["All hands".to_owned(), format!("Holding {}", self.name)]
            .iter()
            .enumerate()
        {
            let selected = i == 1;
            let at = rect(
                p.x + i as f32 * 139.,
                p.y,
                if selected { 175. } else { 131. },
                38.,
            );
            if control(ui, at, name, (selected == self.selected).then_some(MINT), s) {
                self.selected = selected;
                ui.ctx().request_discard("Change which deals to count");
            }
        }
        for (i, c) in self.cards.iter().enumerate() {
            card(
                ui,
                rect(p.x + 326. + i as f32 * 34., p.y - 1., 30., 40.),
                *c,
            );
        }
        readout(ui, rect(p.x + 326., p.y, 68., 40.), "reply holding", || {
            let seat = ["Out of position", "In position"][self.seat];
            let status = if self.selected {
                "Using only deals with this hand."
            } else {
                "Using all deals."
            };
            format!("{seat}, {}. {status}", card_names(&self.cards))
        });
    }
}

fn share(d: &Distribution<'_>, seat: usize, [a, b]: [Card; 2]) -> f64 {
    d.hands[seat]
        .iter()
        .find(|h| h.combo.holds(a) && h.combo.holds(b))
        .map_or(0., |h| h.probability)
}
