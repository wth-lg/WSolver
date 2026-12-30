use super::*;
use wsolver::three::physical::lock::{Mix, Rule};

pub(super) struct Review {
    index: usize,
    remove: Vec<bool>,
    copied: bool,
    edited: Vec<Option<Rule>>,
    rates: Option<rates::Rates>,
}

impl Review {
    pub fn new(len: usize) -> Self {
        Self {
            index: 0,
            remove: vec![false; len],
            copied: false,
            edited: vec![None; len],
            rates: None,
        }
    }

    pub(super) fn newest(len: usize) -> Self {
        Self {
            index: len - 1,
            ..Self::new(len)
        }
    }
    pub fn apply(&mut self, rules: &mut Vec<Rule>) {
        for (rule, edit) in rules.iter_mut().zip(&mut self.edited) {
            if let Some(r) = edit.take() {
                *rule = r;
            }
        }
        let mut rows = self.remove.iter();
        rules.retain(|_| !rows.next().unwrap());
    }

    pub fn show(&mut self, ui: &mut Ui, r: Rect, gap: f32, locks: &[Rule]) -> Option<bool> {
        let left = r.with_max_x(r.left() + r.width() * 0.46);
        let main = r.with_min_x(left.right() + gap);
        panel(ui, left);
        panel(ui, main);
        let l = left.shrink(20.);
        let p = main.shrink(20.);
        let (x, y) = (l.left(), l.top());
        let title = format!("Lock {} of {}", self.index + 1, locks.len());
        heading(ui, pos2(x, y + 17.), &title, 21., TEXT);
        readout(
            ui,
            l.with_max_x(x + 189.).with_max_y(y + 34.),
            "lock position",
            || title.clone(),
        );
        if self.rates.is_none() && locks.len() > 1 {
            let last = self.index;
            if button(ui, rect(l.right() - 198., y, 94., 34.), "Previous", None) {
                self.index = (self.index + locks.len() - 1) % locks.len();
            }
            if button(ui, rect(l.right() - 94., y, 94., 34.), "Next", None) {
                self.index = (self.index + 1) % locks.len();
            }
            if last != self.index {
                self.copied = false;
                ui.ctx().request_discard("View another lock");
            }
        }
        let lock = self.edited[self.index]
            .as_ref()
            .unwrap_or(&locks[self.index]);
        preview::board(ui, rect(x, y + 54., l.width(), 102.), &lock.board);
        let seat = if (1..=3).contains(&lock.seat) {
            format!("Seat {}", lock.seat)
        } else {
            "Check seat".into()
        };
        heading(ui, pos2(x, y + 189.), &seat, 19., TEXT);
        let state = if self.remove[self.index] {
            "Will remove"
        } else if self.edited[self.index].is_some() {
            "Edited"
        } else {
            "Keep"
        };
        right(
            ui,
            pos2(l.right(), y + 189.),
            state,
            15.,
            if self.remove[self.index] { CORAL } else { MINT },
        );
        readout(ui, rect(x, y + 169., l.width(), 40.), "lock seat", || {
            format!("{seat}. {state}")
        });
        let line = if lock.line.is_empty() {
            "First to act".into()
        } else {
            lock.line
                .iter()
                .map(|s| match s.as_str() {
                    "fold" => "Fold".into(),
                    "check" => "Check".into(),
                    "call" => "Call".into(),
                    other => other
                        .strip_suffix("bb")
                        .map_or_else(|| s.clone(), |n| format!("To {n} bb")),
                })
                .collect::<Vec<_>>()
                .join("  →  ")
        };
        detail(
            ui,
            rect(x, y + 218., l.width(), 76.),
            "Earlier actions",
            &line,
        );
        let hands = if lock.hands.trim() == "all" {
            "All available hands"
        } else {
            &lock.hands
        };
        detail(
            ui,
            rect(x, y + 300., l.width(), l.height() - 353.),
            "Hands",
            hands,
        );
        if let Some(edit) = &mut self.rates {
            if let Some(done) = edit.show(ui, p, "Use rates") {
                if let rates::Finish::Use(shares) = done {
                    let mut next = lock.clone();
                    for (a, bp) in next.actions.iter_mut().zip(shares) {
                        a.fixed_bp = bp;
                    }
                    self.edited[self.index] = (next != locks[self.index]).then_some(next);
                    self.copied = false;
                }
                self.rates = None;
                ui.memory_mut(|m| m.request_focus(ui.make_persistent_id("Edit rates")));
                ui.ctx().request_discard("Review action rates");
            }
            return None;
        }
        if button(ui, rect(x, l.bottom() - 40., 128., 40.), "Copy lock", None)
            && let Ok(text) = serde_json::to_string_pretty(lock)
        {
            ui.ctx().copy_text(text);
            self.copied = true;
        }
        if self.copied {
            label(ui, pos2(x + 139., l.bottom() - 20.), "Copied", 14., MINT);
        }
        let remove = &mut self.remove[self.index];
        let toggle = if *remove {
            "Restore lock"
        } else {
            "Remove lock"
        };
        if button(
            ui,
            rect(l.right() - 141., l.bottom() - 40., 141., 40.),
            toggle,
            None,
        ) {
            *remove = !*remove;
            ui.memory_mut(|m| {
                m.request_focus(ui.make_persistent_id(if *remove {
                    "Restore lock"
                } else {
                    "Remove lock"
                }))
            });
            ui.ctx().request_discard("Stage lock change");
        }
        choices(ui, p.with_max_y(p.bottom() - 61.), lock);
        if !*remove
            && (2..=7).contains(&lock.actions.len())
            && button(
                ui,
                rect(p.right() - 118., p.top(), 118., 34.),
                "Edit rates",
                None,
            )
        {
            let names = (0..lock.actions.len())
                .map(|i| action_name(lock, i))
                .collect();
            self.rates = Some(rates::Rates::new(
                names,
                lock.actions.iter().map(|s| s.fixed_bp),
            ));
            ui.ctx().request_discard("Edit action rates");
        }
        let row = |left, w| rect(left, p.bottom() - 40., w, 40.);
        let count = self.remove.iter().filter(|&&x| x).count();
        if locks.len() > 1 {
            let clear = count < locks.len();
            if button(
                ui,
                row(p.left(), 120.),
                if clear { "Remove all" } else { "Restore all" },
                None,
            ) {
                self.remove.fill(clear);
                ui.ctx().request_discard("Stage all locks");
            }
        }
        let edited = self
            .edited
            .iter()
            .zip(&self.remove)
            .any(|(r, drop)| !drop && r.is_some());
        let changed = count > 0 || edited;
        let back = if !changed { "Done" } else { "Cancel" };
        if button(
            ui,
            row(p.right() - if !changed { 104. } else { 266. }, 104.),
            back,
            None,
        ) || ui.memory(|m| m.allows_interaction(ui.layer_id()))
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
        {
            return Some(false);
        }
        let apply = if edited {
            "Apply edits".to_owned()
        } else {
            format!("Remove {count}")
        };
        if changed
            && button(
                ui,
                row(p.right() - 150., 150.),
                &apply,
                Some(if count > 0 { CORAL } else { MINT }),
            )
        {
            return Some(true);
        }
        None
    }
}

fn detail(ui: &Ui, r: Rect, name: &str, text: &str) {
    label(ui, r.left_top() + vec2(0., 10.), name, 14., MUTED);
    let mut s = text
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(56)
        .collect::<String>();
    if s.len() < text.len() {
        s.push('…');
    }
    paragraph(ui, r.with_min_y(r.top() + 24.), s, TEXT);
    readout(ui, r, name, || format!("{name}. {text}"));
}

fn action_name(lock: &Rule, i: usize) -> String {
    let bet = if lock
        .actions
        .iter()
        .any(|s| s.action == "call" || s.action == "fold")
    {
        "Raise to"
    } else {
        "Bet"
    };
    match lock.actions[i].action.as_str() {
        "check" => "Check".into(),
        "fold" => "Fold".into(),
        "call" => "Call".into(),
        s if s.len() <= 18
            && s.strip_suffix("bb")
                .is_some_and(|n| n.chars().all(|c| c.is_ascii_digit() || c == '.')) =>
        {
            format!("{bet} {} bb", s.trim_end_matches("bb"))
        }
        _ => "Check action".into(),
    }
}

fn choices(ui: &Ui, r: Rect, lock: &Rule) {
    let (x, y) = (r.left(), r.top());
    heading(ui, pos2(x, y + 17.), "How each hand plays", 21., TEXT);
    let requested = lock
        .actions
        .iter()
        .take(8)
        .map(|s| s.fixed_bp)
        .collect::<Vec<_>>();
    let mix = match Mix::new(&requested) {
        Ok(m) => m,
        Err(e) => {
            let notice =
                format!("Check this lock. {e}. Remove it or correct the setup before solving.");
            let note = r.with_min_y(y + 58.);
            paragraph(ui, note, &notice, CORAL);
            readout(ui, note, "invalid lock", || notice.clone());
            return;
        }
    };
    let mut remaining = 10000u16;
    let step = ((r.height() - 120.) / lock.actions.len() as f32).min(62.);
    for (i, (share, bp)) in lock.actions.iter().zip(mix.shares()).enumerate() {
        let row = rect(x, y + 54. + i as f32 * step, r.width(), step - 6.);
        ui.painter().rect_filled(row, 8, WELL);
        let action = action_name(lock, i);
        let (value, color) = match bp {
            Some(v) => {
                remaining -= v;
                let origin = if share.fixed_bp.is_some() {
                    "Fixed"
                } else {
                    "Remainder"
                };
                (format!("{origin}   {}%", f64::from(v) / 100.), GOLD)
            }
            None => ("Solver chooses".into(), MINT),
        };
        let mid = row.center().y;
        heading(ui, pos2(x + 14., mid), &action, 15., TEXT);
        right(ui, pos2(r.right() - 14., mid), &value, 15., color);
        readout(ui, row, ("lock action", i), || format!("{action}. {value}"));
    }
    let info = if remaining == 0 {
        "All percentages are determined. The solver can still adjust other hands and decisions."
            .to_string()
    } else {
        format!(
            "The solver splits the remaining {}% among the open actions. It can use a different split for each selected hand.",
            f64::from(remaining) / 100.
        )
    };
    let bottom = r.with_min_y(y + 59. + lock.actions.len() as f32 * step);
    paragraph(ui, bottom, &info, MUTED);
    readout(ui, bottom, "remaining", || info.clone());
}
