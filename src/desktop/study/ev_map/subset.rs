//! Use Study's live rows in grid order, even when Action range sorts by contribution.
use super::*;

pub(super) struct Subset {
    pub origin: breakdown::Breakdown,
    pub name: String,
    pub classes: Vec<Vec<usize>>,
    pub focus: bool,
}

pub(super) fn classes(node: &Decision, ids: &[usize]) -> Vec<Vec<usize>> {
    let mut included = vec![false; node.hands.len()];
    for &id in ids {
        included[id] = true;
    }
    node.cells
        .iter()
        .map(|c| {
            c.indices
                .iter()
                .copied()
                .filter(|&id| included[id])
                .collect()
        })
        .collect()
}

#[derive(Clone, Copy)]
pub(super) struct Stats {
    deals: f64,
    played: f64,
    pub mean: f64,
}

impl Stats {
    fn frequency(self) -> f64 {
        self.played / self.deals
    }

    fn contribution(self, node: &Decision, column: usize) -> Option<f64> {
        let total = breakdown::action_total(node, column);
        (total > 0.).then(|| self.played / total)
    }
}

impl Map {
    pub(super) fn measure(
        &self,
        node: &Decision,
        ids: impl Iterator<Item = usize>,
    ) -> Option<Stats> {
        let (mut deals, mut played, mut delta) = (0., 0., 0.);
        for i in ids {
            let h = &node.hands[i];
            deals += h.deal_share;
            played += h.deal_share * f64::from(h.frequency[self.pair[0]]);
            delta += h.deal_share * self.difference(h);
        }
        (deals > 0.).then(|| Stats {
            deals,
            played,
            mean: delta / deals,
        })
    }
}

impl Subset {
    pub fn summary(
        &self,
        ui: &Ui,
        r: Rect,
        node: &Decision,
        column: usize,
        [first, second]: [&str; 2],
        stats: Option<Stats>,
    ) -> bool {
        ui.painter().rect_filled(r, 10, WELL);
        let p = r.min + vec2(14., 0.);
        let clear = rect(r.right() - 123., r.top() + 12., 110., 38.);
        let clicked = button(ui, clear, "Clear group", None) && !practice::repeating(ui);
        let Some(stats) = stats else {
            let message = "No matching hands with EVs at this decision.";
            label(ui, p + vec2(0., 31.), message, 16., MUTED);
            readout(ui, r.with_max_x(clear.left()), "empty group", || {
                message.into()
            });
            return clicked;
        };
        let rate = share(stats.frequency());
        let part = stats
            .contribution(node, column)
            .map(share)
            .unwrap_or_else(|| "Never played".into());
        let deals = share(stats.deals);
        let mean = signed(stats.mean, 3);
        let combos = count(self.classes.iter().map(Vec::len).sum());
        let area = r.with_max_x(clear.left() - 10.);
        let field = |start: f32, end: f32, top: &str, value: &str, color| {
            let x = p.x + start * area.width();
            let width = area.width() * (end - start) - 18.;
            for (y, text, size, ink) in [(18., top, 14., MUTED), (42., value, 17., color)] {
                ui.painter().text(
                    pos2(x, p.y + y),
                    Align2::LEFT_CENTER,
                    text,
                    fit(ui, text, size, width),
                    ink,
                );
            }
        };
        field(
            0.,
            0.31,
            &format!("{combos} · {deals} of deals"),
            &self.name,
            TEXT,
        );
        field(0.31, 0.54, &format!("{first} within group"), &rate, MINT);
        field(0.54, 0.8, &format!("Group’s share of {first}"), &part, TEXT);
        field(
            0.8,
            1.,
            "Group mean",
            &format!("{mean} bb"),
            ink(stats.mean),
        );
        readout(ui, area, "group figures", || {
            format!(
                "{}. {combos}. {deals} of deals. {first} within group {rate}. Group’s share of {first} {part}. Group mean {first} minus {second} {mean} bb.",
                self.name
            )
        });
        clicked
    }
}
