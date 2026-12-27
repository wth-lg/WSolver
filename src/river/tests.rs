use super::*;
use crate::{DEMO, from_json};

fn bluff() -> Spot {
    let mut spot: Spot = from_json(DEMO.as_bytes()).unwrap();
    spot.river_ip = Some(spot.river.clone());
    spot.river_ip.as_mut().unwrap().bet.clear();
    spot.root_values = true;
    spot
}

#[test]
fn polarized_bet_and_private_best_responses() {
    let mut trainer = Trainer::new(bluff()).unwrap();
    let Outcome::Finished {
        solution, progress, ..
    } = trainer
        .run(Schedule::Stock, &AtomicBool::new(false), |_| {})
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(solution.stopped, Stop::Target);
    assert!((progress.ev[0] - 7.5).abs() < 0.01);
    assert!((progress.ev[1] - 2.5).abs() < 0.01);
    assert!(progress.gain.iter().all(|&g| (0.0..0.003).contains(&g)));
    let root = &solution.nodes[0];
    for combo in &root.combos {
        let expected = if combo.cards.contains('K') { 1. } else { 0.5 };
        assert!((combo.strategy[1] - expected).abs() < 0.02);
    }
    let response = trainer.tree().decision(&["bet:10"]).unwrap();
    let queens = &solution.nodes[response.index].combos[0];
    assert!((queens.strategy[1] - 0.5).abs() < 0.02);
    assert_eq!(queens.ev[0], Some(0.));
    assert!(queens.ev[1].unwrap().abs() < 0.2);
}

#[test]
fn interruption_and_limits() {
    let mut spot = bluff();
    spot.target_exploitability = 0.;
    spot.max_iterations = 65;
    let mut trainer = Trainer::new(spot.clone()).unwrap();
    let stop = AtomicBool::new(false);
    let outcome = trainer
        .run(Schedule::Hs15, &stop, |p| {
            assert!(p.iterations > 0 && p.iterations < 65);
            stop.store(true, Ordering::Relaxed);
        })
        .unwrap();
    assert!(matches!(outcome, Outcome::Cancelled(_)));
    stop.store(false, Ordering::Relaxed);
    let Outcome::Finished { solution, .. } = trainer.run(Schedule::Hs15, &stop, |_| {}).unwrap()
    else {
        panic!()
    };
    assert_eq!(solution.stopped, Stop::Iterations);
    assert_eq!(solution.iterations, 65);
    assert!(solution.exploitability_pct > 0.);
    spot.max_seconds = Some(1e-12);
    let Outcome::Finished { solution, .. } = Trainer::new(spot.clone())
        .unwrap()
        .run(Schedule::Stock, &stop, |_| {})
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(solution.stopped, Stop::Deadline);
    assert!(solution.iterations < 65);
    spot.storage = Storage::I16;
    assert!(Trainer::new(spot).is_err());

    let mut wide = bluff();
    let full = "22+,32+,42+,52+,62+,72+,82+,92+,T2+,J2+,Q2+,K2+,A2+";
    wide.oop_range = full.into();
    wide.ip_range = full.into();
    wide.max_memory_mb = 1;
    wide.river.bet = vec![25., 50., 75., 100.];
    assert!(matches!(Trainer::new(wide), Err(e) if e.contains("max_memory_mb")));
}

#[test]
fn fractional_raise_shove_and_rare_live_opponent() {
    let mut spot = bluff();
    spot.oop_range = "KhKs,KsKd:1e-45".into();
    spot.ip_range = "KhQd,KsQd".into();
    spot.river_ip = None;
    spot.river.bet.clear();
    spot.river.bet_chips = vec![3.125];
    spot.river.raise_x = vec![3.];
    spot.river.allin = true;
    spot.raise_cap = 2;
    spot.lines.clear();
    spot.max_iterations = 1;
    let mut trainer = Trainer::new(spot).unwrap();
    let Outcome::Finished {
        solution,
        progress,
        root_gains: Some(gains),
    } = trainer
        .run(Schedule::Stock, &AtomicBool::new(false), |_| {})
        .unwrap()
    else {
        panic!()
    };
    assert!((progress.ev.iter().sum::<f64>() - 10.).abs() < 1e-5);
    for (h, side) in gains.iter().enumerate() {
        assert!((progress.best_response_ev[h] - progress.ev[h] - progress.gain[h]).abs() < 1e-5);
        // Only one legal deal, so each live combo has its seat's entire gain.
        assert_eq!(
            side.iter().flatten().copied().collect::<Vec<_>>(),
            [progress.gain[h]]
        );
    }
    let tree = trainer.tree();
    assert!(tree.decision(&["bet:3.12"]).is_err());
    let facing = tree.decision(&["bet:3.125", "raise:9.375"]).unwrap();
    let hero = &solution.nodes[facing.index].combos;
    let live = hero.iter().find(|h| h.cards.contains("Kd")).unwrap();
    assert_eq!(live.ev[..2], [Some(-3.125), Some(19.375)]);
    assert!(hero.iter().any(|h| h.ev.iter().all(Option::is_none)));
    let shove = tree
        .decision(&["bet:3.125", "raise:9.375", "allin"])
        .unwrap();
    let ip = &solution.nodes[shove.index].combos;
    let live = ip.iter().find(|h| h.cards.contains("Kh")).unwrap();
    assert_eq!(live.ev, [Some(-9.375), Some(-30.)]);
    assert_eq!(live.reach, 0.25);
    assert!(ip.iter().any(|h| h.ev == [None, None]));
    assert!(
        solution.root_values.unwrap().iter().all(|side| side
            .iter()
            .filter(|r| r.ev.is_none())
            .count()
            == 1)
    );
}

#[test]
fn forced_river_tie() {
    let mut spot = bluff();
    spot.board = "As Ks Qs Js Ts".into();
    spot.oop_range = "3d3h".into();
    spot.ip_range = "QhQd".into();
    spot.river.bet.clear();
    spot.lines.clear();
    let RakedOutcome::Finished {
        progress,
        stopped,
        nodes,
        ..
    } = Trainer::new(spot)
        .unwrap()
        .run_raked(
            Rake::new(5., None).unwrap(),
            Schedule::Stock,
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(stopped, Stop::Target);
    assert_eq!(progress.ev, [4.75; 2]);
    assert_eq!(progress.expected_rake, 0.5);
    assert_eq!(progress.gain, [0.; 2]);
    assert_eq!(nodes[0].combos[0].ev, [Some(4.75)]);
}

#[test]
fn rake_excludes_the_uncalled_raise() {
    let mut spot = bluff();
    spot.oop_range = "KhKs".into();
    spot.river_ip.as_mut().unwrap().raise_x = vec![2.5];
    spot.raise_cap = 1;
    spot.max_iterations = 1; // Uniform average strategy, including after the raise.
    let mut trainer = Trainer::new(spot).unwrap();
    let facing_bet = trainer.tree().decision(&["bet:10"]).unwrap().index;
    let facing_raise = trainer
        .tree()
        .decision(&["bet:10", "raise:25"])
        .unwrap()
        .index;
    for (cap, fold_fee, call_fee) in [(None, 1.5, 3.), (Some(1.), 1., 1.), (Some(0.), 0., 0.)] {
        let RakedOutcome::Finished { nodes, .. } = trainer
            .run_raked(
                Rake::new(5., cap).unwrap(),
                Schedule::Stock,
                &AtomicBool::new(false),
                |_| {},
            )
            .unwrap()
        else {
            panic!()
        };
        // The raiser wins 20 less rake on 30 when folded to, or loses 25.
        let raise_ev = (20. - fold_fee - 25.) / 2.;
        assert_eq!(
            nodes[facing_bet].combos[0].ev,
            [Some(0.), Some(-10.), Some(raise_ev)]
        );
        assert_eq!(
            nodes[facing_raise].combos[0].ev,
            [Some(-10.), Some(35. - call_fee)]
        );
    }
}
