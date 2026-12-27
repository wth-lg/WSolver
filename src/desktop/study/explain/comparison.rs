use super::*;
use chop_solver::cards::card_name;
use wsolver::equity::features;

pub(super) struct View {
    other: usize,
    job: EquityJob,
    picking: Option<usize>,
    descriptions: [String; 2],
}

impl View {
    pub(super) fn new(ctx: &Context, study: &Study, (index, selected): (usize, usize)) -> Self {
        let node = &study.decisions[index];
        let same = &node.cells[node.hands[selected].cell()].indices;
        let other = same
            .iter()
            .copied()
            .find(|&i| i != selected)
            .unwrap_or((selected + 1) % node.hands.len());
        Self {
            other,
            job: EquityJob::start(ctx, study, index, other),
            picking: None,
            descriptions: [selected, other].map(|i| describe(study, &node.hands[i])),
        }
    }

    pub(super) fn show(
        &mut self,
        ui: &Ui,
        p: Pos2,
        study: &Study,
        (index, selected): (usize, usize),
        primary: &EquityJob,
    ) {
        let node = &study.decisions[index];
        let met = target_met(study);
        let status = if met {
            "Target met"
        } else {
            "Provisional · Target missed"
        };
        let coverage = if node.missing_ev > 0. {
            "Partial range  ·  "
        } else {
            ""
        };
        right(
            ui,
            p + vec2(730., -34.),
            format!(
                "{coverage}{status}   ·   Gap {} of pot",
                percent(study.gap / 100.)
            ),
            14.,
            if met { MUTED } else { GOLD },
        );
        if let Some(cell) = &mut self.picking {
            if let Some(i) = picker(ui, p, node, cell, selected, self.other) {
                self.picking = None;
                if i != self.other {
                    self.other = i;
                    self.descriptions[1] = describe(study, &node.hands[i]);
                    self.job = EquityJob::start(ui.ctx(), study, index, i);
                }
                ui.ctx().request_discard("Return to hand comparison");
            }
            return;
        }
        self.job.poll(ui.ctx());
        let call = call_price(study, index);
        header(ui, p, &study.board, node, call.as_ref());
        if node.hands.len() > 2
            && button(
                ui,
                rect(p.x + 712., p.y + 6., 134., 38.),
                "Change hand",
                None,
            )
        {
            self.picking = Some(node.hands[self.other].cell());
            ui.ctx().request_discard("Pick a hand");
        }
        let hands = [&node.hands[selected], &node.hands[self.other]];
        let names = hands.map(name);
        for (i, job) in [primary, &self.job].into_iter().enumerate() {
            let r = rect(p.x + i as f32 * 430., p.y + 66., 416., 174.);
            let (title, color) = if i == 0 {
                ("Study hand", MINT)
            } else {
                ("Other hand", GOLD)
            };
            ui.painter().rect_filled(r, 12, WELL);
            for (j, &c) in hands[i].cards.iter().enumerate() {
                card(
                    ui,
                    rect(r.left() + 16. + 51. * j as f32, r.top() + 14., 45., 64.),
                    c,
                );
            }
            heading(ui, r.min + vec2(128., 26.), &names[i], 21., color);
            right(ui, r.right_top() + vec2(-16., 26.), title, 14., MUTED);
            paragraph(
                ui,
                r.shrink(16.)
                    .with_min_x(r.left() + 128.)
                    .with_min_y(r.top() + 46.),
                &self.descriptions[i],
                TEXT,
            );
            showdown(ui, r, job.answer.as_ref());
        }
        table(ui, p + vec2(0., 254.), node, hands, &names);
        if node.actions.len() == 2 {
            let note = comparison_tip(call, &names, [primary, &self.job]);
            label(ui, p + vec2(16., 416.), note, 15., TEXT);
        }
        label(
            ui,
            p + vec2(0., 465.),
            "Equity counts wins and half of ties with no more bets. Your cards can rule out opposing hands.",
            15.,
            TEXT,
        );
        paragraph(
            ui,
            rect(p.x, p.y + 486., 846., 40.),
            "Frequency is how often the model takes an action. EV is the average net payoff from the start of this street. A positive difference means a higher EV for the Study hand on that action. Small leads can change with more solving.",
            MUTED,
        );
    }
}

fn comparison_tip(call: Option<CallPrice>, names: &[String; 2], jobs: [&EquityJob; 2]) -> String {
    let Some(price) = call else {
        return "A bet can win when the opponent folds, even with low equity. Compare the betting frequencies.".into();
    };
    if !price.ends_betting {
        return "Later bets can change the payoff. Compare the call and fold EVs for each hand."
            .into();
    }
    let [Some(Ok(a)), Some(Ok(b))] = jobs.map(|job| job.answer.as_ref()) else {
        return "Calling ends betting. Compare each hand’s equity with the break-even share."
            .into();
    };
    let relation = |odds: &Odds| {
        let equity = odds.outcome.equity();
        if percent(equity) == percent(price.share) {
            "at about"
        } else if equity > price.share {
            "above"
        } else {
            "below"
        }
    };
    format!(
        "{} is {} the break-even share.   {} is {} the break-even share.",
        names[0],
        relation(a),
        names[1],
        relation(b)
    )
}

fn header(ui: &Ui, p: Pos2, board: &[Card], node: &Decision, call: Option<&CallPrice>) {
    for (i, &c) in board.iter().enumerate() {
        card(ui, rect(p.x + 42. * i as f32, p.y, 36., 50.), c);
    }
    let last = node.path.last().map_or("First to act", |(_, s)| s.as_str());
    heading(
        ui,
        p + vec2(222., 12.),
        format!("{}   ·   {last}", node.position),
        17.,
        TEXT,
    );
    let price = if let Some(call) = call {
        let when = if call.ends_betting {
            "to break even"
        } else {
            "if betting ended"
        };
        format!(
            "Call {} bb into {} bb   ·   {} {when}",
            display_chips(call.cost),
            display_chips(node.pot),
            percent(call.share)
        )
    } else {
        format!("Pot {} bb   ·   Checking is free", display_chips(node.pot))
    };
    ui.painter().text(
        p + vec2(222., 38.),
        Align2::LEFT_CENTER,
        &price,
        fit(ui, &price, 15., 476.),
        MUTED,
    );
}

fn name(hand: &Hand) -> String {
    hand.cards.map(card_name).concat()
}

fn describe(study: &Study, hand: &Hand) -> String {
    let Ok(made) = features::describe(&study.board, hand.cards) else {
        return "Description unavailable".into();
    };
    let draw = match (made.draws.straight != 0, made.draws.flush != 0) {
        (true, true) => "Straight and flush draws",
        (true, false) => "Straight draw",
        (false, true) => "Flush draw",
        _ => return made.label().into(),
    };
    format!("{}   ·   {draw}", made.label())
}

fn showdown(ui: &Ui, r: Rect, answer: Option<&Result<Odds, String>>) {
    let inner = r.shrink(16.);
    let y = r.top() + 111.;
    ui.painter()
        .hline(inner.x_range(), y - 21., Stroke::new(1., LINE));
    let odds = match answer {
        Some(Ok(odds)) => odds,
        other => {
            let message = if let Some(Err(e)) = other {
                e.as_str()
            } else {
                "Counting legal outcomes…"
            };
            paragraph(ui, inner.with_min_y(y - 6.), message, MUTED);
            return;
        }
    };
    let o = odds.outcome;
    heading(
        ui,
        pos2(inner.left(), y),
        format!("Equity   {}", percent(o.equity())),
        19.,
        TEXT,
    );
    let suffix = if odds.hands == 1 { "" } else { "s" };
    right(
        ui,
        pos2(inner.right(), y),
        format!("{} opponent hand{suffix}", odds.hands),
        14.,
        MUTED,
    );
    for (i, (title, value)) in [("Win", o.win), ("Tie", o.tie), ("Lose", o.loss)]
        .into_iter()
        .enumerate()
    {
        label(
            ui,
            pos2(inner.left() + 129. * i as f32, y + 34.),
            format!("{title}  {}", percent(value)),
            14.,
            TEXT,
        );
    }
}

fn table(ui: &Ui, p: Pos2, node: &Decision, hands: [&Hand; 2], names: &[String; 2]) {
    let r = Rect::from_min_size(p, vec2(846., 190.));
    ui.painter().rect_filled(r, 12, WELL);
    heading(ui, p + vec2(16., 20.), "Action", 14., MUTED);
    for (i, name) in names.iter().enumerate() {
        let x = 264. + i as f32 * 246.;
        right(
            ui,
            p + vec2(x, 20.),
            format!("{name} frequency"),
            14.,
            if i == 0 { MINT } else { GOLD },
        );
        right(ui, p + vec2(x + 104., 20.), "EV (bb)", 14., MUTED);
    }
    right(
        ui,
        p + vec2(830., 20.),
        format!("EV · {} − {} (bb)", names[0], names[1]),
        14.,
        TEXT,
    );
    let step = ((r.height() - 40.) / node.actions.len() as f32).min(49.);
    for (i, a) in node.actions.iter().enumerate() {
        let (title, color) = action(a, i);
        let y = p.y + 37. + step * (i as f32 + 0.5);
        let render = |x, align, s: &str, w, color| {
            ui.painter()
                .text(pos2(p.x + x, y), align, s, fit(ui, s, 15., w), color);
        };
        render(16., Align2::LEFT_CENTER, &title, 108., color);
        for (j, hand) in hands.iter().enumerate() {
            let x = 264. + j as f32 * 246.;
            let f = hand.frequency[i];
            render(x, Align2::RIGHT_CENTER, &percent(f.into()), 110., TEXT);
            render(
                x + 104.,
                Align2::RIGHT_CENTER,
                &delta(hand.ev[i]),
                96.,
                TEXT,
            );
            let bar = rect(p.x + x - 110., y + 10., 110., 3.);
            ui.painter().rect_filled(bar, 2, LINE);
            ui.painter()
                .rect_filled(bar.with_max_x(bar.left() + f * bar.width()), 2, color);
        }
        let diff = f64::from(hands[0].ev[i]) - f64::from(hands[1].ev[i]);
        render(830., Align2::RIGHT_CENTER, &delta(diff), 178., TEXT);
    }
}

fn picker(
    ui: &Ui,
    p: Pos2,
    node: &Decision,
    cell: &mut usize,
    selected: usize,
    current: usize,
) -> Option<usize> {
    heading(ui, p + vec2(0., 20.), "Choose the other hand", 23., TEXT);
    if button(ui, rect(p.x + 746., p.y, 100., 36.), "Cancel", None) {
        return Some(current);
    }
    let grid = rect(p.x, p.y + 59., 458., 465.);
    if let Some(i) = hand_grid(ui, grid, node, *cell) {
        *cell = node.hands[i].cell();
        ui.ctx().request_discard("Choose suits");
    }
    let x = p.x + 486.;
    heading(
        ui,
        pos2(x, p.y + 81.),
        format!("{}   ·   Pick the suits", class(*cell)),
        19.,
        TEXT,
    );
    for (n, &i) in node.cells[*cell].indices.iter().enumerate() {
        let tile = rect(
            x + (n % 3) as f32 * 122.,
            p.y + 117. + (n / 3) as f32 * 52.,
            114.,
            42.,
        );
        let title = name(&node.hands[i]);
        if i == selected {
            label(
                ui,
                tile.left_center(),
                format!("{title} · Study"),
                14.,
                MUTED,
            );
        } else if button(ui, tile, &title, (i == current).then_some(GOLD)) {
            return Some(i);
        }
    }
    paragraph(
        ui,
        rect(x, p.y + 350., 356., 120.),
        format!(
            "Choose a colored square, then pick a hand. Only live hands with action values are available. Your Study hand ({}) stays fixed.",
            name(&node.hands[selected])
        ),
        MUTED,
    );
    None
}
