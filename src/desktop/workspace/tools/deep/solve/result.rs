use super::{Answer, Spot, amount, seat, title};
use crate::desktop::paint::*;
use eframe::egui::*;
use wsolver::table::Action as Move;

pub(super) fn percent(v: f64) -> String {
    if v > 0. && v < 0.00005 {
        "<0.01%".into()
    } else if (0.99995..1.).contains(&v) {
        ">99.99%".into()
    } else {
        format!("{:.2}%", 100. * v)
    }
}
pub(super) fn price(net: f64) -> String {
    if net.abs() < 0.00005 {
        "0.0000".into()
    } else {
        format!("{net:+.4}")
    }
}

pub(super) fn show(ui: &Ui, head: Rect, b: Rect, spot: &Spot, a: &Answer) {
    heading(ui, head.left_center(), "Preflop reply", 20., TEXT);
    let p = spot.pos();
    let s = a.decision.actor;
    let paid = p.bets()[s] + spot.game.ante;
    let x = b.left() + b.width() * 0.34;
    let left = b.with_max_x(x - 6.);
    let table = b.with_min_x(x + 6.);
    panel(ui, left);
    panel(ui, table);
    let info = left.shrink(19.);
    let row = &a.decision.classes[a.selection];
    let (cards, values) = super::grid::data(a, a.selection);
    let pos = |y| info.min + vec2(0., y);
    for (i, c) in cards.into_iter().enumerate() {
        card(
            ui,
            rect(info.left() + i as f32 * 55., info.top(), 49., 68.),
            c,
        );
    }
    let pot = format!("Pot {} bb", amount(spot.pot(p)));
    let who = seat(spot.game.stacks.len(), s);
    right(ui, info.right_top() + vec2(0., 20.), who, 15., TEXT);
    right(ui, info.right_top() + vec2(0., 48.), &pot, 15., MUTED);
    readout(
        ui,
        info.with_max_y(info.top() + 77.),
        "preflop hero",
        || format!("Preflop reply. {who}. {}. {pot}.", card_names(&cards)),
    );
    let mix = row.strategy();
    let popular = mix.and_then(|m| m.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)));
    let desc = |i: usize| {
        let choice = a.decision.actions[i];
        let cost = p.play(s, choice).unwrap().bets()[s] - p.bets()[s];
        title(choice, cost)
    };
    let headline = popular.map_or_else(
        || "No measured strategy".into(),
        |(i, v)| format!("{}   {}", desc(i), percent(*v)),
    );
    let worst = (0..a.decision.actions.len())
        .filter_map(|i| values.fallback(i))
        .fold(0., f64::max);
    let preview = spot.line.is_empty() && a.profile.options().batches <= 64;
    let caution = preview || row.updates < 8 || worst >= 0.01;
    heading(
        ui,
        pos(99.),
        &headline,
        19.,
        if caution { GOLD } else { MINT },
    );
    let visits = format!("{} visits across {} batches", row.visits, row.updates);
    label(ui, pos(127.), &visits, 14., MUTED);
    let note=match popular{
       Some(_) if preview=>"Opening preview. Early frequencies can change sharply. Choose more batches in Solve options before using these prices.".into(),
       Some(_) if row.updates<8=>"This hand has fewer than eight updates. Its mix may change sharply. Try more batches in Solve options.".into(),
       Some(_) if worst>=0.01=>{
           let action=(0..a.decision.actions.len()).max_by(|&j,&k|values.fallback(j).unwrap().total_cmp(&values.fallback(k).unwrap())).unwrap();
           format!("{} used untrained replies on {} of deals. The price can change as later players learn. Try more batches.",desc(action),percent(worst))
       }
       Some((i,_)) if i>0 && a.decision.actions[0]==Move::Fold=>{
           let v=values.difference(i,0).unwrap();
           let cost=if paid==0{"You have no chips in yet. Both price columns agree.".into()}else{format!("You already paid {} bb. Folding gives that up.",amount(paid))};
           format!("{} changes your return by {} bb compared with folding. {cost}",desc(i),price(v.mean/2.))
       },
       Some(_) if paid==0=>"You have no chips in yet. Folding costs nothing. Both price columns include the cost of your next move.".into(),
       Some(_)=>format!("From here ignores the {} bb already in the pot from your stack. Whole hand counts it. The cost of each choice is included.",amount(paid)),
       None=>"The solver did not observe this starting hand here. The prices below test each action without recommending a mix.".into(),
    };
    paragraph(
        ui,
        info.with_min_y(pos(154.).y).with_max_y(pos(264.).y),
        &note,
        TEXT,
    );
    readout(
        ui,
        info.with_min_y(pos(82.).y).with_max_y(pos(265.).y),
        "preflop explanation",
        || format!("{headline}. {visits}. {note}"),
    );
    let box_r = info.with_min_y(pos(271.).y);
    ui.painter().rect_filled(box_r, 10, WELL);
    let inner = box_r.shrink(13.);
    let rule = super::options::name(a.profile.options().rule);
    let title = format!(
        "{rule}   ·   {} solve{}",
        a.stages.len(),
        if a.stages.len() == 1 { "" } else { "s" }
    );
    heading(ui, inner.min + vec2(0., 10.), &title, 15., TEXT);
    let first = if spot.line.is_empty() {
        "Each pair of cards starts equally likely. Repricing keeps the strategy fixed.".into()
    } else {
        format!(
            "Unseen hands used equal choices for up to {:.3}% of an earlier move.",
            100. * a.fallback
        )
    };
    let detail = format!("{first}\n\nPlayers check to showdown after preflop. No rake.");
    paragraph(ui, inner.with_min_y(inner.top() + 31.), &detail, MUTED);
    readout(ui, box_r, "preflop fits", || format!("{title}. {detail}"));
    let inside = table.shrink(18.);
    let start = inside.min;
    let at = |ratio: f32, y: f32| start + vec2(ratio * inside.width(), y);
    heading(ui, at(0., 13.), "What is each move worth?", 19., TEXT);
    if values.samples < 65536 && a.pending.is_none() {
        right(ui, at(1., 13.), "Preview", 15., GOLD);
        readout(
            ui,
            Rect::from_min_max(at(0.78, 0.), at(1., 29.)),
            "preview hint",
            || "Preview. Choose Refine prices for 65,536 new deals.".into(),
        );
    }
    let grid = [
        (0.371, "Hand"),
        (0.515, "Range"),
        (0.694, "Whole hand"),
        (0.86, "From here"),
        (1., "Error"),
    ];
    for (ratio, t) in grid {
        right(ui, at(ratio, 58.), t, 14., MUTED);
    }
    label(ui, at(0., 58.), "Move", 14., MUTED);
    let step = ((inside.height() - 213.) / a.decision.actions.len() as f32).min(81.);
    for (i, &m) in a.decision.actions.iter().enumerate() {
        let y = 79. + step * (i as f32 + 0.40);
        let name = desc(i);
        let v = values.action(i).unwrap();
        let net = price(v.mean / 2.);
        let now = price((v.mean + f64::from(paid)) / 2.);
        let se = format!("{:.4}", v.error / 2.);
        let range = percent(a.check.chart.frequencies[i]);
        let hand = mix.map_or_else(|| "Unknown".into(), |p| percent(p[i]));
        let hue =
            crate::desktop::workspace::tools::table::hands::action_color(&a.decision.actions, m);
        label(ui, at(0., y), &name, 15., hue);
        for ((ratio, _), t) in grid.into_iter().zip([&hand, &range, &net, &now, &se]) {
            right(
                ui,
                at(ratio, y),
                t,
                15.,
                if ratio == 0.86 { MINT } else { TEXT },
            );
        }
        let bar = Rect::from_min_max(at(0., y + 15.), at(1., y + 19.));
        ui.painter().rect_filled(bar, 2, WELL);
        if let Some(w) = mix {
            ui.painter()
                .rect_filled(bar.with_max_x(at(w[i] as f32, y).x), 2, hue);
        }
        readout(
            ui,
            Rect::from_min_max(at(0., y - 14.), at(1., y + 20.)),
            ("preflop price", i),
            || {
                format!(
                    "{name}. Hand {hand}. Range {range}. Whole hand {net} bb. From here {now} bb. Error {se} bb."
                )
            },
        );
    }
    let foot = inside.with_min_y(inside.bottom() - 123.);
    let caption = format!(
        "{},{:03} fresh deals   ·   All prices in bb",
        values.samples / 1000,
        values.samples % 1000
    );
    heading(ui, foot.min + vec2(0., 12.), &caption, 16., TEXT);
    let extra = format!(
        "Range weights hands by how often they reach this spot. {:.4}% has no measured choice. Error covers deal sampling only.",
        a.check.chart.unobserved * 100.
    );
    let msg = if worst > 0. {
        format!(
            "Up to {} of deals needed an untrained reply. Compare prices for details.",
            percent(worst)
        )
    } else {
        "No untrained replies observed. This does not establish convergence.".into()
    };
    paragraph(
        ui,
        foot.with_min_y(foot.top() + 34.)
            .with_max_y(foot.top() + 78.),
        &extra,
        MUTED,
    );
    paragraph(
        ui,
        foot.with_min_y(foot.top() + 80.),
        &msg,
        if worst > 0. { GOLD } else { MUTED },
    );
    readout(ui, foot, "reply notes", || {
        format!("{caption}. {extra} {msg}")
    });
}
