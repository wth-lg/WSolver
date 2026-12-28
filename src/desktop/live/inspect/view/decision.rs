use super::super::Basis;
use super::*;
use wsolver::postflop::inspect::RiverValues;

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
            pos2(x, top + 58.),
            &detail,
            14.,
            if source.is_empty() && hand.joint_probability > 0. {
                MUTED
            } else {
                GOLD
            },
        );
        readout(
            ui,
            rect(x, top, r.right() - x - 140., 70.),
            "live actor",
            || format!("{title}, {}. {detail}", card_names(&hand.cards)),
        );
        if matches!(p.board.len(), 4 | 5) && hand.compatible_reach > 0. {
            let title = match &self.prices {
                None if p.board.len() == 4 => "Show turn EV",
                None => "Show river EV",
                Some(Load::Waiting(_)) => "Cancel read",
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
        let w = r.right() - x - 14.;
        // Each EV/loss pair needs room for the complete basis button above it.
        let wide = w >= 740.;
        let visible = Basis::BOTH.into_iter().filter(|&b| wide || self.basis == b);
        let actions = if wide { 0.48 } else { 0.64 } * w;
        let group = (w - actions) / if wide { 2. } else { 1. };
        let boundary = |i: usize| x + actions + group * i as f32;
        let guide = rect(x, top + 74., w, 62.);
        if prices.is_some() {
            next = self.basis.controls(ui, guide, wide, group);
        } else {
            let hint = match &self.prices {
                Some(Load::Waiting(_)) => "Reading the live strategy… Cancel read stops this comparison only.".into(),
                Some(Load::Done(Err(e))) => format!("EV unavailable. {e}. You can still follow actions."),
                _ if p.board.len() == 3 => "Follow the line to a turn or river decision to read expected values (EV).".into(),
                _ if hand.compatible_reach == 0. => "Select another hand or undo a move to find a compatible opponent.".into(),
                _ => "Compare each move’s expected value (EV). Follow the live average or make your best later moves against the same opponent mix. Locks stay fixed.".into()
            };
            paragraph(ui, guide, &hint, MUTED);
            readout(ui, guide, "read EV", || hint.clone());
        }

        let y = top + 143.;
        let pay_x = x + actions * 0.63;
        let mix_x = x + actions - 6.;
        label(ui, pos2(x, y), "Follow action", 14., MUTED);
        right(ui, pos2(pay_x, y), "Add now (bb)", 14., MUTED);
        right(ui, pos2(mix_x, y), "This hand’s mix", 14., MUTED);
        if prices.is_some() {
            for (i, basis) in visible.clone().enumerate() {
                let ink = if basis == self.basis { MINT } else { TEXT };
                right(ui, pos2(boundary(i) + group * 0.5, y), "EV (bb)", 14., ink);
                right(ui, pos2(boundary(i + 1), y), "Loss (bb)", 14., ink);
            }
        }
        let note = if let Some(rows) = prices {
            let mut text = format!(
                "Net EV includes {} bb paid since solve start and what you add now. Loss is the gap to the best EV under the same plan.",
                chips(p.total[seat])
            );
            if rows
                .iter()
                .filter_map(|a| a.values)
                .any(|v| visible.clone().any(|b| b.values(v).2))
            {
                text.push_str(" * Later play used an untrained equal mix.");
            }
            text
        } else {
            "Mix shows how often this hand takes each action. Add now is the extra cost in big blinds. Follow a move to explore the line without grading.".into()
        };
        let note = ui
            .painter()
            .layout(note, FontId::proportional(14.), MUTED, w);
        let rows = Rect::from_min_max(
            pos2(x, top + 158.),
            r.right_bottom() - vec2(0., note.size().y + 10.),
        );
        let mut scroll = child(ui, rows, "live actions");
        let table = ScrollArea::vertical().show(&mut scroll, |ui| {
            for (j, (&action, &frequency)) in d.actions().iter().zip(policy).enumerate() {
                let values = prices.and_then(|rows| rows[j].values);
                let (_, row) = ui.allocate_space(vec2(w, 38.));
                let name = action_name(action, p.street[seat]);
                let pay = chips(action.amount - p.street[seat]);
                let mix = chance(f64::from(frequency));
                let (_, color) = study_action(&action, j);
                let hit = keyed_button(
                    ui,
                    row.with_max_x(x + actions * 0.36),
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
                let y = row.center().y;
                right(ui, pos2(pay_x, y), &pay, 15., TEXT);
                right(ui, pos2(mix_x, y), &mix, 15., color);
                let bar = rect(mix_x - 88., row.bottom() - 6., 88., 3.);
                ui.painter().rect_filled(bar, 2, LINE);
                ui.painter().rect_filled(
                    bar.with_max_x(bar.left() + frequency * bar.width()),
                    2,
                    color,
                );
                if let Some(v) = values {
                    for (i, basis) in visible.clone().enumerate() {
                        let (value, loss, fallback) = basis.values(v);
                        let at = pos2(boundary(i) + group * 0.5, y);
                        right(ui, at, ev(value), 16., TEXT);
                        if fallback {
                            label(ui, at, "*", 15., GOLD);
                        }
                        right(ui, pos2(boundary(i + 1), y), ev(loss), 15., MUTED);
                    }
                }
                hit.widget_info(|| {
                    let mut msg = format!(
                        "Follow {name}, add {pay} big blinds now, this hand’s frequency {mix}"
                    );
                    if let Some(v) = values {
                        for basis in visible.clone() {
                            let (value, loss, fallback) = basis.values(v);
                            msg += &format!(
                                ". {}. Net EV {} big blinds{}, loss vs best {} big blinds",
                                basis.name(),
                                ev(value),
                                fallback_note(fallback),
                                ev(loss)
                            );
                        }
                    }
                    WidgetInfo::labeled(Role::Button, true, msg)
                });
            }
        });
        let height = table.content_size.y.min(table.inner_rect.height());
        let at = pos2(x, rows.top() + height + 10.);
        readout(
            ui,
            Rect::from_min_size(at, note.size()),
            "price guide",
            || note.text().into(),
        );
        ui.painter().galley(at, note, MUTED);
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

impl Basis {
    const BOTH: [Self; 2] = [Self::Measured, Self::Improved];

    fn controls(self, ui: &Ui, guide: Rect, wide: bool, group: f32) -> Option<Move> {
        let mut next = None;
        heading(
            ui,
            guide.min + vec2(0., 17.),
            if wide {
                "Compare later play"
            } else {
                "Later play"
            },
            16.,
            TEXT,
        );
        let width = if wide {
            group
        } else {
            (guide.width() - 112.) / 2.
        };
        for (i, basis) in Self::BOTH.into_iter().enumerate() {
            let b = rect(
                guide.right() - (2 - i) as f32 * width + 8.,
                guide.top(),
                width - 8.,
                34.,
            );
            let active = self == basis;
            let tab = keyed_button(
                ui,
                b,
                basis.name(),
                active.then_some(MINT),
                ("later play", i),
            );
            tab.widget_info(|| WidgetInfo::selected(Role::RadioButton, true, active, basis.name()));
            if tab.clicked() && !active {
                next = Some(Move::Highlight(basis));
            }
        }
        let why = "Your opponent keeps the same mix. Locked moves stay fixed.";
        let line = guide.with_min_y(guide.top() + 35.);
        label(ui, line.left_center(), why, 14., MUTED);
        readout(ui, line, "later play", || why.into());

        next
    }

    fn name(self) -> &'static str {
        match self {
            Self::Measured => "Follow measured play",
            Self::Improved => "Improve my later moves",
        }
    }

    fn values(self, v: RiverValues) -> (f64, f64, bool) {
        match self {
            Self::Measured => (v.profile, v.profile_loss, v.profile_fallback),
            Self::Improved => (v.best_later, v.best_later_loss, v.best_later_fallback),
        }
    }
}

pub(super) fn ev(x: f64) -> String {
    if x == 0. {
        "0.000".into()
    } else if x.abs() < 0.000001 || x.abs() >= 10000. {
        format!("{x:.2e}")
    } else if x.abs() < 0.01 {
        format!("{x:.6}")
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
    // Keep scroll bounds per range and page size. Using the previous height’s
    // limit triggers kinetic scrolling away from the restored selection.
    let mut scroll = ScrollArea::vertical().id_salt((d.player, count, visible));
    // A shorter viewport can hide the active row. Prefer keyboard focus
    // during a resize, and the requested selection after navigation.
    let page = list.scope_id().with("hand page");
    let resized = ui
        .data(|data| data.get_temp::<(usize, usize)>(page))
        .filter(|&(rows, _)| rows != visible);
    if let Some(anchor) = reveal
        .then_some(selected)
        .or_else(|| resized.map(|(_, i)| i))
    {
        let first = anchor
            .saturating_sub(visible / 2)
            .min(count.saturating_sub(visible));
        scroll = scroll.vertical_scroll_offset(first as f32 * step);
    }
    let mut anchor = selected;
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
                anchor = i;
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
    ui.data_mut(|data| data.insert_temp(page, (visible, anchor)));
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
