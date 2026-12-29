//! Inspect a difference in a policy. No evaluation deals enter this view.
mod line;
use super::*;
use crate::desktop::model::{class, class_index};
use crate::desktop::workspace::tools::table::play::percent;
use chop_solver::equity::combo_cards;
use line::Line;

struct Exact {
    combo: u16,
    play: f64,
    samples: u32,
    trained: bool,
}

#[derive(Default)]
struct Row {
    cards: Vec<Exact>,
    play: f64,
    samples: u32,
    alternative: Option<bool>,
}
impl Row {
    fn change(&self, p: f64) -> f64 {
        match self.alternative {
            Some(true) => 1. - p,
            Some(false) => -p,
            None => 0.,
        }
    }
}

pub(super) struct Hands {
    line: Line,
    shared: bool,
    rows: Vec<Row>,
    selected: usize,
    combo: usize,
    focus: bool,
}

impl Hands {
    pub(super) fn new(profile: &Profile, test: &Evaluation, seat: usize) -> Self {
        Self::at(profile, test, Line::initial(seat))
    }

    fn at(profile: &Profile, test: &Evaluation, line: Line) -> Self {
        let seat = line.seat;
        let node = line.node(&profile.tree);
        let d = profile
            .report
            .decisions
            .iter()
            .find(|d| d.node == node)
            .expect("trained position");
        let play = d
            .actions
            .iter()
            .position(|a| *a != Action::Fold)
            .expect("play or fold");
        let mut rows: Vec<_> = (0..169).map(|_| Row::default()).collect();
        let choices = &test.choices[test.choices.partition_point(|c| c.node < node)..];
        for (h, c) in d.hands.iter().zip(choices) {
            debug_assert_eq!((node, seat, h.combo), (c.node, c.actor, c.combo));
            let r = &mut rows[class_index(combo_cards(h.combo as usize))];
            r.samples = c.class_samples.expect("fitted by starting class");
            r.alternative = c.action.map(|a| a == d.actions[play]);
            r.cards.push(Exact {
                combo: h.combo,
                play: h.strategy[play],
                samples: c.fit_samples,
                trained: h.policy_trained,
            });
            r.play += h.strategy[play];
        }
        for r in &mut rows {
            r.play /= r.cards.len() as f64;
        }
        let selected = (0..169)
            .max_by(|a, b| {
                let shift = |i: usize| rows[i].change(rows[i].play).abs();
                shift(*a).total_cmp(&shift(*b))
            })
            .unwrap();
        Self {
            rows,
            line,
            selected,
            combo: 0,
            focus: true,
            shared: profile.report.shares_suits(),
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        row: Rect,
        area: Rect,
        gap: f32,
        profile: &Profile,
        test: &Evaluation,
    ) -> bool {
        let pos = NAMES[self.line.seat].0;
        let title = format!("{pos}    /    {}", method(self.shared));
        heading(ui, row.left_center(), title, 17., TEXT);
        if button(
            ui,
            row.with_min_x(row.right() - 158.),
            "Back to results",
            None,
        ) || chart::key(ui, Key::Escape)
        {
            return true;
        }
        let controls = row
            .with_min_x(row.left() + 188.)
            .with_max_x(row.right() - 167.);
        if self.line.toggle(ui, controls) && !self.line.walk() {
            let mut changed = Self::at(profile, test, self.line);
            changed.selected = self.selected;
            changed.combo = self.combo;
            changed.focus = false;
            *self = changed;
        }
        if self.line.walk() {
            line::won(ui, area);
            return false;
        }
        let left = area.with_max_x(area.left() + (area.width() - gap) * 0.54);
        let right = area.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, right);
        let play = self.line.play();
        self.grid(ui, left.shrink(17.), play);
        self.details(ui, right.shrink(21.), play);
        false
    }

    fn grid(&mut self, ui: &Ui, r: Rect, play: &str) {
        heading(
            ui,
            r.min + vec2(0., 12.),
            format!("{play} frequency"),
            19.,
            TEXT,
        );
        right(
            ui,
            r.right_top() + vec2(0., 12.),
            if self.line.seat == 0 {
                "Select a hand or use the arrow keys"
            } else {
                "Change who plays above   ·   Arrows for hands"
            },
            14.,
            MUTED,
        );
        let area = r.with_min_y(r.top() + 39.).with_max_y(r.bottom() - 50.);
        let dim = (area.size() + vec2(2., 2.)) / 13.;
        let tile = |i: usize| {
            Rect::from_min_size(
                area.min + vec2((i % 13) as f32 * dim.x, (i / 13) as f32 * dim.y),
                dim - vec2(2., 2.),
            )
        };
        let res = hit(ui, area, "starting hand changes");
        if std::mem::take(&mut self.focus) && res.enabled() {
            res.request_focus();
        }
        if res.has_focus() {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    res.id,
                    EventFilter {
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        ..Default::default()
                    },
                )
            });
        }
        let hover = res
            .hover_pos()
            .and_then(|p| (0..169).find(|&i| tile(i).contains(p)));
        let next = if res.clicked_by(PointerButton::Primary) {
            res.request_focus();
            hover
        } else {
            [
                (Key::ArrowUp, -13),
                (Key::ArrowDown, 13),
                (Key::ArrowLeft, -1),
                (Key::ArrowRight, 1),
            ]
            .into_iter()
            .find(|(k, _)| chart::key(ui, *k))
            .map(|(_, delta)| self.selected.saturating_add_signed(delta).min(168))
        };
        if let Some(i) = next
            && i != self.selected
        {
            self.selected = i;
            self.combo = 0;
        }
        res.widget_info(|| {
            WidgetInfo::labeled(
                Role::Button,
                res.enabled(),
                format!(
                    "Compare starting hands. {}. Arrow keys change hand.",
                    class(self.selected)
                ),
            )
        });
        let font = bold((dim.x * 0.35).clamp(11., 15.));
        for (i, row) in self.rows.iter().enumerate() {
            let a = tile(i);
            let shift = row.change(row.play);
            let base = rgb(42, 54, 72);
            let tint = if shift > 0. { MINT } else { CORAL };
            let bg = base.lerp_to_gamma(tint, shift.abs().min(1.) as f32 * 0.92);
            let c = Rgba::from(bg);
            let light = 0.2126 * c.r() + 0.7152 * c.g() + 0.0722 * c.b();
            let fg = if light > 0.179 {
                Color32::BLACK
            } else {
                Color32::WHITE
            };
            ui.painter().rect_filled(a, 3, bg);
            ui.painter().text(
                a.center(),
                Align2::CENTER_CENTER,
                class(i),
                font.clone(),
                fg,
            );
            if i == self.selected || hover == Some(i) {
                outline(
                    ui,
                    a.expand(1.),
                    3,
                    if i == self.selected { TEXT } else { BLUE },
                );
            }
        }
        let bottom = r.bottom() - 20.;
        for (j, (name, color)) in [
            ("Play less", CORAL),
            ("No change", MUTED),
            ("Play more", MINT),
        ]
        .into_iter()
        .enumerate()
        {
            let x = r.left() + r.width() / 3. * j as f32;
            ui.painter()
                .rect_filled(rect(x, bottom - 6., 12., 12.), 3, color);
            label(ui, pos2(x + 20., bottom), name, 14., TEXT);
        }
    }

    fn details(&mut self, ui: &mut Ui, r: Rect, play: &str) {
        let (seat, name) = NAMES[self.line.seat];
        let title = format!("{seat}   /   {name}");
        let line = self.line.describe();
        let at = |y| r.min + vec2(0., y);
        heading(ui, at(11.), &title, 19., TEXT);
        paragraph(ui, rect(r.left(), at(35.).y, r.width(), 54.), &line, MUTED);
        let row = &self.rows[self.selected];
        let n = row.cards.len();
        let key = |x, w| rect(r.right() - x, at(95.).y, w, 40.);
        if button(ui, key(200., 56.), "All", None) {
            self.combo = 0;
        }
        if button(ui, key(137., 65.), "Prev", None) || chart::key(ui, Key::PageUp) {
            self.combo = if self.combo <= 1 { n } else { self.combo - 1 };
        }
        if button(ui, key(65., 65.), "Next", None) || chart::key(ui, Key::PageDown) {
            self.combo = self.combo % n + 1;
        }
        let group = class(self.selected);
        heading(ui, at(115.), &group, 23., TEXT);
        let (who, p, samples, fallback) =
            if let Some(exact) = self.combo.checked_sub(1).map(|j| &row.cards[j]) {
                let cards = combo_cards(exact.combo as usize);
                for (j, c) in cards.into_iter().enumerate() {
                    card(
                        ui,
                        rect(r.left() + 65. + j as f32 * 42., at(87.).y, 38., 55.),
                        c,
                    );
                }
                (
                    card_names(&cards),
                    exact.play,
                    format!(
                        "{} on these cards   ·   {} in group",
                        exact.samples, row.samples
                    ),
                    !exact.trained,
                )
            } else {
                let kind = match n {
                    4 => "Suited",
                    6 => "Pair",
                    _ => "Offsuit",
                };
                let all = format!("{kind}   ·   All {n}");
                label(ui, at(115.) + vec2(65., 0.), &all, 14., MUTED);
                (
                    all,
                    row.play,
                    format!("{} in group", row.samples),
                    row.cards.iter().any(|h| !h.trained),
                )
            };
        let new = match row.alternative {
            Some(true) => play,
            Some(false) => "Fold",
            None => "Keep strategy",
        };
        let mix = percent(p, false);
        let shift = row.change(p) * 100.;
        let movement = if shift == 0. {
            "No change".to_string()
        } else if shift.abs() < 0.01 {
            format!("{} < 0.01 point", if shift > 0. { "Up" } else { "Down" })
        } else {
            format!("{shift:+.2} points")
        };
        let change = if shift == 0. {
            MUTED
        } else if shift > 0. {
            MINT
        } else {
            CORAL
        };
        let labels = [
            (format!("Trained   ·   {play}"), mix.clone(), TEXT),
            ("New plan".into(), new.into(), TEXT),
            (
                format!("Change in {}", play.to_lowercase()),
                movement.clone(),
                change,
            ),
        ];
        for (j, (label, value, tint)) in labels.into_iter().enumerate() {
            let y = 168. + 52. * j as f32;
            let tile = rect(r.left(), at(y).y, r.width(), 47.);
            ui.painter().rect_filled(tile, 7, WELL);
            heading(ui, tile.left_center() + vec2(14., 0.), label, 15., MUTED);
            right(ui, tile.right_center() - vec2(14., 0.), value, 17., tint);
        }
        let support = format!("Fit deals   ·   {samples}");
        heading(ui, at(350.), &support, 14., TEXT);
        let note = if row.alternative.is_none() {
            "No fit deals reached this group. The new plan keeps the original strategy."
        } else if fallback {
            "Untrained cards use an equal mix. All combinations are weighted equally in the group."
        } else {
            "All combinations count equally in the grid. Stronger colors mean a bigger change in how often you play. Changes are in percentage points. Earnings cover the whole seat."
        };
        paragraph(
            ui,
            rect(r.left(), at(375.).y, r.width(), r.height() - 375.),
            note,
            MUTED,
        );
        readout(ui, r, "inspect plan", || {
            format!(
                "{title}. {line} {group}. {who}. Trained {play} {mix}. New plan {new}. Change {movement}. {support}. {note}"
            )
        });
    }
}
