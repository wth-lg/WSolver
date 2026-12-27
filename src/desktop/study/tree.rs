//! Preview the starting street by decision index. Only Open changes the session.
mod ranges;

use super::*;
use wsolver::{Stop, navigation::Next};

pub(super) struct Browser {
    selected: usize,
    reveal: bool,
    ranges: Option<ranges::Preview>,
}

impl Session {
    pub(super) fn browse_tree(&mut self, ui: &Ui, r: Rect, reporting: bool) -> Option<usize> {
        if !reporting
            && button(
                ui,
                rect(r.right() - 66., r.top() + 31., 66., 28.),
                "Tree",
                None,
            )
        {
            self.tree = Some(Browser {
                selected: self.node,
                reveal: true,
                ranges: None,
            });
        }
        let browser = self.tree.as_mut()?;
        let modal = Modal::new(Id::unique("study tree"))
            .frame(Frame::new().fill(PANEL).inner_margin(20).corner_radius(16))
            .backdrop_color(Color32::from_black_alpha(194))
            .show(ui.ctx(), |ui| browser.show(ui, &self.study, self.node));
        let close = modal.should_close();
        if close && browser.ranges.take().is_some() {
            browser.reveal = true;
            ui.ctx().request_discard("Back to betting tree");
            return None;
        }
        if modal.inner || close {
            let index = browser.selected;
            self.tree = None;
            ui.ctx().request_discard("Close betting tree");
            return (!close && index != self.node).then_some(index);
        }
        None
    }
}

fn percent(p: f64) -> String {
    if p > 0. && p < 0.0001 {
        "<0.01%".into()
    } else if p > 0.9999 && p < 1. {
        ">99.99%".into()
    } else {
        format!("{:.2}%", p * 100.)
    }
}

fn seat(study: &Study, i: usize) -> &'static str {
    ["OOP", "IP"][study.solved.tree().decisions()[i].player]
}

fn parent(node: &Decision) -> usize {
    node.path.iter().rev().nth(1).map_or(0, |step| step.0)
}

fn line_label(ui: &Ui, p: Pos2, width: f32, node: &Decision, street: &str) {
    let mut line = format!("{street} start");
    for (_, step) in &node.path {
        line.push_str("   ›   ");
        line.push_str(step);
    }
    ui.painter().text(
        p,
        Align2::LEFT_CENTER,
        &line,
        fit(ui, &line, 15., width),
        MUTED,
    );
}

impl Browser {
    fn select(&mut self, index: usize) {
        self.selected = index;
        self.reveal = true;
    }

    fn show(&mut self, ui: &mut Ui, study: &Study, current: usize) -> bool {
        let size = (ui.ctx().content_rect().size() - Vec2::splat(76.)).min(vec2(1140., 734.));
        let (_, r) = ui.allocate_space(size);
        let p = r.min;
        let street = ["Flop", "Turn", "River"][study.board.len() - 3];
        let count = study.decisions.len();
        let (title, close) = if self.ranges.is_some() {
            ("Range weights", "Back to Tree")
        } else {
            ("Betting tree", "Close")
        };
        heading(ui, p + vec2(0., 13.), title, 24., TEXT);
        label(
            ui,
            p + vec2(0., 43.),
            format!("{street}   ·   {count} decisions"),
            15.,
            MUTED,
        );
        for (i, &c) in study.board.iter().enumerate() {
            card(ui, rect(p.x + 210. + i as f32 * 39., p.y, 34., 50.), c);
        }
        let met = study.stopped == Stop::Target
            && study.gap <= study.solved.tree().spot().target_exploitability.into();
        let (status, ink) = if met {
            ("Target met", MINT)
        } else {
            ("Provisional · Target missed", GOLD)
        };
        right(ui, r.right_top() + vec2(-130., 24.), status, 15., ink);
        if !study.solved.tree().spot().locks.is_empty() {
            right(
                ui,
                r.right_top() + vec2(-130., 46.),
                "With locks",
                14.,
                GOLD,
            );
        }
        if button(ui, rect(r.right() - 110., p.y + 5., 110., 37.), close, None) {
            ui.close();
        }
        if let Some(preview) = &mut self.ranges {
            preview.show(ui, r, &study.decisions[self.selected], street);
            return false;
        }
        let key = |k| ui.input_mut(|i| i.consume_key(Modifiers::NONE, k));
        if button(
            ui,
            rect(p.x + 421., p.y + 5., 134., 37.),
            "Copy ranges",
            None,
        ) || key(Key::R)
        {
            self.ranges = Some(ranges::Preview::new(study, self.selected, met));
            let back = ui.make_persistent_id("Back to Tree");
            ui.memory_mut(|m| m.request_focus(back));
            ui.ctx().request_discard("Preview range weights");
            return false;
        }

        let body = r.with_min_y(p.y + 74.).with_max_y(r.bottom() - 79.);
        let left = body.with_max_x(body.left() + body.width() * 0.44);
        let detail = body.with_min_x(left.right() + 20.);
        if button(
            ui,
            rect(left.left(), left.top(), 118., 33.),
            "Street start",
            None,
        ) || key(Key::S)
            || key(Key::Home)
        {
            self.select(0);
        }
        if button(
            ui,
            rect(left.left() + 127., left.top(), 104., 33.),
            "Current",
            None,
        ) || key(Key::C)
        {
            self.select(current);
        }
        let rows = study.solved.tree().decisions();
        let i = self.selected;
        if key(Key::ArrowDown) {
            self.select((i + 1).min(count - 1));
        } else if key(Key::ArrowUp) {
            self.select(i.saturating_sub(1));
        } else if key(Key::ArrowLeft) {
            self.select(parent(&study.decisions[i]));
        } else if key(Key::ArrowRight) {
            let child = rows[i].choices.iter().find_map(|c| match c.next {
                Next::Decision(j) => Some(j),
                _ => None,
            });
            self.select(child.unwrap_or(i));
        }

        right(ui, left.right_top() + vec2(-26., 16.), "Reach", 14., MUTED);
        let focus_open = self.reveal;
        self.outline(ui, left.with_min_y(left.top() + 45.), study, current);
        self.detail(ui, detail, study, street, met);

        let y = r.bottom() - 43.;
        label(
            ui,
            pos2(p.x, y - 15.),
            "Reach is the chance of getting here from the street start. Action % shows how often a move is played here.",
            15.,
            TEXT,
        );
        label(
            ui,
            pos2(p.x, y + 14.),
            "Up / Down browse   ·   Left / Right parent or first branch   ·   S start   ·   C current   ·   R ranges   ·   Enter open",
            14.,
            MUTED,
        );
        let open = rect(r.right() - 175., y - 21., 175., 42.);
        let pressed = if study.decisions[self.selected].hands.is_empty() {
            right(ui, open.right_center(), "Cannot open", 15., MUTED);
            false
        } else {
            button(ui, open, "Open in Study", Some(MINT))
        };
        // Focus after painting so the Enter that opened Tree cannot also open a decision.
        if focus_open {
            let id = ui.make_persistent_id("Open in Study");
            ui.memory_mut(|m| {
                m.move_focus(FocusDirection::None);
                m.request_focus(id);
            });
        }
        pressed
    }

    fn outline(&mut self, ui: &mut Ui, r: Rect, study: &Study, current: usize) {
        let step = r.height() / (r.height() / 58.).floor().max(1.);
        let mut list = ui.new_child(UiBuilder::new().max_rect(r));
        list.shrink_clip_rect(r);
        ScrollArea::vertical().show(&mut list, |ui| {
            let (_, area) =
                ui.allocate_space(vec2(r.width() - 14., step * study.decisions.len() as f32));
            let branch = |i: usize| {
                let depth = study.decisions[i].path.len() as f32;
                rect(
                    area.left() + depth * 22.,
                    area.top() + i as f32 * step,
                    area.width() - depth * 22.,
                    step - 6.,
                )
            };
            // Decision indices are in depth-first order. A connector can cross
            // the visible region even when its endpoints are both off screen.
            for (i, node) in study.decisions.iter().enumerate() {
                let row = branch(i);
                let selected = i == self.selected;
                if selected && self.reveal {
                    ui.scroll_to_rect(row, None);
                    self.reveal = false;
                }
                if i > 0 {
                    let bend = row.left_center() - vec2(12., 0.);
                    let start = pos2(bend.x, branch(parent(node)).bottom());
                    let stroke = Stroke::new(1.5, if selected { MINT } else { rgb(71, 87, 109) });
                    ui.painter().line_segment([start, bend], stroke);
                    ui.painter().line_segment([bend, row.left_center()], stroke);
                }
                if !ui.is_rect_visible(row) {
                    continue;
                }
                let title = node.path.last().map_or("First to act", |(_, s)| s.as_str());
                let actor = seat(study, i);
                let amount = display_chips(node.pot);
                let reach = if node.line_probability == 0. {
                    "Unreached".into()
                } else {
                    percent(node.line_probability)
                };
                let resp = hit(ui, row, ("tree row", i));
                resp.widget_info(|| {
                    WidgetInfo::selected(
                        Role::Button,
                        true,
                        selected,
                        format!("{title}, {actor} to act, {amount} bb, {reach} reach"),
                    )
                });
                ui.painter()
                    .rect_filled(row, 8, if selected { rgb(25, 60, 64) } else { WELL });
                if selected || resp.hovered() || resp.has_focus() {
                    outline(ui, row, 8, if selected { MINT } else { MUTED });
                }
                let at = row.left_center() + vec2(13., -11.);
                heading(ui, at, title, 15., if selected { MINT } else { TEXT });
                label(
                    ui,
                    at + vec2(0., 22.),
                    format!("{actor} to act   ·   Pot {amount} bb"),
                    14.,
                    MUTED,
                );
                right(ui, pos2(row.right() - 12., at.y), reach, 14., TEXT);
                if i == current {
                    right(
                        ui,
                        pos2(row.right() - 12., at.y + 22.),
                        "In Study",
                        13.,
                        GOLD,
                    );
                }
                if resp.clicked() {
                    self.select(i);
                }
            }
        });
    }

    fn detail(&mut self, ui: &Ui, r: Rect, study: &Study, street: &str, met: bool) {
        let tree = study.solved.tree();
        let selected = self.selected;
        let node = &study.decisions[selected];
        let native = &tree.decisions()[selected];
        let p = r.min;
        heading(
            ui,
            p + vec2(0., 16.),
            format!("{} ({}) to act", node.position, seat(study, selected)),
            20.,
            TEXT,
        );
        right(
            ui,
            r.right_top() + vec2(0., 16.),
            format!("Reach   {}", percent(node.line_probability)),
            16.,
            MINT,
        );
        line_label(ui, p + vec2(0., 48.), r.width(), node, street);
        label(ui, p + vec2(0., 76.), node.amounts(), 15., TEXT);
        let next = if street == "Flop" { "turn" } else { "river" };
        let height = ((r.height() - 143.) / native.choices.len() as f32).min(78.);
        for choice in &native.choices {
            let row = rect(
                p.x,
                p.y + 102. + choice.column as f32 * height,
                r.width(),
                height - 7.,
            );
            if let Some(child) = action_row(ui, row, study, selected, choice, next) {
                self.select(child);
            }
        }
        let note = if node.line_probability == 0. {
            "No deals reach this line. There is no strategy to show.".into()
        } else if node.missing_ev > 0. {
            "Missing action values. The full mix is unavailable.".into()
        } else if tree.spot().locks.iter().any(|l| l.line == native.line) {
            "The mix includes locked hands at this decision.".into()
        } else if let Some(c) = native
            .choices
            .iter()
            .find(|c| matches!(c.next, Next::Deal { .. }))
        {
            if node.mix.get(c.column) == Some(&0.) {
                format!("No deals follow this action to the {next}.")
            } else if met {
                format!("Open this decision, then choose Deal {next} in Study.")
            } else {
                "Dealing the next card requires meeting the target.".into()
            }
        } else if native
            .choices
            .iter()
            .all(|c| !matches!(c.next, Next::Decision(_)))
        {
            "These choices end the hand.".into()
        } else {
            "Choose a branch to preview the next decision.".into()
        };
        label(
            ui,
            pos2(p.x, p.y + 119. + height * native.choices.len() as f32),
            note,
            14.,
            MUTED,
        );
    }
}

fn action_row(
    ui: &Ui,
    row: Rect,
    study: &Study,
    selected: usize,
    choice: &wsolver::navigation::Choice,
    next: &str,
) -> Option<usize> {
    let i = choice.column;
    let node = &study.decisions[selected];
    let native = &study.solved.tree().decisions()[selected];
    let (name, color) = path::action_label(node, i);
    let result = match choice.next {
        Next::Decision(j) => {
            if study.decisions[j].line_probability == 0. {
                "Unreached".into()
            } else if study.decisions[j].hands.is_empty() {
                "No action EVs".into()
            } else {
                format!("{} to act", seat(study, j))
            }
        }
        Next::Fold => format!("{} wins", ["IP", "OOP"][native.player]),
        Next::Showdown => format!(
            "Showdown  ·  {} bb",
            display_chips(node.pot + node.actions[i].amount)
        ),
        Next::Deal { pot, .. } => format!("Deal {next}  ·  {} bb", display_chips(pot)),
    };
    let frequency = node.mix.get(i).copied();
    let value = frequency.map_or_else(|| "—".into(), percent);
    ui.painter().rect_filled(row, 8, WELL);
    let mut jump = None;
    if let Next::Decision(j) = choice.next {
        let response = hit(ui, row, ("tree action", selected, i));
        response.widget_info(|| {
            WidgetInfo::labeled(Role::Button, true, format!("{name}, {value}, {result}"))
        });
        outline(
            ui,
            row,
            8,
            if response.hovered() || response.has_focus() {
                color
            } else {
                LINE
            },
        );
        label(ui, row.right_center() - vec2(19., 1.), "›", 21., color);
        if response.clicked() {
            jump = Some(j);
        }
    }
    let y = row.center().y - 4.;
    let mid = row.left() + row.width() * 0.46;
    ui.painter().text(
        pos2(row.left() + 12., y),
        Align2::LEFT_CENTER,
        &name,
        fit(ui, &name, 15., mid - row.left() - 65.),
        color,
    );
    right(ui, pos2(mid + 27., y), value, 15., TEXT);
    ui.painter().text(
        pos2(row.right() - 32., y),
        Align2::RIGHT_CENTER,
        &result,
        fit(ui, &result, 14., row.right() - mid - 70.),
        MUTED,
    );
    if let Some(p) = frequency {
        let track = rect(row.left() + 12., row.bottom() - 12., row.width() - 24., 4.);
        ui.painter().rect_filled(track, 2, LINE);
        if p > 0. {
            ui.painter().rect_filled(
                track.with_max_x(track.left() + track.width() * p as f32),
                2,
                color,
            );
        }
    }

    jump
}
