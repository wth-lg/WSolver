use super::super::pair::Comparison;
use super::*;
use wsolver::postflop::inspect::RiverPrices;

impl Comparison {
    pub(super) fn show(
        &self,
        ui: &mut Ui,
        r: Rect,
        p: &Position,
        d: &Decision,
        index: usize,
    ) -> Option<Move> {
        let (hand, _) = d.hands().nth(index)?;
        let first = p.board[4];
        let (x, y) = (r.left(), r.top());
        for (i, c) in hand.cards.into_iter().enumerate() {
            card(ui, rect(x + i as f32 * 37., y, 32., 43.), c);
        }
        let title = format!(
            "{}   ·   {} and {}",
            SEAT[d.player],
            card_name(first),
            match self {
                Self::Choose => "a second river".to_owned(),
                Self::Read(c, _) => card_name(*c),
            }
        );
        heading(ui, pos2(x + 85., y + 21.), &title, 20., TEXT);
        readout(
            ui,
            rect(x, y, r.width() - 160., 44.),
            "compare hand",
            || format!("{title}, holding {}", card_names(&hand.cards)),
        );
        let body = r.with_min_y(y + 62.);
        let Self::Read(other, load) = self else {
            return choose(ui, body, &p.board, hand.cards);
        };
        let name = if matches!(load, Load::Waiting(_)) {
            "Cancel read"
        } else {
            "Change river"
        };
        let change = keyed_button(
            ui,
            rect(r.right() - 142., y + 3., 142., 37.),
            name,
            None,
            "change river",
        );
        change.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        if change.clicked() {
            return Some(Move::Compare(None));
        }
        match load {
            Load::Waiting(_) => message(
                ui,
                body,
                "Reading both rivers…",
                "Cancel read stops just this comparison.",
            ),
            Load::Done(Err(e)) => {
                let why = match *e {
                    "dealt card has no reached private deal" => {
                        "No pair of hands reaching the river can leave this card in the deck"
                    }
                    reason => reason.trim_end_matches('.'),
                };
                message(
                    ui,
                    body,
                    "Comparison unavailable",
                    &format!("{why}. Try another river or go back to choose a different hand."),
                );
            }
            Load::Done(Ok(pair)) => {
                let mut content = child(ui, body, "two rivers");
                content.style_mut().override_font_id = Some(FontId::proportional(15.));
                ScrollArea::vertical().show(&mut content, |ui| results(ui, pair, first, *other));
            }
        }
        None
    }
}

fn choose(ui: &Ui, r: Rect, board: &[u8], hand: [u8; 2]) -> Option<Move> {
    message(
        ui,
        r.with_max_y(r.top() + 90.),
        "Choose the second river",
        "The first river, board and your two cards are unavailable. We’ll check whether the same hand reaches this decision on your new river.",
    );
    let w = r.width() / 13.;
    let h = ((r.height() - 98.) / 4.).min(72.);
    for suit in 0..4 {
        for rank in (0..13).rev() {
            let c = rank * 4 + suit;
            let tile = rect(
                r.left() + f32::from(12 - rank) * w,
                r.top() + 98. + f32::from(suit) * h,
                w - 6.,
                h - 7.,
            );
            if board.contains(&c) || hand.contains(&c) {
                ui.painter().text(
                    tile.center(),
                    Align2::CENTER_CENTER,
                    card_name(c),
                    bold(14.),
                    MUTED,
                );
                continue;
            }
            let b = keyed_button(ui, tile, &card_name(c), None, ("second river", c));
            b.widget_info(|| {
                WidgetInfo::labeled(
                    Role::Button,
                    true,
                    format!("Compare with {}", card_names(&[c])),
                )
            });
            if b.clicked() {
                return Some(Move::Compare(Some(c)));
            }
        }
    }
    None
}

fn summary(ui: &mut Ui, row: &RiverPrices, river: u8) {
    Frame::new()
        .fill(WELL)
        .corner_radius(8)
        .inner_margin(10.)
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                let (_, tile) = ui.allocate_space(vec2(36., 50.));
                card(ui, tile, river);
                ui.add_space(3.);
                ui.vertical(|ui| {
                    let best = row.actions.iter().map(|a| a.frequency).fold(0., f32::max);
                    let mut top = row.actions.iter().filter(|a| a.frequency == best);
                    let first = top.next().unwrap();
                    let name = if top.next().is_some() {
                        "Tied".into()
                    } else {
                        action_name(first.action, row.paid_on_river)
                    };
                    let weight = row.hand.joint_probability;
                    let share = if weight < 0.01 {
                        format!("{}%", decision::ev(weight * 100.))
                    } else {
                        chance(weight)
                    };
                    ui.label(
                        RichText::new(format!(
                            "{}   ·   {share} of starting deals",
                            card_name(river)
                        ))
                        .color(MUTED)
                        .size(14.),
                    );
                    ui.label(
                        RichText::new(format!("{name}   {}", chance(f64::from(best))))
                            .font(bold(17.))
                            .color(MINT),
                    );
                });
            });
        });
}

fn results(ui: &mut Ui, pair: &[RiverPrices; 2], first: u8, second: u8) {
    let [a, b] = pair;
    ui.label("Most frequent move with this hand on each river");
    ui.columns(2, |columns| {
        summary(&mut columns[0], a, first);
        summary(&mut columns[1], b, second);
    });
    ui.add_space(8.);
    let [left, right] = [first, second].map(card_name);
    let width = ui.available_width() - 48.;
    let widths = [0.19, 0.10, 0.13, 0.145, 0.13, 0.145, 0.16].map(|v| v * width);
    Grid::new("river prices")
        .min_col_width(0.)
        .spacing([8., 6.])
        .show(ui, |ui| {
            for (w, s) in widths.into_iter().zip([
                "Move".into(),
                "Add (bb)".into(),
                format!("{left} mix"),
                format!("{left} EV"),
                format!("{right} mix"),
                format!("{right} EV"),
                "EV change".into(),
            ]) {
                ui.add_sized(
                    [w, 24.],
                    Label::new(RichText::new(s).color(MUTED).size(14.)).wrap(),
                );
            }
            ui.end_row();
            for (x, y) in a.actions.iter().zip(&b.actions) {
                let av = x.values.expect("validated river prices").profile;
                let bv = y.values.expect("validated river prices").profile;
                let delta = bv - av;
                let color = if delta > 0. {
                    MINT
                } else if delta < 0. {
                    CORAL
                } else {
                    TEXT
                };
                let signed = |v: f64| {
                    if v > 0. {
                        format!("+{}", decision::ev(v))
                    } else {
                        decision::ev(v)
                    }
                };
                let cells = [
                    action_name(x.action, a.paid_on_river),
                    chips(x.payment),
                    chance(x.frequency.into()),
                    signed(av),
                    chance(y.frequency.into()),
                    signed(bv),
                    signed(delta),
                ];
                for (i, (w, s)) in widths.into_iter().zip(cells).enumerate() {
                    ui.add_sized(
                        [w, 32.],
                        Label::new(RichText::new(s).color(if i == 6 { color } else { TEXT }))
                            .wrap(),
                    );
                }
                ui.end_row();
            }
        });
    ui.separator();
    ui.label(format!("Net EV follows measured play in bb since the turn, including {} bb already paid and what you add now. Change uses unrounded EV on {right} minus EV on {left}.", chips(a.paid_total)));
    ui.label(RichText::new("Deal share includes this exact hand, river and all moves so far. Mix is how often this hand takes each move once here.").color(MUTED).size(14.));
    if pair.iter().any(|row| row.hand.locked) {
        ui.colored_label(GOLD, "Locked strategy. These prices are comparisons only.");
    }
    if pair
        .iter()
        .flat_map(|row| &row.actions)
        .any(|a| a.values.is_some_and(|v| v.profile_fallback))
    {
        ui.colored_label(GOLD, "Some later moves use an untrained equal mix.");
    }
}
