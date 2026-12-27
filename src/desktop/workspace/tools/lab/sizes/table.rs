use super::*;

fn request(row: &Row) -> String {
    row.percent
        .map_or_else(|| "Current".into(), |p| format!("{p}%"))
}

fn choices(row: &Row) -> String {
    row.choices
        .iter()
        .enumerate()
        .map(|(i, a)| action_with(a, i, chips).0)
        .collect::<Vec<_>>()
        .join(" · ")
}

fn failure(issue: &Issue) -> &str {
    match issue {
        Issue::Budget => "Total time limit reached",
        Issue::Cancelled => "Cancelled",
        Issue::Failed(msg) => msg,
    }
}

pub(super) fn show(ui: &mut Ui, r: Rect, report: &Report) -> Option<usize> {
    let seat = report.seat as usize;
    let name = ["OOP", "IP"][seat];
    let (title, tint) = match report.verdict {
        Verdict::Incomplete => ("Incomplete · no preference".into(), GOLD),
        Verdict::Equivalent => ("All requests give the current menu".into(), TEXT),
        Verdict::Overlap => ("No clear lead · intervals too close".into(), BLUE),
        Verdict::Separated(i) => {
            let row = &report.rows[i];
            let leader = match row.choices.as_slice() {
                [_, bet] => action_with(bet, 1, chips).0,
                _ => "Current menu".into(),
            };
            (format!("{leader} leads among these menus"), MINT)
        }
    };
    heading(ui, r.min + vec2(0., 12.), title, 18., tint);
    right(
        ui,
        r.right_top() + vec2(0., 12.),
        format!("{:.3} s", report.seconds),
        14.,
        MUTED,
    );
    let x = r.left();
    let target = r.right() - 148.;
    let ev = format!("{name} EV");
    for (left, title) in [
        (x + 8., "Request"),
        (x + 95., "Legal openings"),
        (x + 224., &ev),
        (x + 311., "Approx. value (bb)"),
        (target, "Target / gap"),
    ] {
        label(ui, pos2(left, r.top() + 45.), title, 13., MUTED);
    }
    let mut low = f64::INFINITY;
    let mut high = f64::NEG_INFINITY;
    for m in report
        .rows
        .iter()
        .filter_map(|row| row.result.as_ref().ok())
    {
        low = low.min(m.lower).min(m.progress.ev[seat]);
        high = high.max(m.upper).max(m.progress.ev[seat]);
    }
    let list = r.with_min_y(r.top() + 61.).with_max_y(r.bottom() - 52.);
    let height = (list.height() / 5.).floor().clamp(48., 64.);
    let mut child = ui.new_child(UiBuilder::new().max_rect(list));
    child.shrink_clip_rect(list);
    child.spacing_mut().item_spacing.y = 0.;
    child.spacing_mut().scroll.floating = false;
    child.spacing_mut().scroll.bar_width = 6.;
    let mut detail = None;
    ScrollArea::vertical()
        .id_salt("Size results")
        .auto_shrink([false, false])
        .show_rows(&mut child, height, report.rows.len(), |ui, visible| {
            for i in visible {
                let row = &report.rows[i];
                let (_, tile) = ui.allocate_space(vec2(list.width() - 8., height));
                let ui = &mut ui.new_child(UiBuilder::new().id_salt(i).max_rect(tile));
                let y = tile.center().y;
                let leader = report.verdict == Verdict::Separated(row.same_as.unwrap_or(i));
                let color = if leader {
                    MINT
                } else if i == 0 {
                    BLUE
                } else {
                    TEXT
                };
                if i % 2 == 0 {
                    ui.painter().rect_filled(tile, 6, WELL);
                }
                let mut title = request(row);
                if title.len() > 10 {
                    title = format!("Size {i}");
                }
                let mut top = y;
                if row.same_as.is_some() {
                    top -= 9.;
                    label(ui, pos2(x + 8., y + 10.), "Reused", 13., MUTED);
                }
                heading(ui, pos2(x + 8., top), title, 14., color);
                if row.choices.len() > 2 {
                    label(
                        ui,
                        pos2(x + 95., y),
                        format!("Check + {} bets", row.choices.len() - 1),
                        14.,
                        TEXT,
                    );
                } else {
                    for (j, a) in row.choices.iter().enumerate() {
                        let (s, c) = action_with(a, j, chips);
                        label(ui, pos2(x + 95., y - 9. + 19. * j as f32), s, 14., c);
                    }
                }
                match &row.result {
                    Ok(m) => {
                        let p = m.progress;
                        let v = p.ev[seat];
                        heading(ui, pos2(x + 224., y), number(v, 5), 14., color);
                        let left = x + 316.;
                        let end = target - 16.;
                        let scale = |n| {
                            if high > low {
                                ((n - low) / (high - low)) as f32
                            } else {
                                0.5
                            }
                        };
                        let tick = |n| pos2(lerp(left..=end, scale(n)), y - 9.);
                        ui.painter()
                            .hline(left..=end, y - 9., Stroke::new(2., LINE));
                        ui.painter()
                            .line_segment([tick(m.lower), tick(m.upper)], Stroke::new(5., BLUE));
                        ui.painter().circle_filled(tick(v), 4., color);
                        label(
                            ui,
                            pos2(x + 311., y + 10.),
                            format!("{} – {}", number(m.lower, 5), number(m.upper, 5)),
                            12.,
                            TEXT,
                        );
                        let (state, c) = match m.stopped {
                            Stop::Target => ("Met", MINT),
                            Stop::Iterations => ("Round cap", GOLD),
                            Stop::Deadline => ("Time cap", GOLD),
                        };
                        label(ui, pos2(target, y - 9.), state, 14., c);
                        label(
                            ui,
                            pos2(target, y + 10.),
                            format!("{}%", number(p.exploitability_pct, 5)),
                            12.,
                            MUTED,
                        );
                    }
                    Err(issue) => {
                        label(ui, pos2(x + 224., y - 9.), "Unmeasured", 14., GOLD);
                        let msg: String = failure(issue).chars().take(40).collect();
                        label(ui, pos2(x + 224., y + 10.), msg, 12., MUTED);
                    }
                }
                if button(ui, rect(r.right() - 65., y - 15., 54., 30.), "View", None) {
                    detail = Some(i);
                }
            }
        });
    label(
        ui,
        r.left_bottom() + vec2(0., -32.),
        format!("Dots show {name} EV from the start. Lines span the approximate value interval."),
        14.,
        TEXT,
    );
    label(
        ui,
        r.left_bottom() + vec2(0., -9.),
        format!(
            "A lead must clear every other menu by {} bb. View a row to try it.",
            number(report.tolerance, 6)
        ),
        14.,
        MUTED,
    );
    detail
}

pub(super) fn details(ctx: &Context, report: &Report, i: usize) -> (bool, bool) {
    let row = &report.rows[i];
    let seat = report.seat as usize;
    let name = ["OOP", "IP"][seat];
    let mut load = false;
    let frame = Frame::new().fill(PANEL).inner_margin(24).corner_radius(15);
    let modal=Modal::new(Id::unique("Size detail")).frame(frame).show(ctx,|ui| {
        ui.set_width(510.);
        ui.spacing_mut().item_spacing.y=9.;
        ui.heading(format!("{name} opening   ·   {}",request(row)));
        ScrollArea::vertical().max_height(405.).show(ui,|ui| {
            if i!=0 && !report.rows[0].choices.is_empty(){
                ui.label(format!("Current (bb)    {}",choices(&report.rows[0])));
            }
            if !row.choices.is_empty(){ui.colored_label(MINT,format!("This game (bb)    {}",choices(row)));}
            if let Some(j)=row.same_as {
                ui.label(format!("Same legal game as {}. Its result was reused.",request(&report.rows[j])));
            }
            ui.separator();
            match &row.result {
                Ok(m)=>{
                    let p=m.progress;
                    let v=p.ev[seat];
                    ui.heading(format!("{name} EV from the start    {} bb",number(v,8)));
                    if i!=0 && let Ok(reference)=&report.rows[0].result {
                        ui.label(format!("Change in profile EV from current    {:+.8} bb",v-reference.progress.ev[seat]));
                    }
                    ui.label(format!("Approximate value    {} to {} bb",number(m.lower,8),number(m.upper,8)));
                    ui.label("The low end is the pot minus the other player's best response. The high end is your best response. Both use the measured strategies and finite precision.");
                    let stop=match m.stopped{
                        Stop::Target=>"Target met",
                        Stop::Iterations=>"Round cap · target missed",
                        Stop::Deadline=>"Time cap · target missed",
                    };
                    ui.colored_label(if m.stopped==Stop::Target{MINT}else{GOLD},format!("{stop}    ·    Gap {}% of pot    ·    {} rounds",number(p.exploitability_pct,7),p.iterations));
                    ui.label(format!("{:.3} s at measurement    ·    {} learned    ·    {} logical estimate",p.seconds,bytes(m.payload_bytes),bytes(m.estimated_bytes)));
                    ui.label("The estimate excludes process overhead. Run this menu again in Solver lab to inspect individual hands. Study stays unchanged.");
                }
                Err(issue)=>{ui.colored_label(GOLD,format!("Unmeasured · {}",failure(issue)));}
            }
        });
        ui.horizontal(|ui|{
            if row.result.is_ok() && ui.button("Use in single solve").clicked(){load=true;}
            if ui.button("Close").clicked(){ui.close();}
        });
    });
    (modal.should_close() || load, load)
}
