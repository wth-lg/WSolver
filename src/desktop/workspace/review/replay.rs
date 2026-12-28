use super::*;
use history::{Action, Disclosure, Kind, review::Reason};

#[derive(Default, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Cursor {
    pub street: usize,
    pub action: usize,
}

impl Cursor {
    pub fn at(d: &Decision) -> Self {
        Self {
            street: d.street as usize,
            action: d.line.len(),
        }
    }
}

// A truncated name alone may identify several players at a larger table.
fn seat_name(hand: &Hand, seat: u8, name: &str) -> String {
    if hand.players.len() > 2 {
        format!("{seat} · {name}")
    } else {
        name.to_owned()
    }
}

// An all-in can leave no gradeable decision to supply the street setup.
// Use only the opening action and chips paid before this street.
fn heads_up_start(hand: &Hand, frame: &history::Frame) -> Option<(u8, u8, i64)> {
    let oop = frame.actions.first()?.seat;
    let mut live = hand.players.iter().filter(|p| {
        p.folded_on
            .is_none_or(|street| street as usize >= frame.street as usize)
    });
    let (a, b) = (live.next()?, live.next()?);
    if live.next().is_some() {
        return None;
    }
    let stack = |p: &history::Player| {
        let paid = hand.streets[..frame.street as usize]
            .iter()
            .flat_map(|s| &s.actions)
            .filter(|action| action.seat == p.seat)
            .map(|action| action.amount)
            .sum::<i64>();
        p.stack - paid
    };
    let ip = if a.seat == oop { b.seat } else { a.seat };
    Some((oop, ip, stack(a).min(stack(b))))
}

pub(super) fn show(
    ui: &mut Ui,
    r: Rect,
    hand: &Hand,
    review: &Review,
    cursor: Cursor,
    reveal: &mut bool,
) -> Cursor {
    let frame = &hand.streets[cursor.street];
    let current = frame.actions.get(cursor.action);
    let x = r.left();
    let y = r.top();
    let w = r.width();
    let mut next = cursor;
    let choices = &review.decisions;
    let index = choices.partition_point(|d| Cursor::at(d) < cursor);
    let decision = choices.get(index).filter(|d| Cursor::at(d) == cursor);
    let title = if decision.is_some() {
        format!("Decision {} of {}", index + 1, choices.len())
    } else {
        "Hand replay".into()
    };
    heading(ui, pos2(x, y + 16.), &title, 20., TEXT);
    readout(ui, rect(x, y, w - 160., 32.), "decision", || title.clone());
    let previous = choices.iter().rev().find(|d| Cursor::at(d) < cursor);
    let following = choices.iter().find(|d| Cursor::at(d) > cursor);
    for (i, (name, d)) in [("Previous", previous), ("Next", following)]
        .into_iter()
        .enumerate()
    {
        let b = rect(r.right() - 153. + i as f32 * 80., y, 73., 32.);
        if let Some(d) = d {
            if button(ui, b, name, None) {
                next = Cursor::at(d);
            }
        } else {
            ui.painter().text(
                b.center(),
                Align2::CENTER_CENTER,
                name,
                bold(14.),
                rgb(96, 114, 138),
            );
        }
    }
    let step = (w + 5.) / 4.;
    for (i, name) in ["Preflop", "Flop", "Turn", "River"].into_iter().enumerate() {
        let b = rect(x + i as f32 * step, y + 49., step - 5., 31.);
        if i < hand.streets.len() {
            if button(ui, b, name, (cursor.street == i).then_some(MINT)) {
                next = choices
                    .iter()
                    .find(|d| d.street as usize == i)
                    .map(Cursor::at)
                    .unwrap_or(Cursor {
                        street: i,
                        action: 0,
                    });
            }
        } else {
            ui.painter().text(
                b.center(),
                Align2::CENTER_CENTER,
                name,
                bold(14.),
                rgb(96, 114, 138),
            );
        }
    }
    let step = ((w - 18.) / 7.).min(65.);
    let h = step * 1.24;
    let hero_x = r.right() - step * 2. + 5.;
    label(ui, pos2(x, y + 104.), "Board", 14., MUTED);
    let street_setup = review.decisions.iter().find(|d| d.street == frame.street);
    let finish = review
        .omissions
        .iter()
        .any(|o| o.street == frame.street && o.reason == Reason::EffectiveAllIn);
    let start = finish.then(|| heads_up_start(hand, frame)).flatten();
    let oop = street_setup
        .map(|d| d.oop.seat)
        .or_else(|| start.map(|s| s.0));
    let role = match oop {
        Some(seat) if hand.hero == Some(seat) => "You · OOP",
        Some(_) => "You · IP",
        None => "Your cards",
    };
    label(ui, pos2(hero_x, y + 104.), role, 14., MUTED);
    let hole = hero_cards(hand);
    for i in 0..7 {
        let (left, c) = if i < 5 {
            (
                x + i as f32 * step,
                frame.board.get(i).and_then(|s| parse_card(s).ok()),
            )
        } else {
            (hero_x + (i - 5) as f32 * step, hole.map(|pair| pair[i - 5]))
        };
        let b = rect(left, y + 120., step - 5., h);
        if let Some(c) = c {
            card(ui, b, c);
            readout(ui, b, ("replay card", i), || {
                let owner = if i < 5 { "Board" } else { role };
                format!("{owner} · {}", card_names(&[c]))
            });
        } else {
            ui.painter().rect_filled(b, 7, WELL);
            outline(ui, b, 7, LINE);
        }
    }
    let y = y + 138. + h;
    let pot = current.map_or(frame.pot_start, |a| a.pot_before);
    let price = current.and_then(|a| a.to_call);
    let bb = |cents: i64| {
        if frame.street != Street::Preflop {
            return chips(cents as f32 / hand.big_blind as f32);
        }
        // Even a u32-cent blind needs at most ten decimals to distinguish adjacent cents.
        let value = format!("{:.10}", cents as f64 / hand.big_blind as f64);
        value.trim_end_matches('0').trim_end_matches('.').to_owned()
    };
    let mut stats = [
        ("Pot before", Some(bb(pot))),
        ("To call", price.map(bb)),
        (
            "Effective stack",
            street_setup
                .map(|d| chips(d.stack_start_bb as f32))
                .or_else(|| start.map(|(_, _, stack)| bb(stack))),
        ),
    ];
    let wager;
    if frame.street != Street::Preflop
        && let Some(a) = current.filter(|a| matches!(a.kind, Kind::Bet))
    {
        wager = if hand.hero == Some(a.seat) {
            "Your bet".to_owned()
        } else {
            format!("Seat {} bet", a.seat)
        };
        stats[1] = (&wager, Some(bb(a.amount)));
    }
    let returned = |a: &Action| {
        hand.players.len() > 2
            && matches!(a.kind, Kind::Return)
            && frame.actions.iter().any(|step| step.all_in)
    };
    if let Some(a) = current.filter(|a| returned(a)) {
        stats[1] = ("Pot change", Some(bb(a.amount)));
        stats[2] = ("Pot after", Some(bb(a.pot_after)));
    }
    ui.painter().rect_filled(rect(x, y, w, 64.), 9, WELL);
    for (i, (name, value)) in stats.into_iter().enumerate() {
        let p = pos2(x + 11. + i as f32 * w / 3., y + 17.);
        label(ui, p, name, 14., MUTED);
        let text = value.map_or("—".into(), |n| format!("{n} bb"));
        let color = if i == 0 { MINT } else { TEXT };
        let cell = rect(p.x, p.y + 14., w / 3. - 16., 24.);
        let number = ui.painter().layout_no_wrap(text.clone(), bold(17.), color);
        if number.size().x <= cell.width() {
            ui.painter().galley(
                cell.left_center() - vec2(0., number.size().y / 2.),
                number,
                color,
            );
        } else {
            fit(ui, cell, &text, 14., color);
        }
        readout(ui, cell, ("stat", i), || format!("{name} {text}"));
    }
    ui.interact(rect(x,y,w,64.), ui.make_persistent_id("street stats"), Sense::hover())
        .on_hover_text(format!("Amounts in big blinds. Effective stack is the smaller stack at street start.\nPot at street start ${:.2} · Pot before this action ${:.2}", frame.pot_start as f64 / 100.,pot as f64 / 100.));
    let y = y + 88.;
    heading(
        ui,
        pos2(x, y),
        format!("{:?} actions", frame.street),
        16.,
        TEXT,
    );
    right(ui, pos2(r.right(), y), "Pot after · bb", 14., MUTED);
    let mut list = r.with_min_y(y + 18.).with_max_y(r.bottom() - 57.);
    if frame.street == Street::Preflop
        && let Some(a) = current
    {
        let bridge = r.with_min_y(r.bottom() - 98.).with_max_y(r.bottom() - 47.);
        list.set_bottom(bridge.top() - 7.);
        let text = describe_in(a, |n| format!("{} bb", bb(n)));
        let verb = if a.amount < 0 { "Returned" } else { "Paid now" };
        let cents = a.amount.abs();
        let cash = format!("{verb} ${}.{:02}", cents / 100, cents % 100);
        ui.painter().rect_filled(bridge, 8, WELL);
        for (left, title, value) in [
            (x + 10., "Replay · bb", text),
            (bridge.center().x + 10., "Hand receipt · USD", cash),
        ] {
            fit(
                ui,
                rect(left, bridge.top() + 3., w / 2. - 17., 22.),
                title,
                14.,
                MUTED,
            );
            fit(
                ui,
                rect(left, bridge.top() + 24., w / 2. - 17., 23.),
                &value,
                16.,
                TEXT,
            );
        }
    } else {
        fit(
            ui,
            rect(x + w * 0.39, y - 11., w * 0.26, 22.),
            "Replay · bb",
            14.,
            MUTED,
        );
    }
    if frame.actions.is_empty() {
        paragraph(ui, list, "All-in runout. Betting is complete.", MUTED);
    } else {
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt(("timeline", cursor.street))
                .max_rect(list),
        );
        child.shrink_clip_rect(list);
        ScrollArea::vertical().stick_to_bottom(true).show_rows(
            &mut child,
            35.,
            cursor.action + 1,
            |ui, rows| {
                for i in rows {
                    let a = &frame.actions[i];
                    let (_, row) = ui.allocate_space(vec2(list.width() - 8., 35.));
                    let b = hit(ui, row, ("action", i));
                    let active = i == cursor.action;
                    if b.clicked() {
                        next.action = i;
                    }
                    if active || b.hovered() {
                        ui.painter().rect_filled(
                            row,
                            7,
                            if active { rgb(29, 59, 65) } else { WELL },
                        );
                    }
                    let player = hand.players.iter().find(|p| p.seat == a.seat).unwrap();
                    let mine = Some(a.seat) == hand.hero;
                    let col = if mine { MINT } else { TEXT };
                    let c = row.center().y;
                    let start = row.left() + 11.;
                    let who = if mine { "You" } else { &player.name };
                    let who = seat_name(hand, a.seat, who);
                    fit(
                        ui,
                        rect(start, row.top(), w * 0.28 - 12., row.height()),
                        &who,
                        14.,
                        col,
                    );
                    let text = if returned(a) {
                        format!("Returned +{} bb", bb(-a.amount))
                    } else {
                        describe_in(a, |n| format!("{} bb", bb(n)))
                    };
                    let pot = bb(a.pot_after);
                    let amount =
                        ui.painter()
                            .layout_no_wrap(pot.clone(), FontId::proportional(14.), col);
                    let left = row.right() - 6. - amount.size().x;
                    fit(
                        ui,
                        row.with_min_x(x + w * 0.29).with_max_x(left - 8.),
                        &text,
                        14.,
                        col,
                    );
                    ui.painter()
                        .galley(pos2(left, c - amount.size().y / 2.), amount, col);
                    selection(ui, &b, active, || {
                        format!("{who} · {text} · Pot after {pot} bb")
                    });
                    b.on_hover_text(format!(
                        "Seat {} · {} · {}\nPot ${:.2} → ${:.2}",
                        a.seat,
                        player.name,
                        text,
                        a.pot_before as f64 / 100.,
                        a.pot_after as f64 / 100.
                    ));
                }
            },
        );
    }
    let y = r.bottom() - 37.;
    if cursor != Cursor::default() && button(ui, rect(x, y, 68., 37.), "Back", None) {
        if cursor.action > 0 {
            next.action -= 1;
        } else {
            next.street -= 1;
            next.action = hand.streets[next.street].actions.len().saturating_sub(1);
        }
    }
    if (cursor.action + 1 < frame.actions.len() || cursor.street + 1 < hand.streets.len())
        && button(ui, rect(x + 75., y, 105., 37.), "Step forward", None)
    {
        if cursor.action + 1 < frame.actions.len() {
            next.action += 1;
        } else {
            next.street += 1;
            next.action = 0;
        }
    }
    if button(
        ui,
        rect(r.right() - 123., y, 123., 37.),
        "Reveal result",
        None,
    ) {
        *reveal = true;
    }
    if *reveal {
        *reveal = !settlement(ui.ctx(), hand);
    }
    next
}

pub(super) fn describe(a: &Action, blind: i64) -> String {
    describe_in(a, |n| format!("{} bb", chips(n as f32 / blind as f32)))
}

pub(super) fn describe_in(a: &Action, units: impl Fn(i64) -> String) -> String {
    let amount = units(a.amount.abs());
    let mut text = match a.kind {
        Kind::SmallBlind => format!("Small blind {amount}"),
        Kind::BigBlind => format!("Big blind {amount}"),
        Kind::Bet => format!("Bet {amount}"),
        Kind::Call => format!("Call {amount}"),
        Kind::Raise { to } => format!("Raise to {}", units(to)),
        Kind::Fold => "Fold".into(),
        Kind::Check => "Check".into(),
        Kind::Return => format!("Return {amount}"),
    };
    if a.all_in {
        text.push_str(" · all-in");
    }
    text
}

pub(super) fn seats(
    ui: &mut Ui,
    r: Rect,
    hand: &Hand,
    frame: &history::Frame,
    reason: Option<Reason>,
) {
    let explanation;
    let message = match reason {
        _ if frame.actions.is_empty() => {
            "Betting is complete. Step through the board or reveal the result."
        }
        Some(Reason::NoPostflop) => {
            "This hand ended preflop. Choose a hand that reached the flop to grade a decision."
        }
        Some(Reason::NoDealtHero) => "The history has no dealt hero cards to grade.",
        Some(Reason::HeroFolded) => "You folded before this street.",
        Some(Reason::MultiwayAtStreetStart) => {
            "More than two players started this street. Grading requires a street that started heads-up."
        }
        Some(Reason::EffectiveAllIn) => {
            let (oop, ip, stack) =
                heads_up_start(hand, frame).expect("all-in on a heads-up street");
            let first = &frame.actions[0];
            let bb = |n| chips(n as f32 / hand.big_blind as f32);
            let limit = if matches!(first.kind, Kind::Bet) && first.amount > stack {
                format!(
                    "Seat {ip} has only {} bb to match the {} bb bet.",
                    bb(stack),
                    bb(first.amount)
                )
            } else {
                format!("The smaller stack is {} bb.", bb(stack))
            };
            explanation = format!(
                "Seat {oop} acts first (OOP) · Seat {ip} acts last (IP)\n{limit} All-in grades require a hand dealt heads-up."
            );
            &explanation
        }
        Some(Reason::MissingPrice) => "The recorded price is missing.",
        Some(Reason::RaiseLimit) => "This sequence exceeds the raise limit.",
        None => "Choose one of your heads-up actions to analyze it.",
    };
    paragraph(ui, r, message, MUTED);
    if reason == Some(Reason::EffectiveAllIn) {
        readout(ui, r.with_max_y(r.top() + 80.), "grade limit", || {
            message.to_owned()
        });
    }
    let x = r.left();
    let y = r.top() + 95.;
    heading(ui, pos2(x, y), "Starting stacks", 16., TEXT);
    right(
        ui,
        pos2(r.right(), y),
        format!("Button · Seat {}", hand.button),
        13.,
        MUTED,
    );
    for (i, player) in hand.players.iter().enumerate() {
        let y = y + 36. + 34. * i as f32;
        let mine = Some(player.seat) == hand.hero;
        let color = if mine { MINT } else { TEXT };
        let seat = format!(
            "{}  ·  {}{}",
            player.seat,
            if mine { "You · " } else { "" },
            player.name
        );
        fit(
            ui,
            rect(x, y - 13., r.width() - 105., 26.),
            &seat,
            14.,
            color,
        );
        right(
            ui,
            pos2(r.right(), y),
            format!("${:.2}", player.stack as f64 / 100.),
            14.,
            color,
        );
    }
}

fn settlement(ctx: &Context, hand: &Hand) -> bool {
    let modal = Modal::new(Id::unique("hand result"))
        .frame(Frame::new().fill(PANEL).inner_margin(22).corner_radius(14))
        .show(ctx, |ui| {
            let (_, r) = ui.allocate_space(vec2(500., 220. + hand.players.len() as f32 * 31.));
            let p = r.min;
            heading(ui, p + vec2(0., 12.), "Hand result", 21., TEXT);
            let amounts = format!(
                "Pot ${:.2}  ·  Rake ${:.2}",
                hand.total_pot as f64 / 100.,
                hand.rake as f64 / 100.
            );
            right(ui, r.right_top() + vec2(0., 12.), &amounts, 14., MUTED);
            let payout = format!("Paid out ${:.2}", hand.net_pot() as f64 / 100.);
            right(ui, r.right_top() + vec2(0., 54.), &payout, 16., TEXT);
            let fee = if hand.jackpot_fee > 0 {
                let fee = format!("Jackpot fee ${:.2}", hand.jackpot_fee as f64 / 100.);
                right(ui, r.right_top() + vec2(0., 80.), &fee, 14., MUTED);
                format!("{fee}. ")
            } else {
                String::new()
            };
            for (i, s) in hand.streets.last().unwrap().board.iter().enumerate() {
                card(
                    ui,
                    rect(p.x + i as f32 * 43., p.y + 42., 37., 50.),
                    parse_card(s).unwrap(),
                );
            }
            let mut actions = hand.streets.iter().flat_map(|s| &s.actions);
            let mut returns = actions.clone().filter(|a| matches!(a.kind, Kind::Return));
            let returned = returns.clone().map(|a| -a.amount).sum::<i64>() as f64 / 100.;
            let credit = if hand.players.len() > 2
                && let Some(a) = returns.next()
                && actions.any(|a| a.all_in)
            {
                format!("Returned +${returned:.2} to seat {}", a.seat)
            } else {
                format!("Returned ${returned:.2}")
            };
            let receipt = format!(
                "Recorded  ·  {} dealt  ·  ${:.2} / ${:.2}  ·  {credit}",
                hand.players.len(),
                hand.small_blind as f64 / 100.,
                hand.big_blind as f64 / 100.,
            );
            fit(
                ui,
                rect(p.x, p.y + 104., r.width(), 24.),
                &receipt,
                14.,
                MUTED,
            );
            readout(ui, rect(p.x, p.y, r.width(), 24.), "recorded pot", || {
                format!("Hand result. {amounts}. {fee}{payout}. {credit}")
            });
            for (i, player) in hand.players.iter().enumerate() {
                let y = p.y + 151. + i as f32 * 31.;
                let mine = Some(player.seat) == hand.hero;
                let name = seat_name(hand, player.seat, &player.name);
                fit(
                    ui,
                    rect(p.x, y - 14., 180., 28.),
                    &name,
                    15.,
                    if mine { MINT } else { TEXT },
                );
                if let Some([a, b]) = &player.cards
                    && (mine || player.disclosure == Disclosure::Shown)
                {
                    combo(
                        ui,
                        rect(p.x + 200., y - 14., 60., 28.),
                        [parse_card(a).unwrap(), parse_card(b).unwrap()],
                    );
                }
                let result = if player.collected > 0 {
                    format!("Collected ${:.2}", player.collected as f64 / 100.)
                } else if player.folded_on.is_some() {
                    "Folded".into()
                } else {
                    "No payout".into()
                };
                right(ui, pos2(r.right(), y), &result, 14., TEXT);
                readout(
                    ui,
                    rect(r.right() - 180., y - 14., 180., 28.),
                    ("award", i),
                    || format!("{name}. {result}"),
                );
            }
            if let Some(net) = hand.hero_net
                && let Some(hero) = hand.players.iter().find(|p| Some(p.seat) == hand.hero)
            {
                let title = format!("Your net  {:+.2} USD", net as f64 / 100.);
                let breakdown = format!(
                    "Collected ${:.2}  −  paid in ${:.2} after returns",
                    hero.collected as f64 / 100.,
                    hero.invested as f64 / 100.,
                );
                let row = rect(p.x, r.bottom() - 53., r.width() - 125., 53.);
                heading(
                    ui,
                    row.min + vec2(0., 12.),
                    &title,
                    16.,
                    results::color(net as f64),
                );
                fit(ui, row.with_min_y(row.top() + 24.), &breakdown, 14., MUTED);
                readout(ui, row, "net detail", || format!("{title}. {breakdown}"));
            }
            button(
                ui,
                rect(r.right() - 110., r.bottom() - 35., 110., 35.),
                "Close",
                None,
            )
        });
    modal.inner || modal.should_close()
}
