mod raises;
mod stacks;
use super::{Spot, felt, key};
use crate::desktop::paint::*;
use eframe::egui::*;

enum Edit {
    Cancel,
    Use(Spot),
}

fn chips(value: &str) -> Option<u32> {
    let value = value.trim();
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    if (whole.is_empty() && fraction.is_empty()) || !whole.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let half = match fraction.trim_end_matches('0') {
        "" => 0,
        "5" => 1,
        _ => return None,
    };
    let n = if whole.is_empty() {
        0
    } else {
        whole.parse::<u32>().ok()?
    };
    (n <= 9999).then(|| n * 2 + half)
}
enum Page {
    Stacks(stacks::Draft),
    Raises(raises::Draft),
}
pub(super) struct Editor {
    pub(super) preview: Spot,
    start: Option<usize>,
    page: Option<Page>,
}

impl Editor {
    pub(super) fn new(spot: &Spot) -> Self {
        let start = [0, 1, 3]
            .into_iter()
            .find(|&k| Spot::shortcut(&spot.game, k).as_ref() == Some(&spot.line));
        Self {
            preview: spot.clone(),
            start,
            page: None,
        }
    }
    fn reset(&mut self) {
        let k = self.start.unwrap_or(0);
        let line = Spot::shortcut(&self.preview.game, k);
        self.start = Some(if line.is_some() { k } else { 0 });
        self.preview.line = line.unwrap_or_default();
    }
    pub(super) fn show(&mut self, ui: &mut Ui, head: Rect, area: Rect, gap: f32) -> Option<bool> {
        if let Some(page) = &mut self.page {
            let pressed = match page {
                Page::Stacks(d) => d.show(ui, head, area, gap, &self.preview, self.start),
                Page::Raises(d) => d.show(ui, head, area, gap, &self.preview, self.start),
            };
            if let Some(change) = pressed {
                if let Edit::Use(spot) = change {
                    *self = Self::new(&spot);
                }
                self.page = None;
                ui.ctx().request_discard("Return to preflop settings");
            }
            return None;
        }
        heading(ui, head.left_center(), "Preflop setup", 20., TEXT);
        let yes = head.with_min_x(head.right() - 164.);
        if button(ui, yes, "Apply setup", Some(MINT)) || key(ui, Key::Enter) {
            return Some(true);
        }
        if button(ui, yes.translate(vec2(-174., 0.)), "Discard changes", None)
            || key(ui, Key::Escape)
        {
            return Some(false);
        }
        if button(
            ui,
            rect(head.right() - 490., head.top(), 142., 36.),
            "Stacks & ante",
            None,
        ) {
            self.page = Some(Page::Stacks(stacks::Draft::new(&self.preview)));
            ui.ctx().request_discard("Set starting stacks");
            return None;
        }
        if button(
            ui,
            rect(head.right() - 642., head.top(), 142., 36.),
            "Raise sizes",
            None,
        ) {
            self.page = Some(Page::Raises(raises::Draft::new(&self.preview)));
            ui.ctx().request_discard("Choose preflop raise sizes");
            return None;
        }
        let x = area.left() + area.width() * 0.57;
        let left = area.with_max_x(x - gap / 2.);
        let right = area.with_min_x(x + gap / 2.);
        panel(ui, right);
        let r = right.shrink(20.);
        let rect_at = |y: f32, i: usize, n: usize| {
            let w = (r.width() + 7.) / n as f32;
            rect(r.left() + w * i as f32, r.top() + y, w - 7., 37.)
        };
        let at = |y| r.min + vec2(0., y);
        heading(ui, at(13.), "How many players?", 17., TEXT);
        for i in 0..8 {
            let n = i + 2;
            let selected = n == self.preview.game.stacks.len();
            if button(
                ui,
                rect_at(39. + 44. * (i / 4) as f32, i % 4, 4),
                &format!("{n} seats"),
                selected.then_some(MINT),
            ) && !selected
            {
                let g = &mut self.preview.game;
                let old = g.stacks.len();
                if n < old {
                    g.stacks.drain(..old - n);
                } else {
                    let same = g.stacks.iter().all(|&v| v == g.stacks[0]);
                    let add = if same {
                        g.stacks[0]
                    } else {
                        200.max(g.ante + 2)
                    };
                    g.stacks.splice(..0, std::iter::repeat_n(add, n - old));
                }
                g.button = if n == 2 { 0 } else { n - 3 };
                self.reset();
            }
        }
        heading(ui, at(154.), "Can players limp?", 17., TEXT);
        for (i, t) in ["Allow limps", "Raise or fold"].into_iter().enumerate() {
            let v = i == 0;
            let selected = v == self.preview.game.allow_limps;
            if button(ui, rect_at(178., i, 2), t, selected.then_some(BLUE)) && !selected {
                self.preview.game.allow_limps = v;
                self.reset();
            }
        }
        let expl = "A limp is a call before anyone raises. Raise or fold removes it when raising is possible.";
        paragraph(
            ui,
            Rect::from_min_size(at(227.), vec2(r.width(), 67.)),
            expl,
            MUTED,
        );
        heading(ui, at(302.), "Where to start", 17., TEXT);
        for (i, (t, k)) in [("First move", 0), ("Face an open", 1), ("Face a 4-bet", 3)]
            .into_iter()
            .enumerate()
        {
            if Spot::shortcut(&self.preview.game, k).is_some()
                && button(
                    ui,
                    rect_at(326., i, 3),
                    t,
                    (self.start == Some(k)).then_some(MINT),
                )
            {
                self.start = Some(k);
                self.reset();
            }
        }
        let g = &self.preview.game;
        let size = if g.stacks.iter().all(|&x| x == g.stacks[0]) {
            format!("{} bb each", super::amount(g.stacks[0]))
        } else {
            "Mixed stacks".into()
        };
        let note = format!(
            "{size}. Blinds 0.5 and 1 bb. Ante {} bb each. No rake. Changes use the starting point above.",
            super::amount(g.ante)
        );
        paragraph(ui, Rect::from_min_max(at(381.), r.max), &note, MUTED);
        readout(ui, r, "preflop settings", || {
            format!(
                "{} players. {}. {expl} {note}",
                self.preview.game.stacks.len(),
                if self.preview.game.allow_limps {
                    "Limps allowed"
                } else {
                    "Raise or fold"
                }
            )
        });
        felt::show(ui, left, &self.preview, self.preview.pos());
        None
    }
}
