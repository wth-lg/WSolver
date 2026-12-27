# Compare Compact CFR methods

Run the same Hold’em spot through Stock, HS-15, HS-30, CFR+, DCFR+ and
DCFR. Add `--predictive` last to include PCFR+, PDCFR+ and Half.
See [all nine on a Mac](compact-experiment.md) at a 0.01% target on two different trees.

```sh
cargo run --release --locked -- compare-cfr examples/river.json
cargo run --release --locked -- compare-cfr - 3 < examples/turn.json
cargo run --release --locked -- compare-cfr examples/river.json 9 --predictive
cargo run --release --locked -- compare-cfr - --predictive < examples/turn.json
```

With the app in Applications, use
`/Applications/WSolver.app/Contents/MacOS/wsolver compare-cfr spot.json 3`.

## Set the budget

Use a [Spot JSON file](../examples/turn.json) up to 1 MiB. Start at the
flop, turn or river with empty `after` and `f32` storage. Report lines and
locks must name exact starting-street decisions. The report omits hands
and strategies. Keep the input file to reproduce its `fnv1a64` byte checksum.

Choose 1–6 repeats, or 1–9 with `--predictive`. The default is one run per
method. Multiple repeats add one discarded warmup per eligible method,
then rotate the order each pass. Six repeats for six methods (42 solves)
or nine for nine (90 solves) give each method every position once.
Solves run one at a time. Each gets the full spot budget.

If adding predictions would put the trainer over `max_memory_mb`, the
command keeps the standard results. Skipped methods report `status: "memory_limit"`,
`required_bytes`, `allowed_bytes` and `prediction_bytes`. They have no warmup,
an empty `runs` list and null time and gap summaries. Other methods keep
their scheduled positions. Invalid inputs and trainer errors stop the
command without a partial report.

## Try Catch a bluff

Copy [river.json](../examples/river.json) to `tight.json`. Set
`target_exploitability` to `0.0001` (% of pot) and `max_iterations` to `5000`.
Run `cargo run --release --locked -- compare-cfr tight.json 9 --predictive`.
Check `target_hits` before comparing times. At this tighter target on `84c70eb`, PCFR+
first met the target at round 260, PDCFR+ at 50 and Half at 230. The six
standard methods reached the round limit above target. Other trees and
targets can change the order.

The [predictors](../src/postflop/update.rs) reuse each decision’s last
immediate regret. The out-of-position player updates first. Each player’s
average weights the policies they played by their own reach and a power of
the round number `t`.

- PCFR+ uses the full immediate regret signal and weights rounds by `t²`.
- PDCFR+ uses the full signal, discounts past regrets and weights rounds by `t⁵`.
- Experimental Half keeps PCFR+’s `t²` weights and halves the signal to
  isolate that change. The [research guide](cfr-research.md#what-does-compact-predict) explains
  how averaging differs in the published experiments.

## Read the JSON

- `isomorphism` requests suit sharing by default. Check `actual_suit_sharing`
  on each run. Locks or no interchangeable future cards mean physical storage.
- `gap_pct` is the mean of the two best-response gains as a percentage of
  the starting pot. `gains_chips` lists OOP then IP. Locks limit deviations.
- For a fixed round budget, set `target_exploitability` to 0 and check
  `iterations`. An exact zero or a deadline can still stop a solve early.
  Compact checks after round one, every ten rounds and at the cap.
- `wall_seconds` spans setup through trainer return. The min, median and
  max include misses. `median_target_seconds` is null unless every measured
  run hit the target. A deadline reports the last complete measurement.
  If none finished, increase `max_seconds` or reduce the tree.
- `payload_bytes` counts regrets, strategy sums and any predictions.
  Predictive runs break out `prediction_bytes`, one extra `f32` per stored
  hand-action cell. `estimated_bytes` is the trainer’s logical peak including
  scratch. It excludes navigation, temporary setup, worker stacks and
  allocator overhead. Process RSS is unmeasured.
