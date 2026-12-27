# Compare Compact CFR methods

Run the same Hold’em spot through Stock, HS-15, HS-30, CFR+, DCFR+ and
DCFR. From the checkout, try a quick river or repeat a weighted turn.

```sh
cargo run --release --locked -- compare-cfr examples/river.json
cargo run --release --locked -- compare-cfr - 3 < examples/turn.json
```

With the app in Applications, use
`/Applications/WSolver.app/Contents/MacOS/wsolver compare-cfr spot.json 3`.

## Set the budget

Use a [Spot JSON file](../examples/turn.json) up to 1 MiB. Start at the
flop, turn or river with empty `after` and `f32` storage. Report lines and
locks must name exact starting-street decisions. The report omits hands
and strategies. Keep the input file to reproduce its `fnv1a64` byte checksum.

`REPEATS` defaults to 1 run per method. With 2–6 repeats the command first
warms up each method once, then rotates the order each pass. Six repeats
give each method every position once. Solves run sequentially. Each gets
the full spot budget, including warmups. Six repeats cost 42 solves.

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
- `payload_bytes` counts regrets and strategy sums. `estimated_bytes` bounds
  trainer data including scratch. It excludes navigation, temporary setup,
  worker stacks and allocator overhead. Process RSS is unmeasured.
