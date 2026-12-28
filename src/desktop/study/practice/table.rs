use super::*;

pub(super) fn show(ui: &Ui, r: Rect, study: &Study, index: usize, hand: &Hand, rules: &str) {
    let node = &study.decisions[index];
    let tree = study.solved.tree();
    let native = &tree.decisions()[index];
    let hero = native.player;
    // Decision::new converts calls to a price. The opponent's last action
    // still records the exact street total, even after several raises.
    let price = node
        .actions
        .iter()
        .find(|a| a.kind == Kind::Call)
        .map_or(0., |a| a.amount);
    let street = ["Flop", "Turn", "River"][study.board.len() - 3];
    let mut trail = street.to_string();
    let mut behind = tree.spot().stack;
    let mut parent = &tree.decisions()[0];
    for ((child, _), key) in node.path.iter().zip(&native.line) {
        let step = parent.choice(key).expect("validated study path");
        let actor = ["OOP", "IP"][parent.player];
        let (name, _) = move_label(&step.action, step.column);
        trail.push_str(&format!("    ›    {actor} {name}"));
        behind = tree.spot().stack - step.action.amount;
        parent = &tree.decisions()[*child];
    }
    if !rules.is_empty() {
        trail.push_str(&format!("     ·     {rules}"));
    }
    let p = ui.painter();
    let x = r.center().x;
    p.text(
        pos2(x, r.top() + 12.),
        Align2::CENTER_CENTER,
        &trail,
        fit(ui, &trail, 15., r.width()),
        MUTED,
    );

    let scale = (r.height() / 342.).clamp(0.9, 1.25);
    let top = r.top() + 67. * scale;
    let bottom = r.bottom() - 48. * scale;
    let w = (r.width() - 20.).min(840. * scale);
    let felt = rect(x - w / 2., top, w, bottom - top);
    let radius = (felt.height() / 2.).min(220.) as u8;
    p.rect_filled(felt.translate(vec2(0., 5.)), radius, BG);
    p.rect_filled(felt, radius, rgb(39, 53, 69));
    outline(ui, felt, radius, rgb(65, 83, 99));
    p.rect_filled(felt.shrink(8.), radius - 8, rgb(14, 45, 51));
    p.rect_filled(felt.shrink(12.), radius - 12, rgb(22, 69, 70));
    outline(ui, felt.shrink(20.), radius - 20, rgb(57, 105, 102));

    let opponent = Rect::from_center_size(pos2(x, top), vec2(260., 59.) * scale);
    seat(ui, opponent, hero == 0, false);
    for i in 0..2 {
        let card = Rect::from_center_size(
            opponent.left_center() + vec2(27. + i as f32 * 36., 0.) * scale,
            vec2(31., 43.) * scale,
        );
        p.rect_filled(card, 4, rgb(46, 75, 121));
        outline(ui, card, 4, rgb(159, 190, 233));
        outline(ui, card.shrink(3.), 3, rgb(94, 133, 187));
        let center = card.center();
        p.add(Shape::convex_polygon(
            vec![
                center + vec2(0., -9.),
                center + vec2(7., 0.),
                center + vec2(0., 9.),
                center - vec2(7., 0.),
            ],
            rgb(148, 183, 225),
            Stroke::NONE,
        ));
    }
    let pos = opponent.left_center() + vec2(95. * scale, -11.);
    heading(
        ui,
        pos,
        format!("Opponent   ·   {}", ["IP", "OOP"][hero]),
        16.,
        TEXT,
    );
    label(
        ui,
        pos + vec2(0., 23.),
        format!("{} bb behind", display_chips(behind)),
        14.,
        MUTED,
    );

    let center = felt.center();
    let pot = format!("Pot  {} bb", display_chips(node.pot));
    let font = fit(ui, &pot, 18., w * 0.45);
    let width = p.layout_no_wrap(pot.clone(), font.clone(), TEXT).size().x;
    let at = center - vec2(width * 0.5 - 17., 44. * scale);
    chips_icon(p, at - vec2(24., 0.));
    p.text(at, Align2::LEFT_CENTER, pot, font, TEXT);
    let count = study.board.len() as f32;
    for (i, &c) in study.board.iter().enumerate() {
        let offset = i as f32 - (count - 1.) * 0.5;
        card(
            ui,
            Rect::from_center_size(
                center + vec2(59. * offset, 17.) * scale,
                vec2(51., 71.) * scale,
            ),
            c,
        );
    }

    let you = Rect::from_center_size(pos2(x, bottom), vec2(494., 70.) * scale);
    seat(ui, you, hero == 1, true);
    let pos = you.left_center() + vec2(18., -12.);
    heading(
        ui,
        pos,
        format!("You   ·   {}", ["OOP", "IP"][hero]),
        17.,
        MINT,
    );
    label(
        ui,
        pos + vec2(0., 25.),
        format!("{} bb behind", display_chips(node.behind)),
        14.,
        TEXT,
    );
    let right_x = you.right() - 18.;
    right(ui, pos2(right_x, bottom - 12.), node.position, 14., MUTED);
    let price = if price > 0. {
        format!("{} bb to call", display_chips(price))
    } else {
        "Free to check".into()
    };
    p.text(
        pos2(right_x, bottom + 13.),
        Align2::RIGHT_CENTER,
        &price,
        fit(ui, &price, 16., 155. * scale),
        TEXT,
    );
    for (i, &c) in hand.cards.iter().enumerate() {
        let center = you.center() + vec2((i as f32 - 0.5) * 70. * scale, 0.);
        card(
            ui,
            Rect::from_center_size(center, vec2(62., 88.) * scale),
            c,
        );
    }
}

fn seat(ui: &Ui, r: Rect, dealer: bool, hero: bool) {
    let p = ui.painter();
    p.rect_filled(r.translate(vec2(0., 4.)), 14, Color32::from_black_alpha(60));
    p.rect_filled(r, 14, WELL);
    outline(ui, r, 14, if hero { MINT } else { rgb(77, 98, 117) });
    if dealer {
        let at = r.left_center() - vec2(24., 0.);
        p.circle_filled(at, 15., GOLD);
        p.circle_stroke(at, 12., Stroke::new(1., rgb(170, 109, 50)));
        p.text(at, Align2::CENTER_CENTER, "D", bold(15.), INK);
    }
}

fn chips_icon(p: &Painter, at: Pos2) {
    for (offset, n, color) in [(-6., 3, MINT), (6., 2, GOLD)] {
        for i in 0..n {
            let center = at + vec2(offset, 6. - 5. * i as f32);
            p.add(Shape::ellipse_filled(center, vec2(9., 5.), INK));
            p.add(Shape::ellipse_filled(center, vec2(8., 4.), color));
            p.add(Shape::ellipse_stroke(
                center,
                vec2(5., 2.),
                Stroke::new(1., Color32::from_black_alpha(110)),
            ));
        }
    }
}
