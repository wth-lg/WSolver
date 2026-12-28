use super::*;
use crate::{
    equity::omaha::{
        deals,
        postflop::{Betting, Prepared, TrainOptions},
    },
    pot_limit::{Action::*, Game, Menu, Round, Street},
};

#[test]
fn legal_deviation_keeps_the_deal_and_loses_later_reference_support() -> Result<(), String> {
    let round = Round {
        open: std::array::from_fn(|_| Menu {
            percent: vec![100],
            all_in: false,
        }),
        ..Default::default()
    };
    let game = Game {
        start: Street::Turn,
        pot: 100,
        stacks: [150; 2],
        min_bet: 1,
        flop: Round::default(),
        turn: round.clone(),
        river: round,
    };
    let cancel = false.into();
    let plan = deals::exact(
        "KcTd7h4s",
        ["QhQdJh3s", "KhKs9h8d:0.25,QcJs9s8c"],
        Default::default(),
        &cancel,
    )?
    .unwrap();
    let mut x = Explorer::solve(
        Betting::new(&game, 64)?,
        plan,
        Default::default(),
        TrainOptions {
            max_iterations: 1,
            ..Default::default()
        },
        &cancel,
        |_| {},
    )?
    .unwrap();

    // The first average is uniform. Make the opening bet unreachable.
    let layout = Prepared::new(
        &x.layout.betting,
        &x.layout.deals,
        Default::default(),
        &cancel,
    )?
    .unwrap();
    for row in layout.rows(layout.tree().root().index()).unwrap() {
        x.solution.strategy[row.cells].copy_from_slice(&[1., 0.]);
    }
    x.solution.report = layout.evaluate(&x.solution.strategy, &cancel)?.unwrap();
    let x = Arc::new(x);
    assert!(x.lesson(&[Step::Play(0, Bet(100))], 0.).is_err());
    let mut normal = x.lesson(&[], 0.37)?;
    let mut deviation = x.lesson(&[], 0.37)?;
    normal.play(Check, || 0.)?;
    deviation.play(Bet(100), || 0.75)?;
    assert_eq!(deviation.view().pot, 300);
    assert_eq!(deviation.view().board.len(), 5);
    assert!(deviation.review().is_none());
    for lesson in [&mut normal, &mut deviation] {
        lesson.play(Check, || 0.)?;
    }
    assert_eq!(normal.view().board, deviation.view().board);
    let showdown = |lesson: &Lesson| {
        let Next::Showdown {
            opponent, order, ..
        } = lesson.view().next
        else {
            panic!()
        };
        (opponent, order)
    };
    assert_eq!(showdown(&normal), showdown(&deviation));
    let review = deviation.review().unwrap();
    assert_eq!(review[0].reference.as_ref().unwrap()[1].probability, 0.);
    assert!(review[1].reference.is_none());
    assert!(normal.review().unwrap()[1].reference.is_some());
    Ok(())
}
