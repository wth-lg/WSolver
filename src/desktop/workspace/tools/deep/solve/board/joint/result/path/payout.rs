use super::*;

pub(super) fn show(
    ui: &Ui,
    area: Rect,
    info: &Info,
    solution: &Solution,
    index: usize,
    case: &mut usize,
    river: Option<Card>,
) {
    let plan = solution.plan();
    let node = plan.tree().node(index).unwrap();
    let pots = node.pots().unwrap();
    let [a, b] = info.seats;
    let fold = node.live_mask().count_ones() == 1;
    let result = if fold {
        format!(
            "{} wins after a fold",
            info.seats[node.live_mask().trailing_zeros() as usize]
        )
    } else if river.is_some() {
        "Showdown".into()
    } else {
        "No more betting".into()
    };
    let top = area.with_max_y(area.top() + 152.);
    ui.painter().rect_filled(top, 14, rgb(16, 51, 52));
    let x = top.left() + 24.;
    let pot = format!("{} bb in the pot", amount(pots.total()));
    heading(ui, pos2(x, top.top() + 26.), &result, 18., MINT);
    heading(ui, pos2(x, top.top() + 67.), &pot, 26., TEXT);
    let refund = if let Some((i, t)) = pots.uncalled {
        format!(
            "{} bb returned to {}   ·   uncalled",
            amount(t),
            info.seats[i]
        )
    } else {
        "All bets matched".into()
    };
    label(ui, pos2(x, top.bottom() - 35.), &refund, 16., TEXT);
    let mut board = info.board.to_vec();
    board.extend(river);
    for (i, &c) in board.iter().rev().enumerate() {
        card(
            ui,
            rect(
                top.right() - 97. - i as f32 * 84.,
                top.top() + 24.,
                74.,
                104.,
            ),
            c,
        );
    }
    readout(ui, top, "final pot", || {
        format!("{result}. {pot}. {refund}. Board {}.", card_names(&board))
    });
    let field = area.with_min_y(top.bottom() + 14.);
    panel(ui, field);
    let body = field.shrink(21.);
    let y = body.top();
    let x = body.left();
    let prompt = if fold {
        "The pot goes to the remaining player. Uncalled chips come back separately."
    } else if river.is_some() {
        "Try a possible outcome. The players’ cards are unknown."
    } else {
        "The river still has to be dealt. Try a possible outcome with the last card unknown."
    };
    label(ui, pos2(x, y + 10.), prompt, 16., TEXT);
    readout(ui, body.with_max_y(y + 24.), "outcome options", || {
        prompt.into()
    });
    let choices = [
        format!("{a} wins"),
        "Split pot".to_owned(),
        format!("{b} wins"),
    ];
    if !fold {
        let width = (body.width() - 16.) / 3.;
        for (i, s) in choices.iter().enumerate() {
            let r = rect(x + i as f32 * (width + 8.), y + 38., width, 39.);
            if button(ui, r, s, (*case == i).then_some(MINT))
                || key(ui, [Key::Num1, Key::Num2, Key::Num3][i])
            {
                *case = i;
                ui.ctx().request_discard("Compare possible payouts");
            }
        }
    }
    let strength = [[1, 0], [0, 0], [0, 1]][*case];
    let settled = node.settle(&strength).unwrap();
    let net = plan.hand_net(index, strength).unwrap();
    let t = y + if fold { 69. } else { 105. };
    let col = |v| x + v * body.width();
    let mut note = if fold {
        "Final payout".to_string()
    } else {
        choices[*case].clone()
    };
    label(ui, pos2(x, t), &note, 15., MUTED);
    for (p, s) in [
        (0.55, "Paid in bb"),
        (0.78, "Received bb"),
        (0.99, "Net bb"),
    ] {
        right(ui, pos2(col(p), t), s, 15., MUTED);
    }
    for (i, who) in info.seats.iter().enumerate() {
        let at = t + 40. + i as f32 * 43.;
        let paid = amount(u64::from(info.chips.paid[i]) + u64::from(node.committed()[i]));
        let back = amount(settled.payouts[i]);
        let gain = format!("{:+.2}", net[i] as f64 / f64::from(info.chips.blind));
        heading(ui, pos2(x, at), who, 17., TEXT);
        right(ui, pos2(col(0.55), at), &paid, 17., TEXT);
        right(ui, pos2(col(0.78), at), &back, 17., TEXT);
        right(
            ui,
            pos2(col(0.99), at),
            &gain,
            17.,
            if net[i] > 0 { MINT } else { TEXT },
        );
        note += &format!(". {who} paid {paid} bb, received {back} bb, net {gain} bb");
    }
    let chips = info.chips;
    let dead = chips.pot - chips.paid.iter().sum::<u32>();
    let help = if !fold && *case == 1 && pots.total() % 2 == 1 {
        let who = info.seats[usize::from(settled.payouts[1] > settled.payouts[0])];
        format!(
            "{who} gets the extra half blind on a split. Earlier folds added {} bb.",
            amount(dead)
        )
    } else {
        format!(
            "Received includes returns. Net counts every street. Earlier folds added {} bb.",
            amount(dead)
        )
    };
    paragraph(ui, body.with_min_y(t + 112.), &help, MUTED);
    readout(ui, body.with_min_y(t - 14.), "payouts", || {
        format!("{note}. {help}")
    });
}
