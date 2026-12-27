# Discount schedules on an Apple M3 Max

Both variable schedules reached the target earlier than stock DCFR on the sample flop.
Stock took fewer iterations than HS30 on the turn and had the lowest median time on the river. These runs give
too little evidence to replace the [CLI alpha's fixed schedule](README.md).

## Time to a measured gap

The test used release builds of upstream [chop-solver 0.7.0](https://github.com/Dacello/chop-solver/blob/c2b110025710dbf4002ca0e7f313c5949de0b3ce/README.md) on the CPU
of an Apple M3 Max with 16 logical cores and 64 GiB of memory. Each build used `rustc 1.99.1` and
eight worker threads. Each of the four schedules ran three times per spot in varying order.
All 36 runs met the target of 0.15% of the starting pot within 250 iterations.

Times are the engine's `seconds` multiplied by 1,000. The [timer](https://docs.rs/crate/chop-solver/0.7.0/source/src/solve.rs) includes setup,
training, best-response checks and result construction. It excludes process startup,
JSON output and WSolver's preliminary estimate. Each row gives the median and full range.
Iterations and final exploitability matched across the three repeats of each row.

| Spot | Schedule | Nodes | Median ms | Range in ms | Iterations | Final gap (% of pot) |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Flop | Stock | 191,844 | 244.749 | 244.655 to 252.180 | 40 | 0.09243 |
| Flop | Fixed 2 | 191,844 | 299.267 | 290.181 to 306.953 | 50 | 0.08802 |
| Flop | HS15 | 191,844 | 203.246 | 202.458 to 210.705 | 30 | 0.11657 |
| Flop | HS30 | 191,844 | 198.330 | 198.209 to 200.828 | 30 | 0.11633 |
| Turn | Stock | 3,039 | 50.544 | 48.904 to 50.576 | 122 | 0.14584 |
| Turn | Fixed 2 | 3,039 | 56.067 | 52.196 to 59.070 | 130 | 0.14478 |
| Turn | HS15 | 3,039 | 50.149 | 49.460 to 55.272 | 121 | 0.13045 |
| Turn | HS30 | 3,039 | 59.203 | 55.686 to 63.410 | 140 | 0.12335 |
| River | Stock | 69 | 3.088 | 3.087 to 3.131 | 119 | 0.12923 |
| River | Fixed 2 | 69 | 3.329 | 3.268 to 3.361 | 128 | 0.12853 |
| River | HS15 | 69 | 3.202 | 3.067 to 3.212 | 120 | 0.09050 |
| River | HS30 | 69 | 3.131 | 3.092 to 3.135 | 120 | 0.11722 |

Each build used the same tree per spot and the same adaptive check rule. The first check
comes at iteration 10. Later checks can be 10 to 100 iterations apart, with a final check
at the cap. A solver can cross the target between checks. On the flop HS30 stopped at
0.11633% while stock continued to 0.09243%. The table measures time to a passing check at
different final accuracies.

One spot per street and three repeats give little information about other boards, trees,
machines or background load. The turn timing ranges for stock and HS15 overlap. No profile
isolates a bottleneck. Six separate timings span 51.409 to 155.678 ms. Their log lacks the
settings needed to compare thread counts. One separate process sample recorded a maximum
resident set size (RSS) of 86,949,888 bytes (82.92 MiB after dividing by 1,048,576).
The log identifies no case or build, so this value cannot bound memory for these trees.

Stock passed 22 game tests and 12 lock tests with `cargo test --release --test known_games --test locks`.
These results cover the original engine only.

## Recreate the three inputs

Start with [the turn example](../examples/turn.json) at commit `25de672`. Keep its 10 bb pot,
30 bb stack, 1,024 MiB budget, cap of 250 iterations and `target_exploitability` of `0.15`.
Set `threads` to `8`, set `lines` to `[[]]` for the root only and remove `max_seconds`.
Leave the default float storage and suit sharing on. Make each case from that same copy.

- **Turn**. Keep `Qs 9h 4d 2c`, both ranges and both street menus. Each allows a 66% pot bet
  and one raise of 75% of the pot after calling, with no separate all-in option.
- **River**. Append `7s` to the turn board. Remove `turn`, set `raise_cap` to `2` and replace
  `river` with `{"bet":[33,66,125],"raise":[75],"allin":true}`.
- **Flop**. Use `Qs 9h 4d`, `oop_range` of `AQ,99,JTs,87s` and `ip_range` of `QJs,TT,AJs,KQ`.
  Set `raise_cap` to `0`. Give `flop`, `turn` and `river` the same menu, `{"bet":[66],"allin":false}`.

## Recreate the four builds

In separate copies of the upstream crate, change only the discounts that [`Keep::at`](https://docs.rs/crate/chop-solver/0.7.0/source/src/solve.rs) returns.
For iteration `t` starting at 1, multiply old positive and negative regrets by
`t^a / (t^a + 1)` and `t^b / (t^b + 1)` respectively. Multiply old strategy sums by
`(t / (t + 1))^g`. Use floating-point division and let `u = t / 250`.

| Schedule | a | b | g |
| --- | --- | --- | --- |
| Stock | 1.5 | 0 | 3 |
| Fixed 2 | 1.5 | 0 | 2 |
| HS15 | 1 + 3u | −1 − 2u | 15 − 5u |
| HS30 | 1 + 3u | −1 − 2u | 30 − 5u |

HS15 and HS30 adapt [HS-DCFR equation 4](https://arxiv.org/html/2404.09097) to Chop's update order and the planned
250 iterations. Only Stock ships with this CLI release. In each copy run
`cargo build --release --locked --bin chop-solver`, then `target/release/chop-solver solve spot.json`
with the chosen input. Test turn, river and flop in that order. For each spot, use
table order, then reverse order, then HS15, HS30, Stock and Fixed 2. Compare `stopped`, `tree_nodes`, `iterations`
and `exploitability_pct` before comparing times.
