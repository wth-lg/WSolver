//! Compare only the matched decision. Keep the controls outside these scrolling details.
use super::*;
use history::analysis::ActionValue;

pub(super) fn show(ui: &mut Ui, r: Rect, result: &Analysis, fresh: bool) {
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt("review verdict")
            .max_rect(r)
            .layout(Layout::top_down(Align::Min)),
    );
    child.shrink_clip_rect(r);
    child.spacing_mut().scroll.dormant_handle_opacity = 0.65;
    let mut scroll = ScrollArea::vertical().auto_shrink([false, true]);
    if fresh {
        scroll = scroll.vertical_scroll_offset(0.);
    }
    let focused = ["Grade decision", "Try this decision", "Compare later play"]
        .iter()
        .any(|key| {
            let id = ui.make_persistent_id(key);
            ui.memory(|m| m.has_focus(id) && m.allows_interaction(ui.layer_id()))
        });
    scroll.show(&mut child, |ui| {
        if focused {
            for (key, step) in [(Key::PageDown, -1.), (Key::PageUp, 1.)] {
                if ui.input_mut(|i| i.consume_key(Modifiers::NONE, key)) {
                    ui.scroll_with_delta_animation(
                        vec2(0., step * r.height()),
                        style::ScrollAnimation::none(),
                    );
                }
            }
        }
        ui.set_width(r.width() - 9.);
        ui.style_mut().override_font_id = Some(FontId::proportional(14.));
        match &result.grade {
            Grade::NoGrade { reason } => {
                ui.label(RichText::new("No grade").font(bold(17.)).color(GOLD));
                ui.colored_label(TEXT, reason);
            }
            Grade::Graded {
                actions,
                observed_index,
                ev_loss_bb,
                ..
            } => {
                let price = result.decision.observed.to_call_bb;
                ui.label(
                    RichText::new(recorded(&result.decision.observed))
                        .font(bold(18.))
                        .color(TEXT),
                );
                let loss = if *ev_loss_bb > 0. && *ev_loss_bb < 0.001 {
                    "<0.001".to_owned()
                } else {
                    format!("{ev_loss_bb:.3}")
                };
                ui.horizontal_wrapped(|ui| {
                    ui.set_row_height(32.);
                    ui.label(RichText::new("Model EV loss").size(16.).color(TEXT));
                    ui.label(
                        RichText::new(format!("{loss} bb"))
                            .font(bold(26.))
                            .color(TEXT),
                    );
                });
                ui.colored_label(TEXT, explanation(actions, price, *ev_loss_bb));
                ui.colored_label(
                    MUTED,
                    "EV from street start includes later play. No rake. Rare lines can mislead.",
                );
                ui.add_space(4.);
                moves(ui, actions, *observed_index, price);
            }
        }
        ui.add_space(12.);
        ui.separator();
        ui.colored_label(
            MUTED,
            format!(
                "Exact sizes + half pot · No rake · Raise cap {}",
                result.spot["raise_cap"]
            ),
        );
        if let Some(c) = &result.convergence {
            ui.add_space(20.);
            let stop = match c.stopped {
                Stop::Target => "Target met",
                Stop::Iterations => "Iteration limit",
                Stop::Deadline => "Time limit",
            };
            ui.colored_label(
                MUTED,
                format!("Native  ·  {stop}  ·  {} rounds", c.iterations),
            );
            ui.colored_label(
                MUTED,
                format!("Gap {:.3}%  ·  Target 0.1% of pot", c.exploitability_pct),
            );
        }
        if matches!(result.grade, Grade::Graded { .. }) {
            ui.add_space(6.);
            ui.colored_label(
                MUTED,
                "Compare later play tests your best follow-ups against a fixed opponent.",
            );
        }
    });
}

fn recorded(a: &history::review::Observed) -> String {
    match a.kind {
        Kind::Fold => "You folded".into(),
        Kind::Check => "You checked".into(),
        Kind::Call => {
            let tag = if a.all_in { " · all-in" } else { "" };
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

fn explanation(actions: &[ActionValue], price: f64, loss: f32) -> String {
    if loss == 0. {
        return "Your move matched the best average value.".into();
    }
    let best = actions
        .iter()
        .max_by(|a, b| a.ev_bb.total_cmp(&b.ev_bb))
        .unwrap();
    if actions.iter().filter(|a| a.ev_bb == best.ev_bb).count() > 1 {
        return "Several other moves tied for the highest EV.".into();
    }
    format!(
        "{} was best on average.",
        session::retry::action(best.kind, best.to_bb, price)
    )
}

fn moves(ui: &mut Ui, actions: &[ActionValue], observed: usize, price: f64) {
    let w = ui.available_width();
    let (_, header) = ui.allocate_space(vec2(w, 20.));
    let end = header.right() - 6.;
    let ev = |a: &ActionValue| format!("{:.3}", if a.ev_bb == 0. { 0. } else { a.ev_bb });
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
        let played = if i == observed { " · Recorded" } else { "" };
        let title = format!("{name}{played}");
        let text = ui.painter().layout(
            title.clone(),
            FontId::proportional(14.),
            TEXT,
            freq - header.left() - 80.,
        );
        let (_, row) = ui.allocate_space(vec2(w, text.size().y + 11.));
        if i == observed {
            ui.painter().rect_filled(row, 6, rgb(33, 46, 65));
        }
        ui.painter().galley(row.min + vec2(6., 4.), text, TEXT);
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
