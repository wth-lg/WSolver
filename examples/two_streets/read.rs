use super::{Arc, LIMIT, Options, Plan, STOP, Sizes, ThreadPool, combo_index, parse_card};
use wsolver::{
    postflop::update::Schedule,
    table::{
        Action,
        streets::{Level, Size},
        turn::Solution,
    },
};

pub(super) fn checked(p: &Plan, pool: &ThreadPool) -> Result<Arc<Plan>, String> {
    let menu = Sizes {
        turn: vec![Level {
            common: vec![Size::Pot(5000)],
            ..Default::default()
        }],
        ..Default::default()
    };
    let q = Plan::new(p.runouts().clone(), p.chips(), &menu)?;
    Ok(Arc::new(
        q.cache_checkdown(LIMIT, pool, &STOP)?.ok_or("Stopped.")?,
    ))
}

fn measure(p: &Arc<Plan>, rounds: u32, pool: &ThreadPool) -> Result<Solution, String> {
    let options = Options {
        method: Schedule::DcfrPlus.into(),
        rounds,
        check_every: 0,
        target: None,
        bytes: LIMIT,
    };
    p.train(options, pool, &STOP, |_| {})?
        .ok_or("Stopped.".into())
}

fn choices(
    x: &Solution,
    node: usize,
    river: Option<u8>,
    id: u16,
    pool: &ThreadPool,
) -> Result<(), String> {
    let d = x.inspect(node, river, pool, &STOP)?.ok_or("Stopped.")?;
    let Some(hand) = d.hand(id) else {
        println!("No opposing support with this pair.");
        return Ok(());
    };
    let p = x.plan();
    let c = p.chips();
    let bb = f64::from(c.blind);
    let at = p.tree().node(node).unwrap();
    let s = at.actor().unwrap();
    let net = |v: f64| (v - f64::from(c.paid[s])) / bb;
    if hand.reach == 0. {
        println!("This hand never takes this path. Values are hypothetical.")
    }
    for offer in &hand.offers {
        let child = at.play(s, offer.action)?;
        let price = f64::from(child.committed()[s] - at.committed()[s]) / bb;
        let action = match offer.action {
            Action::Check => "Check".to_owned(),
            Action::Fold => "Fold".to_owned(),
            Action::Call => format!("Call {price} bb"),
            Action::RaiseTo(_) => format!("Bet {price} bb"),
        };
        println!(
            "  {action:<14} {:>6.2}%   {:+.4} bb   {:+.4} bb with best later play",
            offer.frequency * 100.,
            net(offer.played),
            net(offer.improved)
        );
    }
    Ok(())
}

pub(super) fn lesson(
    p: &Arc<Plan>,
    card: &str,
    rounds: u32,
    pool: &ThreadPool,
) -> Result<(), String> {
    let id = combo_index(parse_card("Kc")?, parse_card("Qd")?) as u16;
    if p.cell(0, None, id, 0).is_none() {
        return Err("Kc Qd is blocked or outside the big blind range.".into());
    }
    let river = parse_card("Jd")?;
    let full = measure(p, rounds, pool)?;
    let short = measure(&checked(p, pool)?, rounds, pool)?;
    println!(
        "Qs 8h 3c {card}. Big blind holds Kc Qd. 46 bb pot, 78.5 bb left. DCFR+, {rounds} rounds."
    );
    println!(
        "Both starts keep all earlier choices fixed. Net bb includes 21.5 bb paid before the turn."
    );
    for (title, x) in [("No river bets", &short), ("River betting allowed", &full)] {
        println!(
            "{title}   Two-player gap {:.6} bb",
            x.evaluation().gap() / f64::from(p.chips().blind)
        );
        choices(x, 0, None, id, pool)?;
    }
    if p.runouts().chance().board().contains(&river) {
        println!("Jd is already on the board. No Jd river.");
    } else {
        println!("Both players check. Jd on the river.");
        let node = p.tree().replay(&[(0, Action::Check), (1, Action::Check)])?;
        choices(&full, node.index(), Some(river), id, pool)?;
    }
    println!("The gap describes the whole turn game. A specific hand can have a larger error.");
    Ok(())
}
