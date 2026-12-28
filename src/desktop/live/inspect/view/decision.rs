use super::*;

impl Inspector {
    pub(super) fn decision(
        &self,
        ui: &mut Ui,
        r: Rect,
        p: &Position,
        d: &Decision,
    ) -> Option<Move> {
        let seat = d.player;
        let index = self.selected?;
        let Some((hand, policy)) = d.hands().nth(index) else {
            message(
                ui,
                r,
                "No available hands",
                "All holdings collide with the board. Undo a move to return.",
            );
            return None;
        };
        let title = format!(
            "{}   ·   {} to act",
            ["Flop", "Turn", "River"][p.board.len() - 3],
            SEAT[seat]
        );
        let top = r.top();
        let x = r.left() + 164.;
        let mid = pos2(x, top + 21.);
        heading(
            ui,
            pos2(r.left(), mid.y),
            match d.hands().len() {
                1 => "1 hand".to_owned(),
                n => format!("{n} hands"),
            },
            17.,
            TEXT,
        );
        card(ui, rect(x, top, 32., 43.), hand.cards[0]);
        card(ui, rect(x + 37., top, 32., 43.), hand.cards[1]);
        heading(ui, mid + vec2(84., 0.), &title, 19., TEXT);
        let status = if hand.compatible_reach == 0. {
            "No compatible opponent · EV unavailable".into()
        } else if hand.own_reach == 0. {
            "Off path · Assumes this hand reaches here".into()
        } else {
            format!(
                "{} of hands on this line",
                chance(hand.joint_probability / p.probability)
            )
        };
        let source = if hand.locked {
            " · Locked (comparison only)"
        } else if hand.uniform_fallback {
            " · Untrained, equal mix"
        } else if d.actions().len() == 1 {
            " · Forced"
        } else {
            ""
        };
        let detail = format!("{status}{source}");
        label(
            ui,
            pos2(x, top + 67.),
            &detail,
            14.,
            if source.is_empty() && hand.joint_probability > 0. {
                MUTED
            } else {
                GOLD
            },
        );
        readout(ui, rect(x, top, r.right() - x, 80.), "live actor", || {
            format!("{title}, {}. {detail}", card_names(&hand.cards))
        });
        if matches!(p.board.len(), 4 | 5) && hand.compatible_reach > 0. {
            let title = match &self.prices {
                None if p.board.len() == 4 => "Show turn EV",
                None => "Show river EV",
                Some(Load::Waiting(_)) => "Cancel EV",
                Some(Load::Done(Ok(_))) => "Hide EV",
                Some(Load::Done(Err(_))) => "Retry EV",
            };
            let toggle = keyed_button(
                ui,
                rect(r.right() - 130., top + 3., 130., 38.),
                title,
                None,
                "live prices",
            );
            toggle.widget_info(|| WidgetInfo::labeled(Role::Button, true, title));
            if toggle.clicked() {
                return Some(if matches!(self.prices, None | Some(Load::Done(Err(_)))) {
                    Move::Price
                } else {
                    Move::ClearPrice
                });
            }
        }
        let prices = match &self.prices {
            Some(Load::Done(Ok(v))) => Some(v),
            _ => None,
        };
        let mut next = None;
        let labels = [
            ("Play action", 0.),
            ("Pay now", 0.40),
            ("Average", 0.59),
            ("EV · Mix", 0.79),
            ("EV · Best", 0.99),
        ];
        let w = r.right() - x - 14.;
        let base = pos2(x, top + 101.);
        for &(name, f) in labels.iter().take(if prices.is_some() { 5 } else { 3 }) {
            if f == 0. {
                label(ui, base, name, 13., MUTED)
            } else {
                right(ui, base + vec2(w * f, 0.), name, 13., MUTED)
            }
        }
        let rows = Rect::from_min_max(pos2(x, top + 118.), r.right_bottom() - vec2(0., 88.));
        let mut scroll = child(ui, rows, "live actions");
        ScrollArea::vertical().show(&mut scroll, |ui| {
            for (j, (&action, &frequency)) in d.actions().iter().zip(policy).enumerate() {
                let values = prices.and_then(|rows| rows[j].values);
                let (_, row) = ui.allocate_space(vec2(w, 38.));
                let name = action_name(action, p.street[seat]);
                let pay = chips(action.amount - p.street[seat]);
                let mix = chance(f64::from(frequency));
                let (_, color) = study_action(&action, j);
                let hit = keyed_button(
                    ui,
                    row.with_max_x(x + w * 0.255),
                    &name,
                    None,
                    ("inspect action", j),
                );
                if hit.clicked() {
                    next = Some(Move::Follow(Step::Act {
                        player: seat,
                        action,
                    }))
                }
                if hit.has_focus() {
                    hit.scroll_to_me(None);
                }
                let at = |f| row.left_center() + vec2(w * f, 0.);
                right(ui, at(0.40), &pay, 14., TEXT);
                right(ui, at(0.59), &mix, 15., color);
                let bar = rect(x + w * 0.44, row.bottom() - 6., w * 0.15, 3.);
                ui.painter().rect_filled(bar, 2, LINE);
                ui.painter().rect_filled(
                    bar.with_max_x(bar.left() + frequency * bar.width()),
                    2,
                    color,
                );
                if let Some(v) = values {
                    for (x, value, loss, fallback) in [
                        (0.79, v.profile, v.profile_loss, v.profile_fallback),
                        (0.99, v.best_later, v.best_later_loss, v.best_later_fallback),
                    ] {
                        let marker = if fallback { "*" } else { "" };
                        right(
                            ui,
                            at(x) - vec2(0., 9.),
                            format!("{}{marker}", ev(value)),
                            15.,
                            TEXT,
                        );
                        right(
                            ui,
                            at(x) + vec2(0., 10.),
                            format!("Loss {}", ev(loss)),
                            13.,
                            MUTED,
                        );
                    }
                }
                hit.widget_info(|| {
                    let mut msg = format!("{name}, pay {pay} big blinds, frequency {mix}");
                    if let Some(v) = values {
                        msg += &format!(
                            ", mix EV {}, loss {}{}, best later EV {}, loss {}{}",
                            ev(v.profile),
                            ev(v.profile_loss),
                            fallback_note(v.profile_fallback),
                            ev(v.best_later),
                            ev(v.best_later_loss),
                            fallback_note(v.best_later_fallback),
                        );
                    }
                    WidgetInfo::labeled(Role::Button, true, msg)
                });
            }
        });
        let note = match &self.prices {
            Some(Load::Waiting(_)) => "Reading the live strategy…".into(),
            Some(Load::Done(Err(e))) => format!("EV unavailable. {e}. You can still follow the actions."),
            Some(Load::Done(Ok(rows))) => price_note(rows, p.total[seat]),
            None => "Average shows how often this hand takes each action. Pay now is the extra cost in bb. Choose an action to follow the public line.".into()
        };
        let area = Rect::from_min_max(pos2(x, r.bottom() - 73.), r.right_bottom());
        paragraph(ui, area, &note, MUTED);
        readout(ui, area, "price guide", || note.clone());
        let list = r.with_max_x(x - 16.).with_min_y(top + 53.);
        hands(ui, list, d, index, self.reveal_hand).or(next)
    }
}

fn fallback_note(fallback: bool) -> &'static str {
    if fallback {
        ", includes an untrained equal mix"
    } else {
        ""
    }
}

fn price_note(rows: &[super::super::RiverAction], paid: f32) -> String {
    let mut note = format!(
        "EV is net bb from solve start. It counts the extra cost (Pay now) and {} bb already paid. Loss is the gap to the best EV in each column. Mix follows the live average. Best optimizes your later unlocked moves against the same opponent mix.",
        chips(paid)
    );
    if rows
        .iter()
        .filter_map(|a| a.values)
        .any(|v| v.profile_fallback || v.best_later_fallback)
    {
        note.push_str(" * Includes untrained equal mixes.");
    }
    note
}

fn ev(x: f64) -> String {
    if x == 0. {
        "0".into()
    } else if x.abs() < 0.001 || x.abs() >= 10000. {
        format!("{x:.2e}")
    } else {
        format!("{x:.3}")
    }
}

fn hands(ui: &mut Ui, r: Rect, d: &Decision, selected: usize, reveal: bool) -> Option<Move> {
    let count = d.hands().len();
    let mut next = None;
    const ROW: f32 = 34.;
    let gap = ui.spacing().item_spacing.y;
    let step = ROW + gap;
    let visible = ((r.height() - 30. + gap) / step).floor().max(1.) as usize;
    let bounds = r.with_max_y(r.top() + visible as f32 * step - gap);
    let mut list = child(ui, bounds, "holdings");
    // Each range has its own scroll bounds. Asking for an offset past the
    // last page triggers kinetic scrolling away from the restored selection.
    let mut scroll = ScrollArea::vertical().id_salt((d.player, count));
    if reveal {
        let first = selected
            .saturating_sub(visible / 2)
            .min(count.saturating_sub(visible));
        scroll = scroll.vertical_scroll_offset(first as f32 * step);
    }
    scroll.show_rows(&mut list, ROW, count, |ui, visible| {
        for i in visible {
            let (hand, _) = d.hands().nth(i).unwrap();
            let (_, b) = ui.allocate_space(vec2(r.width() - 14., ROW));
            let active = i == selected;
            let response = hit(ui, b, ("inspect hand", hand.cards));
            let live = hand.joint_probability > 0.;
            response.widget_info(|| {
                WidgetInfo::selected(
                    Role::Button,
                    true,
                    active,
                    format!(
                        "{}{}",
                        card_names(&hand.cards),
                        if live { "" } else { ", zero reach" }
                    ),
                )
            });
            let hot = response.has_focus() || response.hovered();
            if active || hot {
                ui.painter()
                    .rect_filled(b, 6, if active { rgb(29, 82, 80) } else { LINE });
            }
            if response.has_focus() {
                outline(ui, b, 6, TEXT);
                if response.gained_focus() && !ui.clip_rect().contains_rect(b) {
                    response.scroll_to_me(Some(Align::Center));
                }
            }
            combo(ui, b.with_max_x(b.left() + 68.), hand.cards);
            if !live {
                right(ui, b.right_center() - vec2(7., 0.), "Off path", 12., GOLD);
            }
            if response.clicked() && !active {
                next = Some(Move::Select(i))
            }
        }
    });
    if count < 2 {
        return None;
    }
    let back = button(ui, rect(r.left(), r.bottom() - 27., 65., 27.), "Prev", None)
        || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft));
    let forward = button(
        ui,
        rect(r.left() + 72., r.bottom() - 27., 65., 27.),
        "Next",
        None,
    ) || ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight));
    if back || forward {
        return Some(Move::Cycle(if back {
            (selected + count - 1) % count
        } else {
            (selected + 1) % count
        }));
    }
    next
}
