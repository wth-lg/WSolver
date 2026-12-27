use super::*;
use crate::desktop::model::{class, class_index};
use chop_solver::{
    cards::{Card, parse_card},
    solve::NodeReport,
};
use wsolver::Stop;

pub(super) struct Results {
    spot: PreflopSpot,
    grids: [Grid; 3],
    stop: Stop,
    iterations: u32,
    gap: f64,
    step: usize,
    selected: usize,
    exact: usize,
}

#[derive(Default, Clone)]
struct Action {
    frequency: f64,
    ev: f64,
}

struct Hand {
    cards: [Card; 2],
    weight: f32,
    actions: Vec<Action>,
}

#[derive(Default)]
struct Cell {
    hands: Vec<Hand>,
    actions: Vec<Action>,
    mass: f64,
}

struct Grid {
    cells: Vec<Cell>,
    count: usize,
    supplied: usize,
    mix: Vec<f64>,
}

fn cards(s: &str) -> Result<[Card; 2], String> {
    Ok([parse_card(&s[..2])?, parse_card(&s[2..])?])
}

impl Grid {
    // The report's reach includes only the acting player's earlier choices.
    // At the root, opponents hold their initial range. Later they had to raise
    // or shove (the last action in their previous report).
    fn new(node: &NodeReport, other: &NodeReport, root: bool) -> Result<Self, String> {
        let mut opponents = Vec::new();
        for c in &other.combos {
            let p = if root {
                1.
            } else {
                *c.strategy.last().unwrap()
            };
            opponents.push((cards(&c.cards)?, f64::from(c.reach) * f64::from(p)));
        }
        let mut cells: Vec<Cell> = (0..169).map(|_| Cell::default()).collect();
        let (mut count, mut total) = (0, 0.);
        let mut mix = vec![0.; node.actions.len()];
        for c in &node.combos {
            if c.reach <= 0. || c.ev.iter().any(Option::is_none) {
                continue;
            }
            let hand = cards(&c.cards)?;
            let live: f64 = opponents
                .iter()
                .filter(|([a, b], _)| !hand.contains(a) && !hand.contains(b))
                .map(|(_, w)| w)
                .sum();
            let mass = live * f64::from(c.reach);
            if mass <= 0. {
                continue;
            }
            let actions: Vec<_> = c
                .strategy
                .iter()
                .zip(&c.ev)
                .map(|(&p, ev)| Action {
                    frequency: p.into(),
                    ev: ev.unwrap().into(),
                })
                .collect();
            let cell = &mut cells[class_index(hand)];
            cell.actions.resize(actions.len(), Action::default());
            for ((sum, a), frequency) in cell.actions.iter_mut().zip(&actions).zip(&mut mix) {
                *frequency += mass * a.frequency;
                sum.frequency += mass * a.frequency;
                sum.ev += mass * a.ev;
            }
            cell.mass += mass;
            count += 1;
            total += mass;
            cell.hands.push(Hand {
                cards: hand,
                weight: c.weight,
                actions,
            });
        }
        if total > 0. {
            for frequency in &mut mix {
                *frequency /= total;
            }
        }
        for cell in &mut cells {
            for a in &mut cell.actions {
                a.frequency /= cell.mass;
                a.ev /= cell.mass;
            }
        }
        Ok(Self {
            cells,
            count,
            supplied: node.combos.len(),
            mix,
        })
    }

    fn first(&self) -> usize {
        self.cells
            .iter()
            .position(|c| !c.hands.is_empty())
            .unwrap_or_default()
    }
}

impl Results {
    pub(super) fn solve(spot: PreflopSpot) -> Result<Self, String> {
        let solution = wsolver::preflop(spot.clone())?;
        let [open, reply, call] = solution.nodes.as_slice() else {
            return Err("Expected three preflop decisions.".into());
        };
        let grids = [
            Grid::new(open, reply, true)?,
            Grid::new(reply, open, false)?,
            Grid::new(call, reply, false)?,
        ];
        Ok(Self {
            spot,
            selected: grids[0].first(),
            grids,
            stop: solution.stopped,
            iterations: solution.iterations,
            gap: solution.exploitability_pct,
            step: 0,
            exact: 0,
        })
    }
}

const ACTIVE: [&str; 3] = ["Raise", "Shove", "Call"];

fn pct(p: f64) -> String {
    if p > 0. && p < 0.000001 {
        "<0.0001%".into()
    } else if p < 1. && p > 0.999999 {
        ">99.9999%".into()
    } else {
        format!("{:.4}%", p * 100.)
    }
}

fn value(v: f64) -> String {
    if v.abs() >= 1000. || (v != 0. && v.abs() < 0.000001) {
        format!("{v:.3e}")
    } else {
        format!("{v:.6}")
    }
}

impl Results {
    pub(super) fn show(&mut self, ui: &Ui, main: Rect, info: Rect) {
        let w = (main.width() - 12.) / 3.;
        for (i, title) in STEPS.iter().enumerate() {
            let tab = rect(main.left() + i as f32 * (w + 6.), main.top(), w, 34.);
            if button(ui, tab, title, (i == self.step).then_some(MINT)) {
                self.step = i;
                self.selected = self.grids[i].first();
                self.exact = 0;
                ui.ctx().request_discard("Change preflop decision");
            }
        }
        let s = &self.spot;
        let (actor, cost, pot) = match self.step {
            0 => (
                "Opener",
                s.open - s.opener_posted,
                s.opener_posted + s.responder_posted + s.dead,
            ),
            1 => (
                "Responder",
                s.stack - s.responder_posted,
                s.open + s.responder_posted + s.dead,
            ),
            _ => ("Opener", s.stack - s.open, s.open + s.stack + s.dead),
        };
        let play = ACTIVE[self.step];
        let title = format!("{actor}   ·   {play} adds {} bb", chips(cost));
        let pot = format!("Pot {} bb", chips(pot));
        let title = ui.painter().text(
            main.min + vec2(0., 58.),
            Align2::LEFT_CENTER,
            title,
            bold(15.),
            TEXT,
        );
        let pot = ui
            .painter()
            .layout_no_wrap(pot, FontId::proportional(14.), MUTED);
        let wrap = if title.right() + 12. + pot.size().x > main.right() {
            20.
        } else {
            0.
        };
        ui.painter().galley(
            main.right_top() + vec2(-pot.size().x, 58. + wrap - pot.size().y / 2.),
            pot,
            MUTED,
        );
        let grid = &self.grids[self.step];
        let (stop, hint, color) = match self.stop {
            Stop::Target if grid.count < grid.supplied => {
                ("Target met", "Only hands with live EVs are shown.", MINT)
            }
            Stop::Target => ("Target met", "Select a colored hand to inspect it.", MINT),
            Stop::Iterations => ("Target missed", "Iteration limit. Try a higher cap.", GOLD),
            Stop::Deadline => ("Target missed", "Time limit. Try a looser target.", GOLD),
        };
        heading(ui, info.min + vec2(0., 14.), stop, 18., color);
        right(
            ui,
            info.right_top() + vec2(0., 14.),
            format!("{} iterations", self.iterations),
            13.,
            MUTED,
        );
        label(
            ui,
            info.min + vec2(0., 42.),
            format!("Gap {}% of starting pot", value(self.gap)),
            16.,
            TEXT,
        );
        label(ui, info.min + vec2(0., 66.), hint, 14., MUTED);
        if grid.count == 0 {
            paragraph(
                ui,
                main.with_min_y(main.top() + 108.),
                "No live deals with an EV here. Check shared cards, earlier folds and very small range weights.",
                GOLD,
            );
            return;
        }
        let matrix = main
            .with_min_y(main.top() + 80. + wrap)
            .with_max_y(main.bottom() - 60.);
        if let Some(index) = grid.draw(ui, matrix, self.selected, play) {
            self.selected = index;
            self.exact = 0;
        }
        let legend = matrix.bottom() + 20.;
        heading(
            ui,
            pos2(main.left(), legend),
            format!("{play}  {}", pct(*grid.mix.last().unwrap())),
            15.,
            MINT,
        );
        if grid.mix.len() == 1 {
            right(ui, pos2(main.right(), legend), "Forced open", 15., GOLD);
        } else {
            right(
                ui,
                pos2(main.right(), legend),
                format!("Fold  {}", pct(grid.mix[0])),
                15.,
                BLUE,
            );
        }
        label(
            ui,
            pos2(main.left(), legend + 28.),
            format!(
                "Live combos  {} of {}   ·   Weighted by reach and blockers",
                grid.count, grid.supplied
            ),
            13.,
            MUTED,
        );
        let cell = &grid.cells[self.selected];
        let r = info.with_min_y(info.top() + 94.);
        cell.inspect(ui, r, self.selected, &mut self.exact, play);
        let fold = chips(s.open - s.opener_posted);
        let note = if self.step == 2 {
            format!(
                "Folding here loses {fold} bb above the opener’s post. Calling matches the shove."
            )
        } else {
            "EV starts after posts. Folding immediately earns zero. The raise amount includes the opener’s post.".into()
        };
        paragraph(ui, info.with_min_y(info.bottom() - 66.), note, MUTED);
    }
}

impl Grid {
    fn draw(&self, ui: &Ui, r: Rect, selected: usize, play: &str) -> Option<usize> {
        let step = r.size() / 13.;
        let font = bold((step.x * 0.36).clamp(11., 15.));
        let mut picked = None;
        let p = ui.painter();
        for (i, cell) in self.cells.iter().enumerate() {
            let min = r.min + vec2((i % 13) as f32, (i / 13) as f32) * step;
            let tile = Rect::from_min_size(min, step).shrink(1.2);
            let name = class(i);
            let color = if let Some(a) = cell.actions.last() {
                let response = hit(ui, tile, ("preflop class", i));
                let tip = format!("{name}   ·   {play} {}", pct(a.frequency));
                response.widget_info(|| {
                    WidgetInfo::selected(Role::RadioButton, true, i == selected, &tip)
                });
                if response.clicked() {
                    picked = Some(i);
                }
                if selected == i || response.hovered() || response.has_focus() {
                    p.rect_filled(tile.expand(1.8), 5, TEXT);
                }
                p.rect_filled(tile, 4, BLUE);
                let split = tile.left() + tile.width() * a.frequency as f32;
                p.with_clip_rect(tile.with_max_x(split))
                    .rect_filled(tile, 4, MINT);
                response.on_hover_text(tip);
                INK
            } else {
                p.rect_filled(tile, 4, rgb(32, 41, 55));
                rgb(122, 139, 161)
            };
            p.text(
                tile.center(),
                Align2::CENTER_CENTER,
                name,
                font.clone(),
                color,
            );
        }
        picked
    }
}

impl Cell {
    fn inspect(&self, ui: &Ui, r: Rect, selected: usize, exact: &mut usize, play: &str) {
        let n = self.hands.len();
        let x = r.left();
        let y = r.top();
        let end = r.right();
        ui.painter().hline(r.x_range(), y, Stroke::new(1., LINE));
        heading(
            ui,
            pos2(x, y + 24.),
            format!("{} average", class(selected)),
            19.,
            TEXT,
        );
        right(ui, pos2(end, y + 24.), format!("{n} live"), 14., MUTED);
        table(ui, r.with_min_y(y + 44.), &self.actions, play);
        let cy = y + 133. + (r.height() - 430.).max(0.) / 2.;
        ui.painter().hline(r.x_range(), cy, Stroke::new(1., LINE));
        if n > 1 {
            if button(ui, rect(end - 114., cy + 15., 54., 30.), "Prev", None) {
                *exact = (*exact + n - 1) % n;
            }
            if button(ui, rect(end - 54., cy + 15., 54., 30.), "Next", None) {
                *exact = (*exact + 1) % n;
            }
        }
        heading(
            ui,
            pos2(x, cy + 30.),
            format!("Combo {} of {n}", *exact + 1),
            16.,
            TEXT,
        );
        let hand = &self.hands[*exact];
        for (i, c) in hand.cards.into_iter().enumerate() {
            card(ui, rect(x + 43. * i as f32, cy + 56., 37., 50.), c);
        }
        let [a, b] = hand.cards.map(chop_solver::cards::card_name);
        heading(ui, pos2(x + 98., cy + 70.), format!("{a}{b}"), 19., TEXT);
        label(
            ui,
            pos2(x + 98., cy + 96.),
            format!("Weight {}", chips(hand.weight)),
            14.,
            MUTED,
        );
        table(ui, r.with_min_y(cy + 123.), &hand.actions, play);
    }
}

fn table(ui: &Ui, r: Rect, actions: &[Action], play: &str) {
    let x = r.left();
    let y = r.top() + 9.;
    let mid = x + r.width() * 0.57;
    label(ui, pos2(x, y), "Action", 13., MUTED);
    right(ui, pos2(mid, y), "Frequency", 13., MUTED);
    right(ui, pos2(r.right(), y), "EV (bb)", 13., MUTED);
    for (i, a) in actions.iter().rev().enumerate() {
        let y = y + 26. * (i + 1) as f32;
        let (name, color) = if i == 0 { (play, MINT) } else { ("Fold", BLUE) };
        heading(ui, pos2(x, y), name, 15., color);
        right(ui, pos2(mid, y), pct(a.frequency), 14., TEXT);
        right(ui, pos2(r.right(), y), value(a.ev), 14., TEXT);
    }
}
