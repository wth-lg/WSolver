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

## Solve one method and inspect queens

Use `solve-compact FILE METHOD` for one local JSON report. **The output
reveals private hands, weights and strategies.** Keep it private.
`compare-cfr` omits the hands and strategies.

```sh
cargo run --release --locked -- solve-compact examples/river.json pcfr-plus
cargo run --release --locked -- solve-compact - stock < examples/river.json
```

Choose an exact Study key from `stock`, `hs-15`, `hs-30`, `cfr-plus`,
`dcfr-plus`, `dcfr`, `pcfr-plus`, `pdcfr-plus` or `half`. The report gives
both `method_key` and the display name in `method`.

In the first command on `38c501e`, PCFR+ reached the 0.01% target
after 60 rounds with a measured gap of 0.00720% of the pot. Open
`nodes[1]` for the line `["bet:10"]`. The action keys are `fold`, then
`call`. For `QsQh`, the second entry in `strategy` gave a 49.99% call
frequency. Calling was worth +0.00193 chips from the start of the spot
at this checkpoint, close to folding for zero.

- `nodes` follows `lines` in order, including repeats. Missing or empty
  `lines` returns just the root. Copy `actions[].key` exactly for the next
  step. Bet and raise keys use total chips committed on this street.
  Only decisions on the starting street can be requested.
- `player` is 0 for OOP and 1 for IP. Each combo’s `strategy` and `ev`
  follow action order. EV is net chips from the spot start under the
  average strategy. It is null when no compatible opponent reaches the hand.
- `reach` includes the hand’s weight and its own earlier actions.
  `opponent_reach` is the opponent’s fraction of starting weight before
  blockers. `line_probability` accounts for both players and card removal.
  Given that line, `deal_share` is the acting hand’s probability and
  `actions[].probability` is the range mix. Both are null on a zero-probability line.
- `ev_chips`, `best_response_ev_chips` and `gains_chips` list OOP then IP.
  Each gain measures how much that player can improve if the opponent
  keeps the reported strategy. `exploitability_pct` is the mean of both
  gains as a percentage of the starting pot.
  `best_response_scope` is `unrestricted` within the supplied tree or
  `lock_restricted` when each player must honor their locks.
- Check `stopped` for `target`, `iterations` or `deadline`. The latter two
  return the last complete measurement above target. `iterations` and
  `seconds` describe that checkpoint. A deadline before the first
  measurement, a budget refusal or an invalid request leaves stdout empty
  and reports an error on stderr.
- `requested_suit_sharing` follows `isomorphism`. Check `actual_suit_sharing`
  to see whether it applied. Compare `payload_bytes` for learned arrays
  with `physical_payload_bytes` for the same method without sharing.
  Leave `root_values` off. The trainer checks `estimated_bytes` against
  `max_memory_mb`. The estimate includes all starting-street reports,
  even for one line. It excludes navigation, CLI output and process overhead.

## Set the budget

Use a [Spot JSON file](../examples/turn.json) up to 1 MiB. Start at the
flop, turn or river with empty `after` and `f32` storage. Report lines and
locks must name exact starting-street decisions. Keep the input file to
reproduce the `compare-cfr` report’s `fnv1a64` byte checksum.

For `compare-cfr`, choose 1–6 repeats, or 1–9 with `--predictive`. The default is one run per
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

For `compare-cfr`, read the measurements on each run.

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
