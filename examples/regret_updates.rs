//! Run `cargo run --release --locked --example regret_updates`.
//! Row receives [[3, -1], [-1, 1]], column receives the negative.
//! Indifference gives 4p - 1 = 1 - 2p, so both play first with probability 1/3.

use wsolver::postflop::update::{Schedule, policy};

fn main() -> Result<(), &'static str> {
    let rounds = 20_000;
    for schedule in [Schedule::Stock, Schedule::Hs15, Schedule::Hs30] {
        let mut regret = [[0.; 2]; 2];
        let mut sum = [[0.; 2]; 2];
        let mut p = [[0.5; 2]; 2];
        for t in 1..=rounds {
            let discount = schedule.discount(t, rounds)?;
            for seat in 0..2 {
                let [a, b] = p[1 - seat];
                let sign = if seat == 0 { 1. } else { -1. };
                let values = [sign * (3. * a - b), sign * (b - a)];
                discount.update(
                    &mut regret[seat],
                    &mut sum[seat],
                    &[1.],
                    &p[seat],
                    &values,
                    &mut [0.],
                );
                policy(1, &regret[seat], &mut p[seat]);
            }
        }
        for seat in 0..2 {
            policy(1, &sum[seat], &mut p[seat]);
        }
        let [row, col] = p.map(|s| f64::from(s[0]));
        // The two unilateral gains sum to the difference of these bounds.
        let upper = (4. * col - 1.).max(1. - 2. * col);
        let lower = (4. * row - 1.).min(1. - 2. * row);
        let gap = upper - lower;
        println!("{schedule:?} after {rounds} rounds: row {row:.7}, column {col:.7}, gap {gap:.8}");
        assert!(gap < 0.001);
    }
    Ok(())
}
