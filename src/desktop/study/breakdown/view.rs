use super::*;
use chop_solver::cards::card_name;
use wsolver::Stop;

fn percent(p: f64) -> String {
    if p > 0. && p < 0.0001 {
        "<0.01%".into()
    } else if p > 0.9999 && p < 1. - 1e-12 {
        ">99.99%".into()
    } else {
        format!("{:.2}%", 100. * p)
    }
}

fn bar<T: Copy + Into<f64>>(ui: &Ui, r: Rect, node: &Decision, mix: &[T]) {
    let mut x = r.left();
    for (i, &p) in mix.iter().enumerate() {
        let end = (x + r.width() * p.into() as f32).min(r.right());
        if end > x {
            ui.painter()
                .with_clip_rect(r.with_min_x(x).with_max_x(end))
                .rect_filled(r, 4, action(&node.actions[i], i).1);
        }
        x = end;
    }
}

pub(super) fn shortcut(ui: &Ui, r: Rect, node: &Decision, hand: &Hand) -> bool {
    if r.height() < 108. || node.missing_ev > 0. {
        return false;
    }
    let p = r.min + vec2(0., 14.);
    heading(ui, p, "Compare mixes", 15., TEXT);
    let open = button(
        ui,
        rect(r.right() - 116., r.top(), 116., 29.),
        "Grid classes",
        None,
    );
    label(ui, p + vec2(0., 37.), "This hand", 14., MUTED);
    label(
        ui,
        p + vec2(0., 67.),
        format!("{} class", class(hand.cell())),
        14.,
        MUTED,
    );
    let track = rect(p.x + 86., p.y + 30., r.width() - 86., 14.);
    bar(ui, track, node, &hand.frequency);
    bar(
        ui,
        track.translate(vec2(0., 30.)),
        node,
        &node.cells[hand.cell()].mix,
    );
    open
}

fn combos(count: usize) -> String {
    if count == 1 {
        "1 combo".into()
    } else {
        format!("{count} combos")
    }
}

fn header(ui: &Ui, p: Pos2, study: &Study, node: &Decision) {
    heading(ui, p + vec2(0., 13.), "Hand groups", 23., TEXT);
    let start = ["Flop start", "Turn start", "River start"][study.board.len() - 3];
    let last = node.path.last().map_or(start, |(_, s)| s.as_str());
    let title = format!("{}   ·   {last}", node.position);
    ui.painter().text(
        p + vec2(0., 42.),
        Align2::LEFT_CENTER,
        &title,
        fit(ui, &title, 15., 310.),
        MUTED,
    );
    for (i, &c) in study.board.iter().enumerate() {
        card(
            ui,
            Rect::from_min_size(p + vec2(323. + i as f32 * 41., 0.), vec2(35., 50.)),
            c,
        );
    }
    let met = study.stopped == Stop::Target
        && study.gap <= study.solved.tree().spot().target_exploitability.into();
    let (status, color) = if met {
        ("Target met", MINT)
    } else {
        ("Provisional · Target missed", GOLD)
    };
    heading(ui, p + vec2(547., 13.), status, 15., color);
    let (line, ink) = if node.missing_ev > 0. {
        (
            format!("Partial · {} of deals lack EVs", percent(node.missing_ev)),
            GOLD,
        )
    } else {
        (format!("{} in play", combos(node.hands.len())), MUTED)
    };
    label(ui, p + vec2(547., 41.), line, 14., ink);
}

impl Breakdown {
    pub(super) fn show(&mut self, ui: &mut Ui, session: &mut Session) -> bool {
        let (_, r) = ui.allocate_space(vec2(918., 572.));
        let p = r.min;
        let area = |x, y, w, h| Rect::from_min_size(p + vec2(x, y), vec2(w, h));
        let node = session.current();
        header(ui, p, &session.study, node);
        if button(ui, area(824., 5., 94., 38.), "Close", None) {
            return true;
        }
        let mut x = 0.;
        for i in 0..self.sections.len() {
            let name = self.sections[i].title;
            let width = if name == "Draws" { 77. } else { 114. };
            if button(
                ui,
                area(x, 68., width, 34.),
                name,
                (self.section == i).then_some(MINT),
            ) && self.section != i
            {
                let hand = self
                    .groups()
                    .get(self.group)
                    .map_or(session.selected, |g| g.indices[self.hand]);
                self.section = i;
                self.focus(hand);
            }
            x += width + 7.;
        }
        right(
            ui,
            p + vec2(918., 85.),
            self.sections[self.section].hint,
            14.,
            MUTED,
        );
        if self.groups().is_empty() {
            label(
                ui,
                p + vec2(0., 155.),
                "No matching hands with EVs here. Try Made hands.",
                17.,
                MUTED,
            );
            return false;
        }

        let reveal = std::mem::take(&mut self.reveal);
        let groups = &self.sections[self.section].groups;
        let prior = self.group;
        let list = area(0., 120., 491., 262.);
        select(
            ui,
            list,
            node,
            Rows::Groups(groups),
            &mut self.group,
            reveal,
        );
        let group = &groups[self.group];
        if self.group != prior {
            let previous = groups[prior].indices[self.hand];
            self.hand = group
                .indices
                .iter()
                .position(|&id| id == previous)
                .unwrap_or(0);
        }
        let hands = area(512., 120., 406., 262.);
        select(
            ui,
            hands,
            node,
            Rows::Hands(&group.indices),
            &mut self.hand,
            reveal || self.group != prior,
        );
        let index = group.indices[self.hand];
        let hand = &node.hands[index];
        summary(ui, area(0., 396., 918., 116.), node, group, hand);
        label(
            ui,
            p + vec2(0., 528.),
            "Deal share is how often you hold these cards here, after actions and card removal.",
            14.,
            MUTED,
        );
        label(
            ui,
            p + vec2(0., 548.),
            "EV is the mix’s average net payoff in bb from the start of this street.",
            14.,
            MUTED,
        );
        label(
            ui,
            p + vec2(0., 568.),
            "Up and down change groups. Left and right change hands.",
            13.,
            MUTED,
        );
        if button(ui, area(642., 526., 146., 40.), "Show in Study", Some(MINT)) {
            session.selected = index;
            return true;
        }
        // Use Study's existing on-demand explanation for the highlighted combo.
        let old = std::mem::replace(&mut session.selected, index);
        session.explain(ui, area(796., 526., 122., 40.));
        if session.explanation.is_some() {
            return true;
        }
        session.selected = old;
        false
    }
}

enum Rows<'a> {
    Groups(&'a [Group]),
    Hands(&'a [usize]),
}

fn select(
    ui: &mut Ui,
    r: Rect,
    node: &Decision,
    rows: Rows<'_>,
    selected: &mut usize,
    reveal: bool,
) {
    let (title, length, name_width, prev, next) = match rows {
        Rows::Groups(groups) => ("Group", groups.len(), 150., Key::ArrowUp, Key::ArrowDown),
        Rows::Hands(ids) => ("Hand", ids.len(), 75., Key::ArrowLeft, Key::ArrowRight),
    };
    let x = r.left() + 9.;
    let y = r.top() + 9.;
    label(ui, pos2(x, y), title, 13., MUTED);
    if let Rows::Groups(_) = rows {
        right(
            ui,
            pos2(x + name_width - 16., y),
            format!("{} of {length}", *selected + 1),
            13.,
            MUTED,
        );
    }
    right(ui, pos2(x + name_width + 68., y), "Deal share", 13., MUTED);
    label(ui, pos2(x + name_width + 86., y), "Action mix", 13., MUTED);
    right(ui, pos2(r.right() - 20., y), "EV (bb)", 13., MUTED);

    let old = *selected;
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, prev)) {
        *selected = selected.saturating_sub(1);
    }
    if ui.input_mut(|i| i.consume_key(Modifiers::NONE, next)) {
        *selected = (*selected + 1).min(length - 1);
    }
    let list = r.with_min_y(r.top() + 26.);
    let mut child = ui.new_child(UiBuilder::new().id_salt(title).max_rect(list));
    child.shrink_clip_rect(list);
    let mut scroll = ScrollArea::vertical();
    if reveal || old != *selected {
        scroll = scroll.vertical_scroll_offset(
            selected.saturating_sub(2) as f32 * (36. + ui.spacing().item_spacing.y),
        );
    }
    scroll.show_rows(&mut child, 36., length, |ui, range| {
        for i in range {
            let (_, tile) = ui.allocate_space(vec2(list.width() - 12., 36.));
            let hit = hit(ui, tile, ("group row", i));
            if hit.clicked() {
                *selected = i;
            }
            if hit.gained_focus() && !ui.clip_rect().contains_rect(tile) {
                hit.scroll_to_me_animation(Some(Align::Center), style::ScrollAnimation::none());
            }
            let active = *selected == i;
            hit.widget_info(|| {
                let name = match rows {
                    Rows::Groups(groups) => groups[i].name.clone(),
                    Rows::Hands(ids) => node.hands[ids[i]].cards.map(card_name).concat(),
                };
                WidgetInfo::selected(Role::Button, true, active, name)
            });
            ui.painter()
                .rect_filled(tile, 7, if active { rgb(26, 65, 68) } else { WELL });
            if active || hit.has_focus() || hit.hovered() {
                outline(ui, tile, 7, if active { MINT } else { MUTED });
            }
            let mid = tile.center().y;
            let track = rect(
                x + name_width + 86.,
                mid - 7.,
                tile.right() - x - name_width - 177.,
                14.,
            );
            let (share, ev) = match rows {
                Rows::Groups(groups) => {
                    let g = &groups[i];
                    heading(ui, pos2(x, mid), &g.name, 14., TEXT);
                    bar(ui, track, node, &g.mix);
                    (g.share, g.ev)
                }
                Rows::Hands(ids) => {
                    let h = &node.hands[ids[i]];
                    combo(ui, rect(x, mid - 14., 58., 28.), h.cards);
                    bar(ui, track, node, &h.frequency);
                    (h.deal_share, mix_ev(h))
                }
            };
            right(
                ui,
                pos2(x + name_width + 68., mid),
                percent(share),
                14.,
                TEXT,
            );
            hit.on_hover_ui(|ui| {
                for (j, a) in node.actions.iter().enumerate() {
                    let (name, color) = action(a, j);
                    let f = match rows {
                        Rows::Groups(groups) => groups[i].mix[j],
                        Rows::Hands(ids) => f64::from(node.hands[ids[i]].frequency[j]),
                    };
                    ui.colored_label(color, format!("{name}   {}", percent(f)));
                }
            });
            let value = ev_text(ev);
            ui.painter().text(
                pos2(tile.right() - 8., mid),
                Align2::RIGHT_CENTER,
                &value,
                fit(ui, &value, 14., 74.),
                TEXT,
            );
        }
    });
}

fn summary(ui: &Ui, r: Rect, node: &Decision, group: &Group, hand: &Hand) {
    ui.painter().rect_filled(r, 10, WELL);
    let p = r.min + vec2(15., 21.);
    label(ui, p, combos(group.indices.len()), 14., MUTED);
    heading(ui, p + vec2(0., 36.), &group.name, 15., TEXT);
    heading(
        ui,
        p + vec2(0., 73.),
        hand.cards.map(card_name).concat(),
        15.,
        TEXT,
    );
    let width = (r.width() - 180.) / node.actions.len() as f32;
    for (i, a) in node.actions.iter().enumerate() {
        let (name, color) = action(a, i);
        let x = p.x + 162. + i as f32 * width;
        ui.painter().text(
            pos2(x, p.y),
            Align2::LEFT_CENTER,
            &name,
            fit(ui, &name, 15., width - 13.),
            color,
        );
        for (j, f) in [group.mix[i], f64::from(hand.frequency[i])]
            .into_iter()
            .enumerate()
        {
            let y = p.y + 36. + j as f32 * 37.;
            let track = rect(x, y - 4., width - 84., 8.);
            ui.painter().rect_filled(track, 3, LINE);
            ui.painter()
                .rect_filled(track.with_max_x(x + track.width() * f as f32), 3, color);
            right(ui, pos2(x + width - 13., y), percent(f), 14., TEXT);
        }
    }
}
