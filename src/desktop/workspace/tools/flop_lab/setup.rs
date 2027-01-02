use super::*;
use chop_solver::cards::card_name;
use wsolver::table::{
    Action,
    streets::{Level, Size},
};

#[derive(Default)]
pub(super) struct View {
    wagers: Option<wagers::Editor>,
    turns: Option<turns::Selection>,
    cards: Option<cards::Selection>,
    pub(super) revised: Option<felt::Snapshot>,
    saving: Option<local::Save>,
    receipt: Option<Result<usize, String>>,
}
fn history(d: &FlopStudy) -> String {
    let pre = &d.source.preflop;
    let mut parts: Vec<String> = Vec::new();
    let mut folds = 0;
    let bb = f64::from(pre.game.big_blind);
    for &a in pre.line.iter().chain([&d.source.close]) {
        if a == Action::Fold {
            folds += 1;
            continue;
        }
        if folds > 0 {
            parts.push(if folds == 1 {
                "Fold".into()
            } else {
                format!("{folds} folds")
            });
            folds = 0;
        }
        parts.push(match a {
            Action::Call => "Call".into(),
            Action::Check => "Check".into(),
            Action::RaiseTo(v) => format!("To {} bb", f64::from(v) / bb),
            Action::Fold => unreachable!(),
        });
    }
    if folds > 0 {
        parts.push(format!("{folds} folded"));
    }
    parts.join("   ›   ")
}

pub(super) fn size_list(level: &Level) -> String {
    level
        .common
        .iter()
        .map(|s| match s {
            Size::Pot(p) => format!("{}%", f64::from(*p) / 100.),
            Size::AllIn => "All-in".into(),
            Size::Times(x) => format!("{}×", f64::from(*x) / 100.),
            Size::To(x) => format!("To {x}"),
        })
        .collect::<Vec<_>>()
        .join("  •  ")
}
pub(super) fn bets(levels: &[Level]) -> String {
    if let [bet, raise] = levels {
        return format!(
            "{} + {}",
            bets(std::slice::from_ref(bet)),
            if raise.common.len() == 1 {
                "raise"
            } else {
                "2 raises"
            }
        );
    }
    let [level] = levels else {
        return if levels.is_empty() {
            "Check through"
        } else {
            "Bets and raises"
        }
        .into();
    };
    if !level.overrides.is_empty() {
        return "By player".into();
    }
    match level.common.as_slice() {
        [Size::Pot(v)] => format!("{}%", f64::from(*v) / 100.),
        [Size::AllIn] => "All-in".into(),
        bets => format!("{} sizes", bets.len()),
    }
}
pub(super) fn turns(d: &FlopStudy) -> String {
    match d.turns.len() {
        0 => "All 49 turns".into(),
        1..=5 => d
            .turns
            .iter()
            .copied()
            .map(card_name)
            .collect::<Vec<_>>()
            .join("  ·  "),
        n => format!("{n} turn cards"),
    }
}
impl View {
    pub(super) fn show(
        &mut self,
        ui: &mut Ui,
        head: Rect,
        area: Rect,
        snap: &felt::Snapshot,
    ) -> bool {
        if let Some(save) = &mut self.saving {
            if save.show(ui, head, area) {
                self.saving = None;
                ui.ctx().request_discard("Finish saving");
            }
            return false;
        }
        let d = &snap.setup;
        if let Some(wagers) = &mut self.wagers {
            if let Some(apply) = wagers.show(ui, head, area) {
                let wagers = self.wagers.take().unwrap();
                ui.ctx().request_discard("Review bets");
                if apply {
                    match wagers.apply(d.clone()) {
                        Ok(s) => {
                            self.revised = Some(s);
                            return true;
                        }
                        Err(e) => self.receipt = Some(Err(e)),
                    }
                }
            }
            return false;
        }
        if let Some(turns) = &mut self.turns {
            if let Some(apply) = turns.show(ui, head, area, d) {
                let turns = self.turns.take().unwrap();
                ui.ctx().request_discard("Review allowed turns");
                if apply {
                    match turns.apply(d.clone()) {
                        Ok(s) => {
                            self.revised = Some(s);
                            return true;
                        }
                        Err(e) => self.receipt = Some(Err(e)),
                    }
                }
            }
            return false;
        }
        if let Some(cards) = &mut self.cards {
            if let Some(apply) = cards.show(ui, head, area, &d.turns) {
                let cards = self.cards.take().unwrap();
                ui.ctx().request_discard("Review flop cards");
                if apply {
                    match cards.apply(d.clone()) {
                        Ok(s) => {
                            self.revised = Some(s);
                            return true;
                        }
                        Err(e) => self.receipt = Some(Err(e)),
                    }
                }
            }
            return false;
        }
        heading(ui, head.left_center(), "Flop setup", 22., TEXT);
        if button(
            ui,
            rect(head.right() - 597., head.top(), 140., head.height()),
            "Bet sizes",
            None,
        ) || key(ui, Key::B)
        {
            self.wagers = Some(wagers::Editor::new(d));
            ui.ctx().request_discard("Edit the three bet sizes");
        }
        if button(
            ui,
            rect(head.right() - 449., head.top(), 140., head.height()),
            "Turn cards",
            None,
        ) || key(ui, Key::T)
        {
            self.turns = Some(turns::Selection::new(d));
            ui.ctx().request_discard("Choose the possible turns");
        }
        if button(
            ui,
            rect(head.right() - 301., head.top(), 140., head.height()),
            "Edit cards",
            None,
        ) || key(ui, Key::E)
        {
            self.cards = Some(cards::Selection::from_study(d));
            ui.ctx().request_discard("Change board and example");
        }
        if button(
            ui,
            head.with_min_x(head.right() - 153.),
            "Back to flop",
            None,
        ) || key(ui, Key::Escape)
        {
            return true;
        }
        let (a, summary) = describe(ui, area, snap);
        let row = |y: f32, h: f32| rect(a.left(), a.top() + y, a.width(), h);
        let msg = match &self.receipt {
            None => "Save a named setup here or copy it as text. Both keep the inputs. Reopening needs a new solve.".to_owned(),
            Some(Ok(n)) => format!("Copied {n} bytes of setup text. It includes the earlier betting line and the example hand."),
            Some(Err(e)) => e.clone(),
        };
        paragraph(
            ui,
            row(325., 87.),
            &msg,
            if matches!(self.receipt, Some(Err(_))) {
                CORAL
            } else {
                MUTED
            },
        );
        readout(ui, a, "flop recipe", || format!("{summary} {msg}"));
        let foot = a.with_min_y(a.bottom() - 42.);
        if button(ui, foot.with_max_x(a.center().x - 5.), "Save setup", None) || key(ui, Key::S) {
            self.saving = Some(local::Save::new(d.to_json()));
            ui.ctx().request_discard("Name this flop");
        }
        if button(
            ui,
            foot.with_min_x(a.center().x + 5.),
            "Copy setup",
            Some(MINT),
        ) || key(ui, Key::F)
        {
            self.receipt = Some(d.to_json().map(|t| {
                let bytes = t.len();
                ui.ctx().copy_text(t);
                bytes
            }));
            ui.ctx().request_repaint();
        }
        false
    }
}

pub(super) fn describe(ui: &Ui, area: Rect, snap: &felt::Snapshot) -> (Rect, String) {
    let d = &snap.setup;
    let x = area.center().x;
    felt::table(ui, area.with_max_x(x - 6.), snap.view(d.source.example));
    let side = area.with_min_x(x + 6.);
    panel(ui, side);
    let a = side.shrink(20.);
    let row = |y: f32, h: f32| rect(a.left(), a.top() + y, a.width(), h);
    let n = d.source.preflop.game.stacks.len();
    let title = format!("{n} dealt in    ·    Two players left");
    let line = history(d);
    heading(ui, row(0., 26.).left_center(), &title, 20., TEXT);
    let mut visible = line.chars().take(76).collect::<String>();
    if visible.len() < line.len() {
        visible.push('…');
    }
    paragraph(ui, row(42., 65.), &visible, MUTED);
    let bets = [&d.source.rounds[0].levels, &d.turn, &d.river]
        .map(|r| bets(r))
        .join("   /   ");
    let method = method::name(d.options(1).unwrap().method);
    let goal = d
        .goal_bp
        .map_or_else(|| "No early stop".into(), stop::display);
    let rows = [
        ("Flop / turn / river", bets),
        ("Possible turns", turns(d)),
        ("Training", format!("{method}   ·   {} rounds", d.rounds)),
        ("Gap goal", goal),
        ("Workers", resources::workers(d)),
        (
            "Memory",
            format!("{}   ·   {} MiB", resources::precision(d), d.memory_mib),
        ),
    ];
    for (i, (key, value)) in rows.iter().enumerate() {
        let r = row(112. + i as f32 * 32., 28.);
        label(ui, r.left_center(), *key, 15., MUTED);
        crate::desktop::paint::right(ui, r.right_center(), value, 15., TEXT);
    }

    let r = rows
        .iter()
        .map(|(k, v)| format!("{k} {v}"))
        .collect::<Vec<_>>()
        .join(". ");
    (a, format!("{title}. {line}. {r}"))
}

pub(super) fn turn_faces(ui: &Ui, row: Rect, turns: &[u8]) {
    let width = (row.height() * 0.73).min(43.);
    for (i, &c) in turns.iter().enumerate() {
        card(
            ui,
            rect(
                row.left() + i as f32 * (width + 8.),
                row.top(),
                width,
                row.height(),
            ),
            c,
        )
    }
}
