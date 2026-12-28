//! One fixed example. Each group of three bets has one bluff and two stronger hands.
use super::*;

pub(super) const BET: i32 = 20;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Choice {
    Fold,
    Call,
}

pub(super) fn play(
    ui: &mut Ui,
    r: Rect,
    back: Rect,
    next: Rect,
    step: &mut Step,
    answer: Option<Choice>,
) {
    let p = r.min;
    if button(ui, back, "Back", None) {
        *step = Step::Price(Some(Answer::Third));
        return;
    }
    if let Some(choice) = answer {
        result(ui, r, choice);
        if button(ui, back.translate(vec2(104., 0.)), "Try again", None) {
            *step = Step::Play(None);
        }
        if button(
            ui,
            next.translate(vec2(-168., 0.)),
            "How to read Study",
            None,
        ) {
            *step = Step::Study(Some(choice));
        }
        if button(ui, next, "Finish lesson", Some(MINT)) {
            ui.close();
        }
        return;
    }

    let title = "Same queens, bigger bet";
    let prompt = "They bet 20 bb into 10 bb. Assume they bet one bluff with threes for every two bets with kings. No ties or rake.";
    heading(ui, p + vec2(0., 18.), title, 24., TEXT);
    paragraph(ui, rect(p.x, p.y + 47., r.width(), 52.), prompt, TEXT);
    readout(ui, r.with_max_y(p.y + 98.), "new price", || {
        format!("{title}. {prompt}")
    });
    ledger(ui, r, BET);
    let question = "Would you call with queens?";
    let hint = "Your queens beat 1 bet in 3. Compare that win rate with the share of the final pot you’d pay.";
    heading(ui, p + vec2(0., 205.), question, 20., TEXT);
    paragraph(ui, r.with_min_y(p.y + 230.), hint, TEXT);
    readout(ui, rect(p.x, p.y + 185., r.width(), 94.), "play", || {
        format!("{question} {hint}")
    });
    for (i, (name, choice)) in [("Fold", Choice::Fold), ("Call 20 bb", Choice::Call)]
        .into_iter()
        .enumerate()
    {
        if button(
            ui,
            rect(p.x + i as f32 * 232., p.y + 292., 220., 54.),
            name,
            None,
        ) {
            *step = Step::Play(Some(choice));
        }
    }
}

fn result(ui: &Ui, r: Rect, choice: Choice) {
    let p = r.min;
    let (title, color) = match choice {
        Choice::Fold => ("You folded  ·  Good choice", MINT),
        Choice::Call => ("You called  ·  Folding saves chips", GOLD),
    };
    let why = "A call costs 20 bb for a final pot of 50 bb. You need 20 ÷ 50 = 40% to break even. Your queens win only 1 time in 3.";
    let loss = "One win earns 30 bb. Two losses cost 40 bb. That’s a loss of 10 bb over three calls, or about 3.33 bb per call versus folding.";
    heading(ui, p + vec2(0., 18.), title, 23., color);
    paragraph(ui, rect(p.x, p.y + 45., r.width(), 52.), why, TEXT);
    paragraph(ui, rect(p.x, p.y + 101., r.width(), 60.), loss, TEXT);
    let feedback = ui.interact(
        r.with_max_y(p.y + 164.),
        ui.make_persistent_id("decision"),
        Sense::hover(),
    );
    feedback
        .widget_info(|| WidgetInfo::labeled(Role::Status, true, format!("{title}. {why} {loss}")));
    ui.ctx()
        .accesskit_node_builder(feedback.id, |node| node.set_live(accesskit::Live::Polite));

    let caption = "One bluff in three bets into a 10 bb pot";
    heading(ui, p + vec2(0., 184.), caption, 16., TEXT);
    readout(
        ui,
        rect(p.x, p.y + 167., r.width(), 32.),
        "comparison",
        || caption.into(),
    );
    for (x, text) in [
        (0., "Bet"),
        (88., "Win rate needed"),
        (236., "Call vs fold (avg.)"),
        (364., "Best move"),
    ] {
        label(ui, p + vec2(x, 220.), text, 13., MUTED);
    }
    for (i, bet) in [5, 10, BET].into_iter().enumerate() {
        let row = rect(p.x, p.y + 237. + i as f32 * 41., r.width(), 40.);
        let final_pot = 10 + 2 * bet;
        // Compare exact totals over three calls before rounding the average.
        let net = final_pot - 3 * bet;
        let (best, color) = match net.cmp(&0) {
            std::cmp::Ordering::Greater => ("Call", MINT),
            std::cmp::Ordering::Equal => ("Either", TEXT),
            std::cmp::Ordering::Less => ("Fold", GOLD),
        };
        let rate = if net == 0 {
            "1 in 3".into()
        } else {
            format!("{}%", 100 * bet / final_pot)
        };
        let gain = if net == 0 {
            "0 bb".into()
        } else {
            format!("{:+.2} bb", net as f64 / 3.)
        };
        let amount = format!("{bet} bb");
        let pos = row.left_center();
        ui.painter()
            .hline(row.x_range(), row.top(), Stroke::new(1., LINE));
        label(ui, pos, &amount, 15., TEXT);
        label(ui, pos + vec2(88., 0.), &rate, 15., TEXT);
        heading(ui, pos + vec2(236., 0.), &gain, 15., color);
        heading(ui, pos + vec2(364., 0.), best, 15., color);
        readout(ui, row, ("bet", bet), || {
            format!(
                "Bet {amount}. Need {rate} to break even. Call versus fold {gain}. Best move, {best}."
            )
        });
    }
}
