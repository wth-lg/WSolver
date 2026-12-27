use super::*;
use std::cmp::Ordering;

#[test]
fn both_seats_match_direct_deals() {
    for board in ["2c3d4h8sKh", "AhKhQhJhTh"] {
        let plan = Plan::new(board, ["AA,AK:0.3,QQ,6s5s,2c2d", "AK,AQ:0.7,QQ,5s6s:0.4"]).unwrap();
        let board = parse_board(board).unwrap();
        let ranks = plan.combos().map(|range| {
            range
                .iter()
                .map(|h| {
                    assert!(board.iter().all(|&c| !h.holds(c)));
                    evaluate(&[&board[..], &h.cards].concat())
                })
                .collect::<Vec<_>>()
        });
        for hero in 0..2 {
            let hands = plan.combos()[hero];
            let opponents = plan.combos()[1 - hero];
            let mut masses = vec![Mass::default(); hands.len()];
            let mut chips = vec![0.; hands.len()];
            let mut reach: Vec<_> = opponents.iter().map(|h| h.weight).collect();
            for _ in 0..3 {
                plan.masses(hero, &reach, &mut masses).unwrap();
                for folder in [None, Some(0), Some(1)] {
                    let terminal = Terminal {
                        folder,
                        deduction: 3.,
                        ..Terminal::new(80., [10., 25.])
                    };
                    plan.values(hero, &reach, terminal, &mut chips).unwrap();
                    for (i, hand) in hands.iter().enumerate() {
                        let mut want = Mass::default();
                        let mut value = 0.;
                        for (j, other) in opponents.iter().enumerate() {
                            if hand.overlaps(other) {
                                continue;
                            }
                            let w = f64::from(reach[j]);
                            let (bucket, share) = match ranks[hero][i].cmp(&ranks[1 - hero][j]) {
                                Ordering::Greater => (&mut want.win, 1.),
                                Ordering::Equal => (&mut want.tie, 0.5),
                                Ordering::Less => (&mut want.loss, 0.),
                            };
                            *bucket += w;
                            let paid =
                                folder.map_or(share, |seat| if seat == hero { 0. } else { 1. });
                            value += w * (112. * paid - [10., 25.][hero]);
                        }
                        assert_eq!(masses[i], want);
                        assert!((chips[i] - value).abs() < 1e-10);
                    }
                }
                reach.rotate_left(1);
                reach.iter_mut().step_by(2).for_each(|w| *w = 0.);
            }
        }
    }
}

#[test]
fn card_removal_preserves_zero_and_tiny_live_mass() {
    let plan = Plan::new("AhKhQhJhTh", ["AcKd", "AcKd,AcKc,AdKs:1e-30"]).unwrap();
    let mut reach: Vec<_> = plan.combos()[1].iter().map(|h| h.weight).collect();
    let mut mass = [Mass::default()];
    let mut chips = [0.];
    for expected in [f64::from(1e-30_f32), 0., 0.] {
        plan.masses(0, &reach, &mut mass).unwrap();
        assert_eq!(
            mass[0],
            Mass {
                tie: expected,
                ..Mass::default()
            }
        );
        plan.values(0, &reach, Terminal::new(10., [1e25; 2]), &mut chips)
            .unwrap();
        assert_eq!(chips[0], 5. * expected);
        reach
            .iter_mut()
            .for_each(|x| *x = if *x == 1. { 0.5 } else { 0. });
    }

    let blocked = Plan::new("2c3d4h8sKh", ["AcKd", "AcKd"]).unwrap();
    for hero in 0..2 {
        let fold = Terminal {
            folder: Some(0),
            ..Terminal::new(50., [10., 20.])
        };
        chips.fill(1.);
        blocked.values(hero, &[1.], fold, &mut chips).unwrap();
        assert_eq!(chips, [0.]);
    }
}

#[test]
fn rejects_bad_board_ranges_vectors_and_money() {
    for board in ["2c3d4h8s", "2c3d4h8s2c"] {
        assert!(Plan::new(board, ["AA", "KK"]).is_err());
    }
    let board = "2c3d4h8sKh";
    assert!(Plan::new(board, ["AA", "KK:1.1"]).is_err());
    let plan = Plan::new(board, ["AcKd", "AdKc"]).unwrap();
    let good = Terminal::new(10., [2., 2.]);
    let rejects = |t| plan.values(0, &[1.], t, &mut [0.]).is_err();
    assert!(plan.values(2, &[1.], good, &mut [0.]).is_err());
    assert!(plan.values(0, &[], good, &mut [0.]).is_err());
    assert!(plan.values(0, &[1.], good, &mut []).is_err());
    for bad in [-1., f32::INFINITY, f32::NAN] {
        assert!(plan.masses(0, &[bad], &mut [Mass::default()]).is_err());
        assert!(rejects(Terminal::new(bad, [0., 0.])));
        assert!(rejects(Terminal::new(1., [bad, 0.])));
        assert!(rejects(Terminal {
            deduction: bad,
            ..good
        }));
    }
    assert!(rejects(Terminal {
        deduction: 15.,
        ..good
    }));
    assert!(rejects(Terminal {
        folder: Some(2),
        ..good
    }));
}
