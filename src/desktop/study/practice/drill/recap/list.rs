use super::*;

const PAGE: usize = 5;

impl Browse {
    pub(super) fn show(&mut self, ui: &Ui, r: Rect, study: &Study, picks: &[Pick]) {
        let left = r.with_max_x(r.left() + 500.);
        heading(
            ui,
            left.left_top() + vec2(0., 16.),
            "EV loss by hand",
            18.,
            TEXT,
        );
        for (i, (unit, name)) in [(false, "Big blinds"), (true, "% of pot")]
            .into_iter()
            .enumerate()
        {
            let tab = rect(left.right() - 202. + i as f32 * 104., left.top(), 98., 32.);
            let selected = self.share == unit;
            let control = button_response(ui, tab, name, selected.then_some(BLUE));
            control.widget_info(|| {
                WidgetInfo::selected(Role::RadioButton, ui.is_enabled(), selected, name)
            });
            if control.clicked() && !selected && !repeating(ui) {
                self.share = unit;
                self.row = None;
                ui.ctx().request_discard("Compare drill losses");
            }
        }

        let amount = |p: &Pick| {
            p.cost(study)
                .map_or(0., |cost| if self.share { cost.share } else { cost.blinds })
        };
        let Some((peak, pick)) = picks
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| amount(b).total_cmp(&amount(a)))
        else {
            return;
        };
        // Keep the same axis across pages. Very close choices should have short bars.
        let high = amount(pick).max(if self.share { 0.1 } else { f64::from(CLOSE) });
        let last = picks.len() - 1;
        let mut row = self.row.unwrap_or(peak);
        let prev = row;
        row = match shortcut(ui) {
            Some(Key::ArrowUp) => row.saturating_sub(1),
            Some(Key::ArrowDown) => (row + 1).min(last),
            Some(Key::Home) => 0,
            Some(Key::End) => last,
            Some(Key::PageUp) => row.saturating_sub(PAGE),
            Some(Key::PageDown) => (row + PAGE).min(last),
            _ => row,
        };
        let foot = left.bottom() - 31.;
        let start = row / PAGE * PAGE;
        let end = (start + PAGE).min(picks.len());
        label(
            ui,
            pos2(left.left(), foot + 15.),
            format!(
                "{}–{end} of {}    ·    Up and Down select a hand",
                start + 1,
                picks.len()
            ),
            14.,
            MUTED,
        );
        if start > 0
            && button(
                ui,
                rect(left.right() - 202., foot, 98., 31.),
                "Previous",
                None,
            )
            && !repeating(ui)
        {
            row -= PAGE;
        }
        if end <= last
            && button(ui, rect(left.right() - 98., foot, 98., 31.), "Next", None)
            && !repeating(ui)
        {
            row = (row + PAGE).min(last);
        }
        for (i, p) in picks.iter().enumerate().take(end).skip(start) {
            let area = rect(
                left.left(),
                left.top() + 41. + (i - start) as f32 * 42.,
                left.width(),
                39.,
            );
            let selected = i == row;
            let id = ("drill answer", i);
            let hit = hit(ui, area, id);
            if hit.clicked() && !repeating(ui) {
                row = i;
            }
            let node = &study.decisions[p.node];
            let hand = &node.hands[p.hand];
            let name = move_label(&node.actions[p.action], p.action).0;
            let value = amount(p);
            let text = if self.share {
                percent(value)
            } else {
                format!("{} bb", bb(value))
            };
            hit.widget_info(|| {
                WidgetInfo::selected(
                    Role::RadioButton,
                    ui.is_enabled(),
                    selected,
                    format!(
                        "Question {}. {}. {}. {name}. Loss {text}.",
                        i + 1,
                        card_names(&hand.cards),
                        node.position
                    ),
                )
            });
            let fill = if selected {
                rgb(24, 57, 70)
            } else if hit.hovered() {
                rgb(35, 45, 64)
            } else {
                WELL
            };
            let painter = ui.painter();
            painter.rect_filled(area, 8, fill);
            if selected || hit.has_focus() {
                painter.rect_stroke(
                    area,
                    8,
                    Stroke::new(1.5, if hit.has_focus() { TEXT } else { MINT }),
                    StrokeKind::Inside,
                );
            }
            let x = area.left();
            let y = area.center().y;
            right(ui, pos2(x + 30., y), i + 1, 14., MUTED);
            for (j, c) in hand.cards.into_iter().enumerate() {
                card(ui, rect(x + 44. + j as f32 * 27., y - 15., 24., 29.), c);
            }
            painter.text(
                pos2(x + 110., y),
                Align2::LEFT_CENTER,
                &name,
                fit(ui, &name, 15., 133.),
                TEXT,
            );
            let line = rect(x + 253., y - 3., 109., 6.);
            painter.rect_filled(line, 3, LINE);
            let color = if matches!(p.grade, Grade::Lower(_)) {
                GOLD
            } else {
                MINT
            };
            if value > 0. {
                painter.rect_filled(
                    line.with_max_x(line.left() + (line.width() * (value / high) as f32).max(1.)),
                    3,
                    color,
                );
            }
            right(ui, pos2(area.right() - 13., y), text, 15., color);
        }
        if row != prev {
            self.row = Some(row);
            ui.memory_mut(|m| m.request_focus(ui.make_persistent_id(("drill answer", row))));
            ui.ctx().request_discard("Select drill hand");
        }
        self.detail(
            ui,
            r.with_min_x(left.right() + 20.),
            study,
            picks[row],
            row,
            row == peak,
        );
    }
}

impl Browse {
    fn detail(&self, ui: &Ui, r: Rect, study: &Study, pick: Pick, index: usize, peak: bool) {
        let Some(cost) = pick.cost(study) else { return };
        let node = &study.decisions[pick.node];
        let hand = &node.hands[pick.hand];
        let title = format!("Question {}", index + 1);
        let distinction = if cost.blinds == 0. {
            "Best EV"
        } else if cost.blinds <= f64::from(CLOSE) {
            "Close to best EV"
        } else if peak {
            if self.share {
                "Largest loss by pot %"
            } else {
                "Largest loss in bb"
            }
        } else {
            "Lower EV"
        };
        let color = if cost.blinds > f64::from(CLOSE) {
            GOLD
        } else {
            MINT
        };
        ui.painter().rect_filled(r, 12, WELL);
        let box_r = r.shrink(18.);
        let at = |y| box_r.left_top() + vec2(0., y);
        heading(ui, at(11.), &title, 17., TEXT);
        right(ui, pos2(box_r.right(), at(11.).y), distinction, 14., color);
        for (i, c) in hand.cards.into_iter().enumerate() {
            card(
                ui,
                rect(box_r.left() + i as f32 * 51., at(39.).y, 45., 62.),
                c,
            );
        }
        label(ui, at(54.) + vec2(111., 0.), node.position, 15., TEXT);
        let pot = format!("Pot   {} bb", display_chips(node.pot));
        label(ui, at(84.) + vec2(111., 0.), &pot, 15., MUTED);
        let action = move_label(&node.actions[pick.action], pick.action).0;
        let loss = format!(
            "{} bb    ·    {} of pot",
            bb(cost.blinds),
            percent(cost.share)
        );
        for (y, name, value) in [(130., "Your move", &action), (159., "EV loss", &loss)] {
            label(ui, at(y), name, 15., MUTED);
            ui.painter().text(
                pos2(box_r.right(), at(y).y),
                Align2::RIGHT_CENTER,
                value,
                fit(ui, value, 15., box_r.width() - 89.),
                TEXT,
            );
        }
        let summary = if cost.blinds == 0. {
            "Your choice matched the highest EV in this solve.".into()
        } else if cost.blinds <= f64::from(CLOSE) {
            format!("Within {CLOSE} bb of the best choice. More rounds could change the order.")
        } else {
            let best = hand
                .ev
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .unwrap()
                .0;
            let lead = move_label(&node.actions[best], best).0;
            if cost.share > 100. {
                format!(
                    "{lead} has the highest EV. The gap can exceed this pot because EV includes later bets."
                )
            } else {
                format!("{lead} gives the highest EV against this strategy.")
            }
        };
        paragraph(ui, box_r.with_min_y(at(186.).y), &summary, TEXT);
        readout(ui, r, "selected drill decision", || {
            format!(
                "{title}. {distinction}. {}. {}. {pot}. Your move {action}. EV loss {loss}. {summary}",
                card_names(&hand.cards),
                node.position
            )
        });
    }
}
