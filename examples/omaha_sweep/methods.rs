use super::{CASES, Limits, Prepared, TrainOptions, setup};
use std::{hint::black_box, time::Instant};
use wsolver::equity::omaha::postflop::{Method, Predictive, Schedule};

// Fixed, equally weighted holdings. The two sets can block each other.
pub(super) const FIELD: [&str; 2] = [
    "QsJcJs2s,5cAdKs7s,Kh3dQc3h,6h8s2h7s,5dKsTh8h,JhJcJs7s,6d4h7sJc,Tc9h8dJc,6dKsAs9d,3h6sKhQc,AcTs7c4h,8d8h8s2h,9s5sAc2s,9d7sQc5s,2hJcQh9d,KdAs6dAh",
    "Kd5s3dAc,TcQh9c7c,Kh7s2d8h,6h4d9dJh,7cJh6hQs,Ts9h3d8c,Ac7s9h4h,7d9cTcTs,6s4hJcQc,3h6d8s6s,4d8cAs2s,JhKhQcAs,4d3sQd8d,JsKh3s2h,8c8h9dKs,9c8s2d6s",
];

pub(super) fn run(repeats: u32) -> Result<(), String> {
    use Predictive::*;
    use Schedule::*;
    let rules: [(&str, Method); 9] = [
        ("Stock", Stock.into()),
        ("HS-15", Hs15.into()),
        ("HS-30", Hs30.into()),
        ("CFR+", CfrPlus.into()),
        ("DCFR+", DcfrPlus.into()),
        ("DCFR", Dcfr.into()),
        ("PCFR+", PcfrPlus.into()),
        ("PDCFR+", PdcfrPlus.into()),
        ("Half", Half.into()),
    ];
    let cancel = false.into();
    println!(
        "game,method,workers,order,max_rounds,goal_pct,nodes,deals,cells,bytes,work,stop,rounds,gap_pct,oop_gain_chips,ip_gain_chips,mean_ns"
    );
    for (name, rounds, goal) in CASES.into_iter().chain([("field", 512, 0.05)]) {
        let (betting, deals) = setup(name)?;
        let limits = Limits {
            threads: 1,
            ..Limits::default()
        };
        let game = Prepared::new(&betting, &deals, limits, &cancel)?.unwrap();
        // Match the horizon even when a schedule depends on its declared length.
        for (max_iterations, target_pct) in [
            (rounds.min(128), None),
            ((4 * rounds).min(4096), Some(goal)),
        ] {
            let options = TrainOptions {
                max_iterations,
                target_pct,
                max_work: 2_000_000_000,
                max_bytes: 512 << 20,
                ..Default::default()
            };
            for (label, rule) in rules {
                let opts = options.with_method(rule);
                let cost = game.train_alternating_estimate(opts)?;
                let train = || game.train_alternating(opts, &cancel, |_| {});
                // Warm up, check the played average, and drop its tables before timing.
                let (stop, n, gap, [oop, ip]) = {
                    let result = train()?.unwrap();
                    let report = game.evaluate(&result.strategy, &cancel)?.unwrap();
                    assert_eq!(report, result.report);
                    (
                        result.stopped,
                        result.iterations,
                        report.gap_pct,
                        report.seats.map(|s| s.gain),
                    )
                };
                let start = Instant::now();
                for _ in 0..repeats {
                    black_box(train()?.unwrap());
                }
                let ns = start.elapsed().as_nanos() / u128::from(repeats);
                let target = target_pct.map(|x| x.to_string()).unwrap_or_default();
                println!(
                    "{name},{label},1,alternating,{max_iterations},{target},{},{},{},{},{},{stop:?},{n},{gap},{oop},{ip},{ns}",
                    game.tree().node_count(),
                    deals.worlds().len(),
                    game.stats().cells,
                    cost.total_bytes,
                    cost.work
                );
            }
        }
    }
    Ok(())
}
