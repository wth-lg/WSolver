use super::*;
use chop_solver::cards::parse_card;
use wsolver::table::turn::flop::Stage;

/// Move numbers follow the solver's legal actions at this decision.
/// Card names are accepted only after the previous street finishes.
pub(super) fn walk(
    s: &Solution,
    d: &FlopStudy,
    pool: &ThreadPool,
    moves: &[String],
) -> Result<(), String> {
    let mut line = s.game().line();
    let chips = s.game().chips();
    let bb = f64::from(chips.blind);
    let seats = s.game().seats();
    let [x, y] = d.source.example;
    let mut next = moves.iter();
    println!(
        "Gap {:.6}% of the flop pot.",
        s.evaluation().gap() * 100. / f64::from(chips.pot)
    );
    loop {
        let node = line.node();
        let token = next.next();
        let board = line
            .board()
            .iter()
            .copied()
            .map(card_name)
            .collect::<String>();
        match line.stage() {
            Stage::Choice => {
                let r = s
                    .read(node.index(), line.later(), pool, &STOP)?
                    .ok_or("Stopped.")?;
                let range = r.range().ok_or("No hands reached this decision.")?;
                println!(
                    "{board}  Seat {} to act. Pot {:.2} bb. Stack {:.2} bb.",
                    r.decision().seat + 1,
                    r.pot(),
                    r.left()
                );
                let own = (r.decision().seat == seats[0])
                    .then(|| r.hand(combo_index(x, y) as u16))
                    .flatten();
                let owes = range.iter().any(|p| p.action == Action::Call);
                for (i, v) in range.iter().enumerate() {
                    let label = match v.action {
                        Action::RaiseTo(_) if owes => format!("Raise +{:.2}", v.add),
                        Action::RaiseTo(_) => format!("Bet {:.2}", v.add),
                        Action::Call => format!("Call {:.2}", v.add),
                        a => format!("{a:?}"),
                    };
                    print!(
                        "{} {label}  range {:.5}%  from here {:+.5} bb",
                        i + 1,
                        v.frequency * 100.,
                        v.from_here
                    );
                    if let Some(hand) = &own {
                        let q = hand[i];
                        print!(
                            "  {}{} {:.5}%  net {:+.5}  from here {:+.5}  loss {:.5}",
                            card_name(x),
                            card_name(y),
                            q.frequency * 100.,
                            q.net,
                            q.from_here,
                            q.loss
                        );
                    }
                    println!();
                }
                let Some(t) = token else { return Ok(()) };
                let action = t
                    .parse::<usize>()
                    .ok()
                    .and_then(|i| i.checked_sub(1))
                    .ok_or("Choose a move starting at 1.")?;
                line = line.choose(action)?;
            }
            Stage::Turn | Stage::River => {
                let cards = line
                    .candidates()
                    .into_iter()
                    .map(card_name)
                    .collect::<Vec<_>>()
                    .join(" ");
                println!(
                    "{board}  {:?} candidates before action weights: {cards}",
                    line.stage()
                );
                let Some(t) = token else { return Ok(()) };
                line = line.deal(parse_card(t)?)?;
            }
            Stage::Finished => {
                if token.is_some() {
                    return Err("Extra move after betting ended.".into());
                }
                let pots = node.pots().unwrap();
                let refund = pots.uncalled.map_or(0, |(_, v)| v);
                println!(
                    "{board}  Bets closed. Pot {:.2} bb. Uncalled {:.2} bb.",
                    pots.total() as f64 / bb,
                    f64::from(refund) / bb
                );
                let fold = node.live_mask().count_ones() == 1;
                for (label, rank) in [
                    ("First wins", [2, 1]),
                    ("Split", [1, 1]),
                    ("Second wins", [1, 2]),
                ] {
                    let [a, b] = line.hand_net(rank)?;
                    println!(
                        "{}. Seat {} net {:+.2} bb. Seat {} net {:+.2} bb.",
                        if fold { "Fold" } else { label },
                        seats[0] + 1,
                        a as f64 / bb,
                        seats[1] + 1,
                        b as f64 / bb
                    );
                    if fold {
                        break;
                    }
                }
                return Ok(());
            }
        }
    }
}
