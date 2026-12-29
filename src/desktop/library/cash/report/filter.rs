//! A filter selects physical boards before aggregation. Its probability includes
//! unsaved flops, even when no saved strategy can be displayed.
mod draw;
use super::super::{
    flop::{count, grid},
    practice::repeating,
};
use super::{Comparison, values};
use crate::desktop::paint::*;
use chop_solver::cards::{Card, card_name};
use eframe::egui::*;
use wsolver::reports::flops::{Catalog, Flop, Pairing, Suits};

const FILTER: &str = "Filter flops";
const APPLY: &str = "Apply filters";
const SUITS: [&str; 4] = ["All suits", "Rainbow", "Two-tone", "Monotone"];
const PAIRS: [&str; 4] = ["All ranks", "Unpaired", "One pair", "Trips"];
const RUN: [&str; 4] = ["Any", "1 rank", "2 ranks", "3 ranks"];
const TOP: [&str; 14] = [
    "All", "A", "K", "Q", "J", "T", "9", "8", "7", "6", "5", "4", "3", "2",
];

#[derive(Default, Clone, PartialEq)]
pub(super) struct Filter {
    suits: usize,
    pairing: usize,
    run: usize,
    high: usize,
    cards: Vec<Card>,
}

impl Filter {
    pub(super) fn matches(&self, f: &Flop) -> bool {
        let suits = match f.suits {
            Suits::Rainbow => 1,
            Suits::TwoTone => 2,
            Suits::Monotone => 3,
        };
        let pairs = match f.pairing {
            Pairing::Unpaired => 1,
            Pairing::Pair => 2,
            Pairing::Trips => 3,
        };
        (self.suits == 0 || self.suits == suits)
            && (self.pairing == 0 || self.pairing == pairs)
            && (self.run == 0 || self.run == usize::from(f.connected))
            && (self.high == 0 || self.high == usize::from(13 - f.high_rank))
            && self.cards.iter().all(|c| f.cards.contains(c))
    }
    fn description(&self) -> String {
        let mut parts = vec![];
        if self.suits != 0 {
            parts.push(SUITS[self.suits].into())
        }
        if self.pairing != 0 {
            parts.push(PAIRS[self.pairing].into())
        }
        if self.run != 0 {
            parts.push(format!("{} in a straight", self.run))
        }
        if self.high != 0 {
            parts.push(format!("{} high", TOP[self.high]))
        }
        if !self.cards.is_empty() {
            parts.push(
                self.cards
                    .iter()
                    .copied()
                    .map(card_name)
                    .collect::<Vec<_>>()
                    .join(" "),
            )
        }
        if parts.is_empty() {
            "All flops".into()
        } else {
            parts.join("  ·  ")
        }
    }
    fn stats(&self, catalog: &Catalog) -> Scope {
        let selection = catalog.select(|f| self.matches(f));
        Scope {
            possible: selection.boards.len(),
            chance: selection.coverage,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Scope {
    possible: usize,
    pub(super) chance: f64,
}

impl Scope {
    pub(super) fn summary(self, n: usize) -> String {
        let possible = count(self.possible);
        let boards = if self.possible == 1 { "flop" } else { "flops" };
        format!(
            "{n} of {possible} {boards}  ·  Filter chance {:.5}%",
            self.chance * 100.
        )
    }
}

pub(super) struct Filters {
    pub(super) current: Filter,
    pub(super) scope: Scope,
    draft: Option<(Filter, Scope, Option<draw::Draw>)>,
    focus: bool,
}

impl Filters {
    pub(super) fn new() -> Self {
        Self {
            current: Filter::default(),
            scope: Scope {
                possible: 22100,
                chance: 1.,
            },
            draft: None,
            focus: false,
        }
    }
    pub(super) fn open(&self) -> bool {
        self.draft.is_some()
    }
    pub(super) fn control(&mut self, ui: &Ui, r: Rect) {
        let b = button_response(ui, r, FILTER, Some(BLUE));
        b.widget_info(|| WidgetInfo::labeled(Role::Button, true, FILTER));
        if std::mem::take(&mut self.focus) {
            b.request_focus();
        }
        if b.clicked() && !repeating(ui) {
            self.draft = Some((self.current.clone(), self.scope, None));
            self.focus = true;
            ui.ctx().request_discard("Choose flops");
        }
    }
    pub(super) fn exact(&self) -> bool {
        self.current.cards.len() == 3 && self.scope.chance > 0.
    }
    pub(super) fn preview(&mut self, ui: &Ui, area: Rect) -> Option<[Card; 3]> {
        let cards: [Card; 3] = self.current.cards.as_slice().try_into().ok()?;
        if self.scope.chance <= 0. {
            return None;
        }
        ui.painter().rect_filled(area, 12, WELL);
        let at = |x, y| area.min + vec2(x, y);
        super::super::practice::cards(ui, at(20., 14.), &cards, 48.);
        let title = "Study this flop with the same starting ranges";
        let note = "Preview the pot and memory. Solve in Study for a strategy.";
        heading(ui, at(210., 32.), title, 17., TEXT);
        label(ui, at(210., 62.), note, 15., MUTED);
        readout(
            ui,
            area.with_max_x(area.right() - 211.),
            "unsolved flop",
            || format!("{}. {title}. {note}", card_names(&cards)),
        );
        let open = button(
            ui,
            Rect::from_min_size(at(680., 25.), vec2(180., 44.)),
            "Preview this flop",
            Some(BLUE),
        );
        if open && !repeating(ui) {
            self.focus = true;
            return Some(cards);
        }
        None
    }

    pub(super) fn label(&self) -> String {
        self.current.description()
    }
    fn apply(&mut self, ui: &Ui) {
        let (current, scope, _) = self.draft.take().expect("open filter");
        self.current = current;
        self.scope = scope;
        self.focus = true;
        ui.ctx().request_discard("Apply filters");
    }
    pub(super) fn clear(&mut self, ui: &Ui) {
        *self = Self::new();
        self.focus = true;
        ui.ctx().request_discard("Show all flops");
    }
}

impl Comparison {
    pub(in super::super) fn dismiss(&mut self, ui: &Ui) -> bool {
        if self.filters.draft.take().is_none() {
            return false;
        }
        self.filters.focus = true;
        ui.ctx().request_discard("Restore the comparison");
        true
    }

    pub(super) fn edit(&mut self, ui: &mut Ui, r: Rect) {
        let (draft, scope, shown) = self.filters.draft.as_mut().expect("open filter");
        let p = r.min;
        let at = |x, y| p + vec2(x, y);
        let area = |x, y, w, h| Rect::from_min_size(at(x, y), vec2(w, h));
        heading(ui, at(0., 19.), FILTER, 26., TEXT);
        let tip = if self.family.is_some() {
            "100 bb   ·   Assumed ranges"
        } else {
            "Combine filters to choose flops."
        };
        label(ui, at(173., 20.), tip, 16., MUTED);
        readout(ui, area(0., 0., 555., 42.), "filter tip", || {
            format!("{FILTER}. {tip}")
        });
        if button(
            ui,
            area(704., 0., 186., 39.),
            if self.training {
                "Back to setup"
            } else {
                "Back to comparison"
            },
            None,
        ) && !repeating(ui)
        {
            ui.close();
            return;
        }
        let before = draft.clone();
        if button(ui, area(568., 0., 123., 39.), "Reset filters", None) && !repeating(ui) {
            *draft = Filter::default();
            *shown = None;
        }
        let mut focus = std::mem::take(&mut self.filters.focus);
        let mut choices = |y: f32, name: &str, list: &[&str], active: &mut usize| {
            heading(ui, at(0., y), name, 16., TEXT);
            let w = if list.len() == 4 { 108. } else { 64. };
            for (i, &v) in list.iter().enumerate() {
                let selected = *active == i;
                let btn = keyed_button(
                    ui,
                    area(w * i as f32, y + 20., w - 7., 37.),
                    v,
                    selected.then_some(MINT),
                    ("texture", name, v),
                );
                btn.widget_info(|| {
                    WidgetInfo::selected(Role::RadioButton, true, selected, format!("{name}, {v}"))
                });
                if focus && selected {
                    focus = false;
                    btn.request_focus();
                }
                if btn.clicked() && !repeating(ui) {
                    *active = i;
                }
            }
        };
        choices(77., "Suits", &SUITS, &mut draft.suits);
        choices(165., "Pairing", &PAIRS, &mut draft.pairing);
        choices(
            253.,
            "Most ranks in one five-card straight",
            &RUN,
            &mut draft.run,
        );
        choices(380., "Highest rank", &TOP, &mut draft.high);
        let hint = "Aces can be low or high. Pairs count as one rank.";
        label(ui, at(0., 336.), hint, 15., MUTED);
        readout(ui, area(0., 317., 420., 38.), "run instructions", || {
            hint.into()
        });
        heading(ui, at(455., 77.), "Must contain", 16., TEXT);
        right(
            ui,
            at(889., 77.),
            "Up to three cards, in any order",
            15.,
            MUTED,
        );
        readout(ui, area(455., 60., 435., 34.), "filter cards", || {
            format!(
                "Must contain up to three cards. {}",
                card_names(&draft.cards)
            )
        });
        grid(ui, area(455., 56., 435., 310.), &mut draft.cards);
        if *draft != before {
            *shown = None;
            *scope = draft.stats(self.data.catalog());
            ui.ctx().request_discard("Update board coverage");
        }
        if let Some(cards) = draw::offer(
            ui,
            area(455., 335., 435., 59.),
            self.data.catalog(),
            draft,
            *scope,
            shown,
        ) {
            draft.cards = cards.to_vec();
            *scope = draft.stats(self.data.catalog());
            self.filters.apply(ui);
            return;
        }
        let saved = self
            .data
            .report(self.paths[self.active], |f| draft.matches(f))
            .expect("checked path");
        let n = saved.rows.iter().filter_map(values).count();
        let message = if scope.chance == 0. {
            "No possible flops. Try removing a filter."
        } else if saved.rows.is_empty() {
            "Possible, with no saved examples."
        } else if n == 0 {
            "No measured decisions here."
        } else {
            "Coverage uses all matching flops, including unsaved ones."
        };
        let line = scope.summary(n);
        let desc = draft.description();
        heading(ui, at(0., 482.), &desc, 17., TEXT);
        heading(
            ui,
            at(0., 526.),
            &line,
            20.,
            if n == 0 { GOLD } else { MINT },
        );
        label(ui, at(0., 566.), message, 16., MUTED);
        readout(ui, area(0., 460., 676., 132.), "new scope", || {
            format!("{desc}. {line}. {message}")
        });
        if button(ui, area(700., 530., 190., 52.), APPLY, Some(MINT)) && !repeating(ui) {
            self.filters.apply(ui);
        }
    }
}
