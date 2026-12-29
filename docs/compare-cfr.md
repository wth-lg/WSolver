# Compare Compact CFR methods

For one run of each regular method in the app, press **Command-K**, type `CFR`
and open [Compare CFR methods](local-tools.md#compare-all-nine).
Choose **Run all 9**. Use the commands below for repeated runs or
a JSON report. For WOP-CFR, [compare a delayed average](#compare-a-delayed-average).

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

## Compare a delayed average

On Mac, [try WOP-CFR against Stock](local-tools.md#compare-one-hand-across-methods)
and inspect any opening hand. In Terminal, use `--long` to include
**WOP-CFR** alongside all nine regular methods.
Try the [river example](../examples/river.json) first. It asks how often
queens should call when the bettor can have three kings or a pair of threes.

```sh
cargo run --release --locked -- compare-cfr examples/river.json --long
```

With a 10-chip pot and a 0.01% target, PDCFR+ reached the target at round
30 on our Mac. WOP-CFR made its first check at **501** and passed. Its
`averaged_rounds` was **1**. The first 500 rounds taught it how to play,
but contributed no weight to the displayed result. On other hands the
first strategy after that delay can still be easy to exploit.

To see where the gap comes from, find `WOP-CFR` in `methods`. Our two
`gains_chips` were about 0.000000477 and 0.000000894. Their average,
divided by 10 chips and expressed as a percentage, gives about
**0.00000685%**. At this scale, small changes to single-precision arithmetic
can move the last digits. Compare time to your chosen target before ranking
methods by the final gap.

- Set `max_iterations` to at least **501**. WOP-CFR checks at 501,
  then 510, 520 and so on, plus the cap. All rounds count against
  `max_seconds`, including the delay. [See the update](cfr-research.md#what-changes-after-500-rounds).
- In a long comparison `measured_seconds` ends at the last full check.
  `wall_seconds` also counts work after that check, up to the return.
  With a deadline before any check, the row records only the position,
  stop reason and elapsed time. The method’s median gap stays null if
  any repeat lacks a measurement.
- Use `compare-cfr examples/river.json 10 --long` for **110 solves**.
  There are ten discarded runs to warm the machine, then ten measured
  runs per method. Each WOP-CFR run starts over and pays its own delay.
  The command emits summary values. Use `solve-compact` with one of the
  nine regular methods for individual hands and their actions.

## Check method in Study

1. Follow the first three steps of [Review a rare decision](local-tools.md#review-a-rare-decision)
   with `QhQs` and **Native**. Stop at **Tree → Check → Bet 5 bb → Raise to 15 bb → Open in Study**.
2. Choose **Explain hand → Check method**. Select **PDCFR+** and click
   **Run check** to retrain both players locally with the same cards,
   bets, locks, limits and target. **Cancel** stops the check. **Back**
   returns to the explanation. Your Study, grades and **Save on Mac**
   choice stay unchanged.

| Solve | Gap | Line reach | Call 10 mix | Fold EV | Call EV |
| --- | ---: | ---: | ---: | ---: | ---: |
| Native | 0.043% | 0.000020705% | 66.577% | −5 bb | −10.15316 bb |
| PDCFR+ | 0.057% | 0.000003431% | >99.999% | −5 bb | +21.18695 bb |

These values on `ec359af` are net from the river start. Folding costs
only the 5 bb already paid. Calling adds 10 to a pot of 30, so queens need 25% equity. Under **Opponent given
your cards**, each solve starts with the opponent’s range, accounts
for earlier actions and removes hands that overlap yours. Aces and kings together
fall from 87.73% to 9.53%. Sixes rise from 7.973% to 60.311%. Queens’
equity rises from 12.12% to 90.47%. Calling loses 5.15316 bb versus folding
in Native. Folding loses 26.18695 bb versus calling in PDCFR+.

**Line reach** measures how often play gets here from the street start.
**Mix** measures what queens do here. Both gaps met the 0.1% target.
This rare line barely affects the two players’ average gain from a best
response across the whole game.
Even two solves that agree can both be wrong here.

- For **Missed** or **Timed out**, treat prices as provisional. Locks
  restrict which changes count toward the gap.
- If no deals or compatible hands reach the decision, try an earlier
  live line. The missing EV is unknown.
- Use a regular solve without extra root values. For reduced storage,
  choose **Solve settings → Standard · f32** and solve again. If memory
  runs short, try Stock or raise **Memory** and solve Study again.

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

## Bet half the time across the range

Use `solve-frequency FILE METHOD ACTION PERCENT` to let the solver choose
**which hands** make up an overall frequency. Take the exact opening key
from `nodes[0].actions` in a report that starts with the empty line.
The last argument is a percentage from 0 to 100, with up to two decimal
places. Use any of the nine methods above. Output includes private cards.
If a rounded bet amount fails, copy the exact key from the error message.
For example, the turn fixture uses `bet:6.6000004` for a 66% pot bet.

```sh
cargo run --release --locked -- solve-frequency examples/river.json stock bet:10 50
```

In this example kings always beat queens and threes always lose at
showdown. Both hands are equally likely. Bet roughly **two thirds** of
the kings and **one third** of the threes. Together they bet half the
time. The opening player earns about **6.67 chips** from the start of
the spot. To ask a different question, merge this object into a copy
of the example and use `solve-compact` on that copy.

```json
{"locks": [{"line": [], "strategy": {"check": 0.5, "bet:10": 0.5}}]}
```

The second study forces **each hand** to bet half the time. Queens can
now call every bet for a profit. The opening player's value falls to
about **5 chips**. These figures depend on the specific board, ranges
and available actions. Check the measured gap before comparing.

- The `opening_frequency` object names the action in `key`. Its `target`
  and `achieved` values are **fractions**, so 50 on the command line gives
  0.5 in JSON. The weights count only compatible deals, including blockers.
  The object is present even if `lines` requests only later decisions.
- `best_response_scope` is `opening_frequency`. The first player must
  maintain that overall rate when changing play. The second player can
  respond freely. The gap measures the mean gain remaining under those
  rules. Action EVs show real chips, with no artificial reward for betting.
- Start with no hand locks. Only one action at the initial decision can
  have a target. The incoming ranges there are known. Changing either
  player's strategy could change the deals that reach a later decision.
  This is a one-shot study with no rake, saved training state or grades.

## Compare methods at one rate

Append `--frequency ACTION PERCENT` after the other options. Use the same
action and percentage as in `solve-frequency`. For example, time ten methods
under the same 50% bet constraint, with one warmup and three measured runs
per method.

```sh
cargo run --release --locked -- compare-cfr examples/river.json 3 --long --frequency bet:10 50
```

The comparison returns aggregate prices and timing. It skips building
street reports. Use `solve-frequency` to inspect individual hands from
one of the nine regular methods. The delayed WOP-CFR trial runs only
with `--long` and needs at least 501 rounds.

- `opening_frequency.key` and `opening_frequency.target` describe the
  requested action and fraction. Check each run’s `achieved_frequency`
  against that target. Both are fractions. `best_response_scope` is
  `opening_frequency`.
- `ev_chips`, `best_response_ev_chips` and `gains_chips` list the opening
  player first. Read `gap_pct` as the remaining opportunity under this
  rule. Matching the requested frequency alone says nothing about how
  well the players have adapted.
- An unmeasured deadline in a long comparison has no achieved rate
  or prices. A method over budget after base setup is skipped. Compare
  `median_target_seconds` only for methods that met the same gap target
  on every measured run.

To change the update for the opening decision alone, put `--mirror`
last. The selected method still controls later actions and averaging.

```sh
cargo run --release --locked -- solve-frequency examples/river.json stock bet:10 50 --mirror
cargo run --release --locked -- compare-cfr examples/river.json 10 --long --frequency bet:10 50 --mirror
```

Look for `"update": "mirror"` inside `opening_frequency`. Omit the flag
for Standard, whose output omits that field. Keep the same method, goal
and limits. [See the 168 paired comparisons](opening-mirror.md#when-is-mirror-worth-trying)
including cases where the opening update took extra time.

## Set the budget

Use a [Spot JSON file](../examples/turn.json) up to 1 MiB. Start at the
flop, turn or river with empty `after` and `f32` storage. Report lines and
locks must name exact starting-street decisions. Keep the input file to
reproduce the `compare-cfr` report’s `fnv1a64` byte checksum.

For `compare-cfr`, choose 1–6 repeats, 1–9 with `--predictive` or 1–10
with `--long`. The default is one run per
method. Multiple repeats add one discarded warmup per eligible method,
then rotate the order each pass. Six repeats for six methods (42 solves)
or nine for nine (90 solves) give each method every position once.
Solves run one at a time. Each gets the full spot budget.

If adding predictions would put the trainer over `max_memory_mb`, the
command keeps the standard results. Skipped methods report `status: "memory_limit"`,
`required_bytes`, `allowed_bytes` and `prediction_bytes`. They have no warmup,
an empty `runs` list and null time and gap summaries. Other methods keep
their scheduled positions. With `--long`, a time limit before the first
check still leaves a row. Invalid inputs and other trainer errors stop
the command without a partial report.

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
  on each run. Suits must be interchangeable on the board, in both weighted
  ranges and under all locks. If none qualify, each runout stays separate.
- `gap_pct` is the mean of the two best-response gains as a percentage of
  the starting pot. `gains_chips` lists OOP then IP. Locks limit deviations.
- For a fixed round budget, set `target_exploitability` to 0 and check
  `iterations`. An exact zero or a deadline can still stop a solve early.
  The nine regular methods check after round one, every ten rounds
  and at the cap. WOP-CFR starts checking at 501.
- `wall_seconds` spans setup through trainer return. The min, median and
  max include misses. `median_target_seconds` is null unless every measured
  run hit the target. A deadline reports the last complete measurement.
  If none finished, increase `max_seconds` or reduce the tree.
- `payload_bytes` counts regrets, strategy sums and any predictions.
  Predictive runs break out `prediction_bytes`, one extra `f32` per stored
  hand-action cell. `estimated_bytes` is the trainer’s logical peak including
  scratch. It excludes navigation, temporary setup, worker stacks and
  allocator overhead. Process RSS is unmeasured.
