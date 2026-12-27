use super::*;

pub(super) fn show(ui: &Ui, r: Rect, v: &View<'_>) {
    let p = ui.painter();
    let scale = (r.height() / 382.).clamp(1., 1.22);
    let center = r.center();
    let felt = r.shrink2(vec2(0., 49. * scale));
    let radius = (felt.height() * 0.5) as u8;
    p.rect_filled(felt.translate(vec2(0., 5.)), radius, BG);
    p.rect_filled(felt, radius, rgb(40, 56, 72));
    outline(ui, felt, radius, rgb(65, 83, 99));
    p.rect_filled(felt.shrink(9.), radius - 9, rgb(13, 45, 52));
    p.rect_filled(felt.shrink(13.), radius - 13, rgb(21, 69, 71));
    outline(ui, felt.shrink(23.), radius - 23, rgb(53, 103, 103));
    let pot = format!("Pot   {} bb", display_chips(v.pot));
    centered(ui, center - vec2(0., 48. * scale), &pot, 20., TEXT);
    for (i, &c) in v.board.iter().enumerate() {
        let x = (i as f32 - (v.board.len() - 1) as f32 / 2.) * 64.;
        card(
            ui,
            Rect::from_center_size(center + vec2(x, 18.) * scale, vec2(55., 77.) * scale),
            c,
        );
    }

    for you in [false, true] {
        let player = if you { v.hero } else { 1 - v.hero };
        let active = matches!(
            (you, v.phase),
            (true, Phase::Hero) | (false, Phase::Opponent)
        );
        let y = if you { felt.bottom() } else { felt.top() };
        let seat = Rect::from_center_size(pos2(center.x, y), vec2(454., 74.) * scale);
        p.rect_filled(
            seat.translate(vec2(0., 3.)),
            13,
            Color32::from_black_alpha(60),
        );
        p.rect_filled(seat, 13, WELL);
        outline(ui, seat, 13, if active { MINT } else { rgb(77, 98, 117) });
        let pos = seat.left_center() + vec2(16., -13.);
        let who = if you { "You" } else { "Opponent" };
        let label_text = format!("{who}  ·  {}", ["OOP", "IP"][player]);
        heading(ui, pos, label_text, 16., if you { MINT } else { TEXT });
        let stack = format!("{} bb behind", display_chips(v.behind[player]));
        p.text(
            pos + vec2(0., 25.),
            Align2::LEFT_CENTER,
            &stack,
            fit(ui, &stack, 14., 139. * scale),
            MUTED,
        );
        let end = seat.right_center() - vec2(16., 13.);
        right(
            ui,
            end,
            ["Out of position", "In position"][player],
            14.,
            MUTED,
        );
        let status = match v.phase {
            Phase::Fold { folder } if folder == player => "Folded".into(),
            Phase::Showdown { .. } => "Showdown".into(),
            _ if active && v.price > 0. => format!("{} bb to call", display_chips(v.price)),
            _ if active => "Free to check".into(),
            _ if v.behind[player] == 0. => "All-in".into(),
            Phase::Fold { .. } => "Won pot".into(),
            Phase::Stopped(_) => "Play stopped".into(),
            Phase::NextStreet => "Street closed".into(),
            _ => "Waiting".into(),
        };
        ui.painter().text(
            end + vec2(0., 25.),
            Align2::RIGHT_CENTER,
            &status,
            fit(ui, &status, 15., 139. * scale),
            TEXT,
        );
        for i in 0..2 {
            let slot = Rect::from_center_size(
                seat.center() + vec2((i as f32 - 0.5) * 65. * scale, 0.),
                vec2(58., 82.) * scale,
            );
            if you {
                card(ui, slot, v.cards[i]);
            } else if let Phase::Showdown { opponent, .. } = v.phase {
                card(ui, slot, opponent[i]);
            } else {
                p.rect_filled(slot, 7, rgb(40, 68, 108));
                outline(ui, slot, 7, rgb(140, 174, 217));
                outline(ui, slot.shrink(5.), 4, rgb(88, 124, 170));
                let c = slot.center();
                let diamond = [vec2(0., -12.), vec2(9., 0.), vec2(0., 12.), vec2(-9., 0.)];
                p.add(Shape::convex_polygon(
                    diamond.map(|d| c + d).to_vec(),
                    rgb(121, 159, 210),
                    Stroke::NONE,
                ));
            }
        }
    }
}

pub(super) fn line(ui: &mut Ui, r: Rect, v: &View<'_>, prior: usize) {
    ui.painter().rect_filled(r, 13, WELL);
    let body = r.shrink(17.);
    heading(ui, body.min + vec2(0., 10.), "Action line", 17., TEXT);
    right(ui, body.right_top() + vec2(0., 10.), "bb", 14., MUTED);
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt("line")
            .max_rect(body.with_min_y(body.top() + 32.)),
    );
    child.spacing_mut().item_spacing.y = 0.;
    ScrollArea::vertical()
        .stick_to_bottom(true)
        .show(&mut child, |ui| {
            let first = v.history.first().map_or(v.board.len(), |a| a.board_len);
            let mut count = 0;
            for street in first..=v.board.len() {
                let (_, row) = ui.allocate_space(vec2(ui.available_width(), 31.));
                let title = ["Flop", "Turn", "River"][street - 3];
                heading(ui, row.left_center(), title, 14., GOLD);
                ui.painter().hline(
                    row.left() + 56. ..=row.right(),
                    row.center().y,
                    Stroke::new(1., LINE),
                );
                if street > first {
                    card(
                        ui,
                        rect(row.right() - 20., row.top() + 2., 19., 26.),
                        v.board[street - 1],
                    );
                }
                let mut paid = [0.; 2];
                for step in v.history.iter().filter(|a| a.board_len == street) {
                    let player = step.player;
                    let action = priced(step.action, step.action.amount - paid[player]);
                    paid[player] = step.action.amount;
                    let (name, _) = move_label(&action, 0);
                    let (_, row) = ui.allocate_space(vec2(ui.available_width(), 28.));
                    if player == v.hero {
                        heading(ui, row.left_center(), "You", 14., MINT);
                    } else {
                        label(ui, row.left_center(), "Opponent", 14., MUTED);
                    }
                    ui.painter().text(
                        row.right_center(),
                        Align2::RIGHT_CENTER,
                        &name,
                        fit(ui, &name, 14., row.width() - 80.),
                        TEXT,
                    );
                    count += 1;
                    if count == prior {
                        let (_, row) = ui.allocate_space(vec2(ui.available_width(), 30.));
                        label(ui, row.left_center(), "Play starts here", 13., BLUE);
                        ui.painter().hline(
                            row.left() + 109. ..=row.right(),
                            row.center().y,
                            Stroke::new(1., LINE),
                        );
                    }
                }
            }
            if matches!(v.phase, Phase::Hero | Phase::Opponent) {
                let (_, row) = ui.allocate_space(vec2(ui.available_width(), 31.));
                let turn = if v.phase == Phase::Hero {
                    "You to act"
                } else {
                    "Opponent to act"
                };
                label(ui, row.left_center(), turn, 14., MUTED);
            }
        });
}
