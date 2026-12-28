use super::*;
use wsolver::table::Action;

pub(super) fn stacks(ui: &mut Ui, body: Rect, r: &Report, alt: &mut bool) {
    panel(ui, body);
    let a = body.shrink(18.);
    let at = |y| a.min + vec2(0., y);
    let s = &r.spot;
    let toggle = if *alt {
        "Show original stacks"
    } else {
        "Show alternative stacks"
    };
    let area = rect(a.right() - 210., a.top(), 210., 32.);
    if r.alternative.is_some() && !s.outside.is_empty() {
        let switch = keyed_button(ui, area, toggle, None, "Outside stacks");
        switch.widget_info(|| WidgetInfo::labeled(Role::Button, switch.enabled(), toggle));
        if switch.clicked() && fresh(ui) {
            *alt = !*alt;
            ui.ctx().request_discard("Compare outside stacks");
        }
    }
    let o = if *alt {
        r.alternative.as_ref().unwrap()
    } else {
        &r.observed
    };
    line(
        ui,
        at(14.),
        if *alt {
            "Final stacks  ·  Alternative"
        } else {
            "Final stacks  ·  Original"
        },
        21.,
        TEXT,
    );
    let posts = format!(
        "Button {}   ·   Blinds {} / {}   ·   Ante {} each   ·   Paid includes posts and bets before your turn.",
        s.button, s.blinds[0], s.blinds[1], s.uniform_ante
    );
    line(ui, at(48.), posts, 15., MUTED);
    let col = |i: usize, y| {
        pos2(
            a.left() + a.width() * [0., 0.27, 0.39, 0.51, 0.63, 0.76, 0.88][i],
            a.top() + y,
        )
    };
    for (i, title) in [
        "Clockwise",
        "Start",
        "Paid",
        "Fold",
        "Call · Win",
        "Call · Tie",
        "Call · Lose",
    ]
    .into_iter()
    .enumerate()
    {
        line(ui, col(i, 84.), title, 14., MUTED);
    }
    let h = ((a.height() - 258.) / s.remaining as f32).min(34.);
    for (i, seat) in s.table.iter().chain(&s.outside).enumerate() {
        let y = 86. + h * (i + 1) as f32;
        let ink = if i == r.hero { MINT } else { TEXT };
        if i == r.hero {
            ui.painter().rect_filled(
                rect(a.left() - 6., col(0, y).y - h / 2., a.width() + 12., h),
                6,
                WELL,
            );
        }
        let outside = i >= s.table.len();
        let start = if outside && *alt {
            s.alternate_outside.as_ref().unwrap()[i - s.table.len()]
        } else {
            seat.stack
        };
        let suffix = if outside {
            "  ·  outside"
        } else if i == r.hero {
            "  ·  you"
        } else {
            ""
        };
        line(
            ui,
            col(0, y),
            format!("{}{suffix}", seat.id),
            if seat.id.len() > 12 { 12. } else { 15. },
            ink,
        );
        for (j, x) in [
            u64::from(start),
            u64::from(o.fold.committed[i]),
            o.fold.stacks[i],
            o.win.stacks[i],
            o.tie.stacks[i],
            o.loss.stacks[i],
        ]
        .into_iter()
        .enumerate()
        {
            line(ui, col(j + 1, y), x, 15., ink);
        }
    }
    let y = 86. + h * (s.remaining + 1) as f32;
    line(ui, col(0, y), "Your prize units", 17., GOLD);
    for (i, out) in [&o.fold, &o.win, &o.tie, &o.loss].into_iter().enumerate() {
        line(ui, col(i + 3, y), number(out.gross[r.hero], 3), 15., GOLD);
    }
    let mut child = ui.new_child(UiBuilder::new().max_rect(a.with_min_y(col(0, y + 24.).y)));
    let actions = s
        .line
        .iter()
        .map(|p| {
            let action = match p.action {
                Action::Fold => "folds".into(),
                Action::Check => "checks".into(),
                Action::Call => format!("calls (+{})", p.paid),
                Action::RaiseTo(n) => format!("raises to {n} (+{})", p.paid),
            };
            format!("{} {action}", p.seat)
        })
        .collect::<Vec<_>>();
    let bettor = &s.table[r.opponent].id;
    let fold_back = o.fold.uncalled.map_or(0, |(_, n)| n);
    let call_back = o.win.uncalled.map_or(0, |(_, n)| n);
    let refunds = format!(
        "Fold awards {} chips and returns {fold_back} to {bettor}. Calling awards {} and returns {call_back}. Stacks include these returns.",
        r.fold_pot, r.call_pot
    );
    let prizes = s
        .payouts
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(" / ");
    let ladder = format!("Prizes from first place down   {prizes}. Omitted places pay zero.");
    ScrollArea::vertical().show(&mut child, |ui| {
        if !actions.is_empty() {
            ui.label(RichText::new(actions.join("   ·   ")).size(15.));
        }
        ui.label(RichText::new(refunds).size(15.));
        ui.label(RichText::new(ladder).size(15.).color(MUTED));
    });
}

pub(super) fn edit(
    ui: &mut Ui,
    body: Rect,
    text: &mut String,
    error: &mut Option<String>,
) -> Option<Report> {
    panel(ui, body);
    let a = body.shrink(20.);
    let at = |y| a.min + vec2(0., y);
    line(ui, at(12.), "Edit a preflop call", 22., TEXT);
    line(
        ui,
        at(47.),
        "Paste version 1 JSON or edit below. Use 2–6 seats clockwise, up to 10 players in total and at most two raises.",
        15.,
        TEXT,
    );
    line(
        ui,
        at(72.),
        "Stacks start before posts. Raise to the total including your blind, excluding the ante. Paid is the amount added.",
        15.,
        MUTED,
    );
    line(
        ui,
        at(97.),
        "Win, tie and loss must add up to 10,000 (100%). Keep the outside stack count and total unchanged.",
        15.,
        MUTED,
    );
    let area = a.with_min_y(at(120.).y).with_max_y(a.bottom() - 76.);
    ui.painter().rect_filled(area, 8, WELL);
    let id = ui.make_persistent_id("Tournament JSON");
    let mut child = ui.new_child(UiBuilder::new().max_rect(area.shrink(10.)));
    let response = ScrollArea::vertical()
        .show(&mut child, |ui| {
            ui.add(
                TextEdit::multiline(text)
                    .id(id)
                    .font(FontId::monospace(14.))
                    .frame(Frame::NONE)
                    .desired_width(f32::INFINITY)
                    .char_limit(8193)
                    .desired_rows(14),
            )
        })
        .inner;
    ui.ctx()
        .accesskit_node_builder(id, |node| node.set_label("Tournament JSON"));
    outline(ui, area, 8, if response.has_focus() { MINT } else { LINE });
    if response.changed() {
        *error = None;
    }
    if button(
        ui,
        rect(a.right() - 136., a.bottom() - 46., 136., 40.),
        "Use this spot",
        Some(MINT),
    ) && fresh(ui)
    {
        match price(text) {
            Ok(r) => return Some(r),
            Err(e) => *error = Some(e),
        }
    }
    let message = a
        .with_min_y(area.bottom() + 12.)
        .with_max_x(a.right() - 155.);
    if let Some(e) = error {
        paragraph(ui, message, &e, CORAL);
        readout(ui, message, "Call input error", || e.clone());
    } else {
        paragraph(
            ui,
            message,
            "Up to 8 KiB. The existing spot stays intact until this one passes validation.",
            MUTED,
        );
    }
    None
}
