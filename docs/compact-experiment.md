# Which Compact method should I try on a Mac?

**Start with Stock on the [turn](../examples/turn.json).** It reached the
target in 450 rounds with weighted hands, raises and a river to come.
On the [river](../examples/river.json), kings or threes can bet the pot
against queens. Try PDCFR+ here. It took 30 rounds against Stock’s
3,350. The three predictors’ timing ranges overlapped on this tiny tree.

See [the 36-spot Mac experiment](compact-mac.md) for the held-out results
and a flop you can repeat with reports.

## Time to a 0.01% gap

The gap measures how much the two players could gain on average by each
switching to a best response against the other’s fixed average strategy.
Here 0.01% of a 10 bb pot is 0.001 bb. Compact [checks the gap](https://github.com/wth-lg/WSolver/blob/84c70ebf2c74a0561ceeea44036e074b8a2b4620/src/postflop/train.rs#L447-L492)
after round one, every ten rounds and at the limit. That’s why a first hit can be
well below target, as with PDCFR+ on the river.

Every method hit the target in all nine measured runs on each tree.
Rounds and gaps repeated exactly within each set. Times show the median
in milliseconds with the minimum and maximum in parentheses.

| Method | River rounds | Gap % | River ms | Turn rounds | Gap % | Turn ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Stock | 3350 | 0.009456 | 2.153 (1.989–2.290) | 450 | 0.009859 | 177.5 (175.7–181.1) |
| HS-15 | 1420 | 0.009338 | 1.070 (1.012–1.123) | 540 | 0.009153 | 245.2 (240.2–263.1) |
| HS-30 | 2810 | 0.009753 | 1.641 (1.575–1.681) | 620 | 0.009764 | 286.5 (278.4–292.1) |
| CFR+ | 2730 | 0.009977 | 1.689 (1.526–1.760) | 1250 | 0.009928 | 459.0 (450.1–469.8) |
| DCFR+ | 1380 | 0.009857 | 0.951 (0.905–1.038) | 700 | 0.009641 | 291.5 (280.4–306.8) |
| DCFR | 3580 | 0.009818 | 2.280 (2.219–2.468) | 540 | 0.009861 | 208.1 (204.3–217.6) |
| PCFR+ | 60 | 0.007198 | 0.146 (0.125–0.196) | 1260 | 0.009995 | 507.2 (496.4–539.9) |
| PDCFR+ | 30 | 0.002000 | 0.129 (0.121–0.180) | 1200 | 0.009859 | 535.3 (527.5–545.6) |
| Half | 50 | 0.008235 | 0.140 (0.124–0.191) | 980 | 0.009959 | 389.8 (384.9–409.4) |

On the turn, PDCFR+ took fewer rounds than PCFR+ but had a higher
median time. Compare wall time at your target. Other work ran on this Mac,
so small timing differences are hard to interpret. These two examples
also differ in ranges and bet menus. Street alone cannot explain the change.

## Repeat the comparison

I used the release binary from [merged #177 at `84c70eb`](https://github.com/wth-lg/WSolver/blob/84c70ebf2c74a0561ceeea44036e074b8a2b4620/src/cfr_bench.rs#L56-L100)
on December 27, 2026. The Mac had an Apple M3 Max with 16 CPU cores,
64 GiB of memory, macOS 27.3 and Rust 1.99.1. Run these commands from the
same checkout with `jq` installed.

```sh
cargo build --release --locked
settings='.threads=8 | .max_iterations=4000 | .target_exploitability=0.01 |
  .max_seconds=30 | .max_memory_mb=1024 | .isomorphism=true | .storage="f32"'
jq -c "$settings" examples/river.json | target/release/wsolver compare-cfr - 9 --predictive
jq -c "$settings" examples/turn.json  | target/release/wsolver compare-cfr - 9 --predictive
```

The CLI runs one solve at a time. It discards one warmup per method on
each game, then [rotates the order](https://github.com/wth-lg/WSolver/blob/84c70ebf2c74a0561ceeea44036e074b8a2b4620/src/cfr_bench.rs#L164-L178)
so each method runs in every position once. The clock starts just before
trainer setup and stops when training returns, including both best responses.
It excludes input parsing and JSON output. Keep misses in the timing range
and check `target_hits` before comparing [time to target](compare-cfr.md#read-the-json).

Each solve requested eight threads, suit sharing and a 1,024 MiB limit.
Both games used physical storage. Adding the [forecast array](cfr-research.md#what-does-compact-predict)
raised the trainer’s estimated peak from 19,366 to 19,414 bytes on the
river and from 1,970,112 to 2,753,552 bytes on the turn. These estimates
exclude setup temporaries, worker stacks and allocator overhead. The CLI
doesn’t measure process memory.
