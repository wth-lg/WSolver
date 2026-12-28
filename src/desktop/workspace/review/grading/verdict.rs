//! Compare only the matched decision. Keep the controls outside these scrolling details.
use super::*;
use history::analysis::ActionValue;

pub(super) fn show(ui: &mut Ui, r: Rect, result: &Analysis, fresh: bool) {
    let view = r.with_max_y(r.bottom() - 18.);
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt("review verdict")
            .max_rect(view)
            .layout(Layout::top_down(Align::Min)),
    );
    child.shrink_clip_rect(view);
    child.spacing_mut().scroll.dormant_handle_opacity = 0.65;
    let mut scroll = ScrollArea::vertical().auto_shrink([false, true]);
    if fresh {
        scroll = scroll.vertical_scroll_offset(0.);
    }
    let focused = ui.is_enabled()
        && !Popup::is_any_open(ui.ctx())
        && ui.memory(|m| {
            m.allows_interaction(ui.layer_id())
                && m.focused().is_none_or(|id| {
                    [
                        "Grade decision",
                        "Queue decision",
                        "Update queue",
                        "Try this decision",
                        "Compare later play",
                    ]
                    .iter()
                    .any(|key| ui.make_persistent_id(key) == id)
                })
        });
    let output = scroll.show(&mut child, |ui| {
        if focused {
            for (key, step) in [(Key::PageDown, -1.), (Key::PageUp, 1.)] {
                if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                    ui.scroll_with_delta_animation(
                        vec2(0., step * view.height()),
                        style::ScrollAnimation::none(),
                    );
                }
            }
        }
        ui.set_width(r.width() - 9.);
        ui.style_mut().override_font_id = Some(FontId::proportional(14.));
        ui.spacing_mut().item_spacing.y = 2.;
        let mut table_top = None;
        match &result.grade {
            Grade::NoGrade { reason } => {
                ui.label(RichText::new("No grade").font(bold(17.)).color(GOLD));
                ui.colored_label(TEXT, reason);
                status(ui, result);
            }
            Grade::Graded {
                actions,
                observed_index,
                ev_loss_bb,
                ..
            } => {
                let observed = &result.decision.observed;
                let ev = |a: &ActionValue| action_ev(a.ev_bb, actions);
                let (best, top) = actions
                    .iter()
                    .enumerate()
                    .max_by(|(_, a), (_, b)| a.ev_bb.total_cmp(&b.ev_bb))
                    .unwrap();
                let runner_up = actions
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| *i != best)
                    .map(|(_, a)| a.ev_bb)
                    .reduce(f32::max);
                let tied = runner_up == Some(top.ev_bb);
                let rank = if tied { "Tied best" } else { "Best" };
                let played = recorded(observed);
                let value = ev(&actions[*observed_index]);
                if *ev_loss_bb == 0. {
                    price_row(ui, &format!("{played} · {rank}"), &value);
                } else {
                    price_row(ui, &played, &value);
                    let name = session::retry::action(top.kind, top.to_bb, observed.to_call_bb);
                    price_row(ui, &format!("{rank} · {name}"), &ev(top));
                }
                let loss = if *ev_loss_bb > 0. && *ev_loss_bb < 0.001 {
                    "<0.001".to_owned()
                } else {
                    format!("{ev_loss_bb:.3}")
                };
                ui.horizontal_wrapped(|ui| {
                    ui.set_row_height(32.);
                    ui.label(RichText::new("Model EV loss").size(16.).color(TEXT))
                        .on_hover_text("Best EV minus your move’s EV, before rounding. Actual winnings can differ.");
                    ui.label(
                        RichText::new(format!("{loss} bb"))
                            .font(bold(26.))
                            .color(TEXT),
                    );
                });
                status(ui, result);
                if !tied && runner_up.is_some_and(|ev| top.ev_bb - ev <= 0.01) {
                    ui.colored_label(
                        MUTED,
                        "The top two moves are within 0.01 bb. A tighter solve could change their order.",
                    );
                }
                table_top = Some(ui.next_widget_position().y);
                moves(ui, actions, *observed_index, observed.to_call_bb);
                ui.add_space(3.);
                note(ui, TEXT, "EV includes later play. Winnings can differ.");
                note(ui, TEXT, "EV is your expected gain from street start. Rare lines are less reliable.");
            }
        }
        let spot = &result.spot;
        let mut details = format!("Exact sizes + half pot · No rake · Raise cap {}", spot["raise_cap"]);
        if let Some(c) = &result.convergence {
            details.push_str(&format!(
                "\nNative  ·  {} rounds  ·  Target {}% of pot\nLimits  ·  {} rounds  ·  {} seconds",
                c.iterations, spot["target_exploitability"], spot["max_iterations"], spot["max_seconds"]
            ));
        }
        if matches!(result.grade, Grade::Graded { .. }) {
            details.push_str("\nCompare best replies against a fixed strategy.");
        }
        ui.separator();
        note(ui, MUTED, &details);
        if let Some(y) = table_top && ui.min_rect().height() > view.height() {
            // Keep the column headings in view at the end of a short scroll.
            ui.expand_to_include_y(y + view.height());
        }
    });
    let max = output.content_size.y - output.inner_rect.height();
    if max > 0. {
        let hint = if output.state.offset().y < max - 1. {
            "Scroll for model details  ·  Page Down"
        } else {
            "Scroll to the top  ·  Page Up"
        };
        let area = r.with_min_y(view.bottom());
        label(ui, area.left_center(), hint, 13., MUTED);
        readout(ui, area, "grade scroll", || hint.into());
    }
}

// Keep each paragraph or action whole on the opening page, including wrapped labels.
fn keep_together(ui: &mut Ui, height: f32) {
    let left = ui.available_height();
    if left > 0. && left < height {
        ui.add_space(left);
    }
}

fn note(ui: &mut Ui, color: Color32, text: &str) {
    let galley = ui.painter().layout(
        text.into(),
        FontId::proportional(14.),
        color,
        ui.available_width(),
    );
    keep_together(ui, galley.size().y);
    ui.label(galley);
}

fn status(ui: &mut Ui, result: &Analysis) {
    if let Some(c) = &result.convergence {
        let (stop, color) = match c.stopped {
            Stop::Target => ("Target met", MINT),
            Stop::Iterations => ("Iteration limit", GOLD),
            Stop::Deadline => ("Time limit", GOLD),
        };
        ui.colored_label(
            color,
            format!(
                "{stop}  ·  Gap {:.3}% of starting pot",
                c.exploitability_pct
            ),
        );
    }
}

// Preserve distinct prices when two actions would round to the same EV.
fn action_ev(value: f32, actions: &[ActionValue]) -> String {
    let rounded = |v: f32| match v {
        0. => "0.000".into(),
        v if v.abs() < 1e-6 => format!("{v:+e}"),
        v if v.abs() < 0.01 => format!("{v:+.6}"),
        v => format!("{v:+.3}"),
    };
    let text = rounded(value);
    if actions.iter().any(|a| {
        let diff = (value - a.ev_bb).abs();
        diff > 0. && diff < 0.001 && rounded(a.ev_bb) == text
    }) {
        format!("{value:+}")
    } else {
        text
    }
}

fn price_row(ui: &mut Ui, title: &str, value: &str) {
    let w = ui.available_width();
    let amount = format!("EV {value} bb");
    let price = ui.painter().layout_no_wrap(amount.clone(), bold(16.), TEXT);
    let width = w - price.size().x - 8.;
    let mut name = ui
        .painter()
        .layout(title.to_owned(), bold(18.), TEXT, width);
    if name.rows.len() > 1 {
        name = ui
            .painter()
            .layout(title.to_owned(), bold(16.), TEXT, width);
    }
    let (_, row) = ui.allocate_space(vec2(w, name.size().y + 2.));
    ui.painter().galley(row.min + vec2(0., 2.), name, TEXT);
    ui.painter()
        .galley(row.right_top() + vec2(-price.size().x, 3.), price, TEXT);
    readout(ui, row, title, || format!("{title}, {amount}"));
}

fn recorded(a: &history::review::Observed) -> String {
    match a.kind {
        Kind::Fold => "You folded".into(),
        Kind::Check => "You checked".into(),
        Kind::Call => {
            let tag = if a.all_in { " all-in" } else { "" };
            format!("You called {} bb{tag}", chips(a.amount_bb as f32))
        }
        Kind::Bet | Kind::Raise | Kind::AllIn => {
            let verb = if a.all_in {
                "went all-in to"
            } else if a.to_call_bb > 0. {
                "raised to"
            } else {
                "bet"
            };
            format!("You {verb} {} bb", chips(a.to_bb as f32))
        }
    }
}

fn moves(ui: &mut Ui, actions: &[ActionValue], observed: usize, price: f64) {
    let w = ui.available_width();
    let (_, header) = ui.allocate_space(vec2(w, 18.));
    let end = header.right() - 6.;
    let ev = |a: &ActionValue| action_ev(a.ev_bb, actions);
    let ev_width = actions
        .iter()
        .map(|a| {
            ui.painter()
                .layout_no_wrap(ev(a), FontId::proportional(14.), TEXT)
                .size()
                .x
                + 10.
        })
        .fold(72., f32::max);
    let freq = end - ev_width;
    let y = header.center().y;
    label(ui, pos2(header.left() + 6., y), "Action", 14., MUTED);
    right(ui, pos2(freq, y), "Frequency", 14., MUTED);
    right(ui, pos2(end, y), "EV · bb", 14., MUTED);
    readout(ui, header, "columns", || {
        "Action, Frequency, EV in big blinds".into()
    });
    for (i, a) in actions.iter().enumerate() {
        let col = match a.kind {
            Kind::Call | Kind::Check => MINT,
            Kind::Fold => BLUE,
            _ => GOLD,
        };
        let name = session::retry::action(a.kind, a.to_bb, price);
        let played = if i == observed { " · You" } else { "" };
        let title = format!("{name}{played}");
        let text = ui.painter().layout(
            title.clone(),
            FontId::proportional(14.),
            TEXT,
            freq - header.left() - 80.,
        );
        let height = text.size().y + 6.;
        keep_together(ui, height);
        let (_, row) = ui.allocate_space(vec2(w, height));
        if i == observed {
            ui.painter().rect_filled(row, 6, rgb(33, 46, 65));
        }
        ui.painter().galley(row.min + vec2(6., 2.), text, TEXT);
        let y = row.center().y - 1.;
        let pct = match a.probability {
            p if p > 0. && p < 0.0001 => "<0.01%".into(),
            p if p < 1. && p > 0.9999 => ">99.99%".into(),
            p => format!("{:.2}%", 100. * p),
        };
        let ev = ev(a);
        right(ui, pos2(freq, y), &pct, 14., TEXT);
        right(ui, pos2(end, y), &ev, 14., TEXT);
        ui.painter().rect_filled(
            rect(row.left(), row.bottom() - 3., w * a.probability, 3.),
            1,
            col,
        );
        readout(ui, row, ("move", i), || {
            format!("{title}, frequency {pct}, EV {ev} bb")
        });
    }
}
