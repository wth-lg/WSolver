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
    scroll.show(&mut child, |ui| {
        ui.set_width(r.width() - 9.);
        ui.style_mut().override_font_id = Some(FontId::proportional(14.));
        match &result.grade {
            Grade::NoGrade { reason } => {
                ui.label(RichText::new("No grade").font(bold(17.)).color(GOLD));
                ui.colored_label(TEXT, reason);
            }
            Grade::Graded { actions, observed_index, ev_loss_bb, .. } => {
                let price = result.decision.observed.to_call_bb;
                let observed = &actions[*observed_index];
                let size = chips(observed.to_bb);
                let title = match observed.kind {
                    Kind::Fold => "You folded".into(),
                    Kind::Check => "You checked".into(),
                    Kind::Call => format!("You called {} bb", chips(price as f32)),
                    Kind::Bet => format!("You bet {size} bb"),
                    Kind::Raise => format!("You raised to {size} bb"),
                    Kind::AllIn if result.decision.observed.all_in => format!("You went all-in to {size} bb"),
                    Kind::AllIn if price > 0. => format!("You raised to {size} bb"),
                    Kind::AllIn => format!("You bet {size} bb"),
                };
                ui.label(RichText::new(title).font(bold(18.)).color(TEXT));
                let loss = if *ev_loss_bb > 0. && *ev_loss_bb < 0.001 {
                    "<0.001".to_owned()
                } else {
                    format!("{ev_loss_bb:.3}")
                };
                ui.horizontal_wrapped(|ui| {
                    ui.set_row_height(32.);
                    ui.label(RichText::new("Model EV loss").size(16.).color(TEXT));
                    ui.label(RichText::new(format!("{loss} bb")).font(bold(26.)).color(TEXT));
                });
                ui.colored_label(TEXT, explanation(actions, price, *ev_loss_bb));
                ui.colored_label(MUTED, "EV from street start, no rake. Later play counts. Rare lines can mislead.");
                ui.add_space(4.);
                moves(ui, actions, *observed_index, price);
            }
        }
        ui.add_space(19.);
        ui.colored_label(MUTED, format!("Exact sizes + half pot  ·  Raise cap {}", result.spot["raise_cap"]));
        if let Some(c) = &result.convergence {
            let stop = match c.stopped {
                Stop::Target => "Target met",
                Stop::Iterations => "Iteration limit",
                Stop::Deadline => "Time limit",
            };
            ui.colored_label(MUTED, format!("Native  ·  {stop}  ·  {} rounds  ·  No rake\nGap {:.3}%  ·  Target 0.1% of pot", c.iterations, c.exploitability_pct));
        }
        if matches!(result.grade, Grade::Graded { .. }) {
            ui.add_space(6.);
            ui.colored_label(MUTED, "Compare later play shows your best follow-ups against a fixed opponent. Your grade and Session stay unchanged.");
        }
    });
}

fn explanation(actions: &[ActionValue], price: f64, loss: f32) -> String {
    if loss == 0. {
        return "Your move matched the highest model EV.".into();
    }
    let best = actions
        .iter()
        .max_by(|a, b| a.ev_bb.total_cmp(&b.ev_bb))
        .unwrap();
    if actions.iter().filter(|a| a.ev_bb == best.ev_bb).count() > 1 {
        return "Several other moves tied for the highest EV.".into();
    }
    format!(
        "{} had the highest model EV.",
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
        let played = if i == observed { "   Recorded" } else { "" };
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
