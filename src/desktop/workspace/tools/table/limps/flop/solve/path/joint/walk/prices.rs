use super::{Decision, FULL, Solution, bb, id, key, verb, wager};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::table::Action;

fn amount(v: f64) -> String {
    if v.abs() < 0.00005 {
        "0.0000 bb".into()
    } else {
        format!("{v:+.4} bb")
    }
}
pub(super) fn show(
    ui: &mut Ui,
    [row, area]: [Rect; 2],
    x: &Solution,
    d: &Decision,
    pair: [u8; 2],
    board: &[u8],
    now: &mut bool,
) -> bool {
    if button(
        ui,
        row.with_min_x(row.right() - 160.),
        "Back to action",
        None,
    ) || key(ui, Key::Escape)
        || key(ui, Key::E)
    {
        return true;
    }
    heading(ui, row.left_center(), "Read the prices", 20., TEXT);
    if button(
        ui,
        rect(row.right() - 451., row.top(), 139., row.height()),
        "Whole hand",
        (!*now).then_some(MINT),
    ) {
        *now = false
    }
    if button(
        ui,
        rect(row.right() - 302., row.top(), 132., row.height()),
        "From now",
        now.then_some(MINT),
    ) {
        *now = true
    }
    let plan = x.plan();
    let node = plan.tree().node(d.node).unwrap();
    let s = node.actor().unwrap();
    let chips = plan.chips();
    let paid = node.committed()[s] + chips.paid[s];
    let cost = wager(node);
    let hand = d.hand(id(pair)).unwrap();
    let net = |v: f64| {
        if *now {
            (v + f64::from(node.committed()[s])) / 2.
        } else {
            (v - f64::from(chips.paid[s])) / 2.
        }
    };
    let acts = [&hand.offers[0], &hand.offers[1]];
    let name = acts.map(|o| verb(o.action, cost));
    let first = acts.map(|o| net(o.played));
    let better = acts.map(|o| net(o.improved));
    let cut = area.left() + area.width() * 0.414;
    let a = area.with_max_x(cut - 7.);
    let b = area.with_min_x(cut + 7.);
    panel(ui, a);
    panel(ui, b);
    let a = a.shrink(21.);
    let b = b.shrink(21.);
    let here = |y| a.min + vec2(0., y);
    let there = |y| b.min + vec2(0., y);
    let title = FULL[d.seat];
    let deposits = format!("{} bb paid so far", bb(paid));
    for (i, &c) in pair.iter().enumerate() {
        card(ui, rect(a.left() + i as f32 * 58., a.top(), 52., 72.), c);
    }
    heading(ui, here(17.) + vec2(126., 0.), title, 18., TEXT);
    label(ui, here(51.) + vec2(126., 0.), &deposits, 15., MUTED);
    let pot = format!(
        "{} bb pot",
        bb(chips.pot + node.committed().iter().sum::<u32>())
    );
    for (i, &c) in board.iter().enumerate() {
        card(
            ui,
            rect(a.left() + 40. * i as f32, here(88.).y, 34., 47.),
            c,
        )
    }
    right(ui, pos2(a.right(), here(112.).y), &pot, 15., MINT);
    let scope = if *now { "From now" } else { "Whole hand" };
    let explanation = if *now && hand.offers[0].action == Action::Fold {
        format!(
            "The {} bb you already put in stays in the pot. For this choice, count only what you can still gain or lose. Folding is zero from here.",
            bb(paid)
        )
    } else if *now {
        format!(
            "The {} bb you already paid stays in the pot. Count what you can still gain or lose. Checking keeps the option to win the pot.",
            bb(paid)
        )
    } else {
        format!(
            "Both prices include the {} bb already paid. A negative result is a loss over the entire hand. The smaller loss can still be the better move.",
            bb(paid)
        )
    };
    heading(ui, here(169.), scope, 23., TEXT);
    let top = a.with_min_y(here(196.).y).with_max_y(here(293.).y);
    paragraph(ui, top, &explanation, TEXT);
    readout(ui, a.with_max_y(top.bottom()), "net basis", || {
        format!(
            "{title}. {}. Board {}. {pot}. {deposits}. {scope}. {explanation}",
            card_names(&pair),
            card_names(board)
        )
    });
    ui.painter()
        .hline(a.x_range(), here(304.).y, Stroke::new(1., LINE));
    let alarm = format!("Turn game gap   ·   {:.4} bb", x.evaluation().gap() / 2.);
    heading(ui, here(330.), &alarm, 16., MINT);
    let gap = "This measures both players’ room to improve across the whole turn game. A single pair can have a larger error. Earlier choices stay fixed.";
    let low = a.with_min_y(here(354.).y);
    paragraph(ui, low, gap, MUTED);
    readout(ui, low, "game question", || format!("{alarm}. {gap}"));
    let heading_text = if hand.reach > 0. {
        "Compare the two moves"
    } else {
        "Off this path   ·   Hypothetical prices"
    };
    heading(ui, there(15.), heading_text, 22., TEXT);
    let play = "Played mix";
    let future = "Best later play";
    let at = |t: f32| b.left() + b.width() * t;
    right(ui, pos2(at(0.62), there(63.).y), play, 14., MUTED);
    right(ui, pos2(b.right(), there(63.).y), future, 14., MUTED);
    readout(ui, b.with_max_y(there(76.).y), "net compare", || {
        heading_text.into()
    });
    for i in 0..2 {
        let r = rect(b.left(), there(86. + 55. * i as f32).y, b.width(), 51.);
        let c = match acts[i].action {
            Action::RaiseTo(_) => GOLD,
            Action::Fold => BLUE,
            _ => MINT,
        };
        let v = amount(first[i]);
        let w = amount(better[i]);
        ui.painter()
            .hline(r.x_range(), r.top(), Stroke::new(1., LINE));
        heading(ui, r.left_center(), &name[i], 17., c);
        right(ui, pos2(at(0.62), r.center().y), &v, 16., TEXT);
        right(ui, r.right_center(), &w, 16., TEXT);
        readout(ui, r, ("explain price", i), || {
            format!("{}. {play} {v}. {future} {w}.", name[i])
        });
    }
    let message = "Played mix follows the trained strategy after this move. Best later play chooses your best reply at every later decision. The opponent keeps playing the same way.";
    let r = b.with_min_y(there(207.).y).with_max_y(there(302.).y);
    paragraph(ui, r, message, MUTED);
    readout(ui, r, "later choices", || message.into());
    let spread = first[1] - first[0];
    let pick = usize::from(spread > 0.);
    let lead = if spread.abs() < 0.00005 {
        "Level at this precision".to_owned()
    } else {
        format!("{} leads by {:.4} bb", name[pick], spread.abs())
    };
    let call = acts[0].action == Action::Fold;
    let tip = if call && spread > 0. && first[1] < 0. {
        "Calling loses less here than folding. Switch to From now to see how much the call recovers."
    } else if call && spread < 0. {
        "Folding gives up what you paid. Calling costs more on average against this range."
    } else {
        "Compare the two moves in the Played mix column. Changing when you start counting leaves the difference unchanged."
    };
    let foot = b.with_min_y(b.bottom() - 143.);
    ui.painter().rect_filled(foot, 10, WELL);
    heading(ui, foot.min + vec2(15., 25.), &lead, 18., MINT);
    paragraph(ui, foot.shrink(15.).with_min_y(foot.top() + 51.), tip, TEXT);
    readout(ui, foot, "move difference", || format!("{lead}. {tip}"));
    false
}
