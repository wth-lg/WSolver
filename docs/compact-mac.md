# Choosing a Compact method on Apple Silicon

**Start with [Stock in Compact](local-tools.md#choose-a-study-solver).**
Stock met every target. DCFR+ was faster on 9 of 24 held-out spots,
including 5 of 8 flops.
On the `4c 3h 2s` flop (`hF3`), median time fell from 83.02 ms with
Stock to 45.11 ms with DCFR+. On the `5d 6h 8d 9s` turn (`hT1`), it rose
from 19.37 to 45.66 ms. Try alternatives on your own betting tree.
For a rare decision, [check the hand itself](compare-cfr.md#check-method-in-study).
Meeting the whole-game target gives no error bound for that hand’s EV.

A [60-spot follow-up](sap-study.md) tests how much weight to give a prediction
and compares it with Stock and DCFR+.

## What held up on new spots?

We fixed 36 synthetic heads-up Hold’em spots in advance, varying boards,
weighted ranges, stacks and bets around a 10-chip pot with no rake.
The 12 development spots (`c`) included four per street with at most one
raise per street. The 24 held-out spots (`h`) included eight per street.
One flop allowed a raise and two rivers allowed two raises each.

We ranked methods on development spots by fewest misses, then by
geometric mean of the five-run medians, weighting spots equally and
charging four seconds per miss. All 540 runs met the target. DCFR+, the
challenger chosen in advance, led at 17.82 ms against Stock’s 18.96 ms.
Before checking the held-out spots, we also picked the fastest method
per street. That gave us Half on rivers and Stock on turns and flops.

**1,074 of 1,080 held-out runs met the target.** We counted every
miss and compared speed only where both methods passed all five times.
For each such spot, divide Stock’s median time by the alternative’s.
The table gives the geometric mean of those ratios. Above 1 favors the
alternative.

| Method | Misses in 120 runs | Faster than Stock on paired spots | Time ratio |
| --- | ---: | ---: | ---: |
| Stock | 0 | — | 1.000 |
| HS-15 | 0 | 4/24 | 0.733 |
| HS-30 | 5 | 2/23 | 0.650 |
| CFR+ | 1 | 0/23 | 0.579 |
| DCFR+ | 0 | 9/24 | 0.968 |
| DCFR | 0 | 11/24 | 0.984 |
| PCFR+ | 0 | 1/24 | 0.581 |
| PDCFR+ | 0 | 2/24 | 0.571 |
| Half | 0 | 3/24 | 0.715 |

The street rule beat Stock once, tied by design on 16 spots and lost on
seven (ratio 0.868). DCFR+ ranged from 0.424 to 1.840 by spot. This
variation and the small sample favor keeping alternatives manual.

HS-30 hit the 600-round cap on all five `hF6` runs at 0.166437% against
a 0.1% target. One CFR+ run on `hF5` timed out after 4.010 s. Its last
complete check at round 110 showed 0.158669% against 0.15%.

## Repeat one held-out flop

Download [CFR-Mac-20261227.zip](https://github.com/wth-lg/WSolver/releases/download/v0.17.0/CFR-Mac-20261227.zip)
from the 0.17.0 release. From the
repository root with Rust and `jq`, try the archive in Downloads.

```sh
cargo build --release --locked
archive="$HOME/Downloads/CFR-Mac-20261227.zip"
for method in stock dcfr-plus
do
  unzip -p "$archive" cases.json | jq -c '.hF3 | .isomorphism = true' |
    target/release/wsolver solve-compact - "$method" |
    jq '{method_key, stopped, iterations, exploitability_pct, actual_suit_sharing}'
done
```

Stock reached 0.117923% after 60 rounds and DCFR+ reached 0.122052%
after 30. Both cleared 0.15%. Request sharing explicitly when extracting
a case. This flop uses physical storage because the weighted ranges and
board have no interchangeable suits.

[`solve-compact`](compare-cfr.md#solve-one-method-and-inspect-queens)
builds reports automatically and prints the requested lines. Its
`seconds` tracks the last checkpoint. `compare-cfr` omits reports.

## How we measured

On December 27, 2026 we ran `c38b6f2587412900d3f579a8d2b311f05a510ebb`
on one M3 Max (16 CPU cores, 64 GiB, macOS 27.3, Rust 1.99.1) alongside
builds and verification work. Background load can obscure small time
differences. We ran one fresh process at a time, rotated methods and
discarded one warmup per method and spot. See `cases.json`, `plan.json`,
`arms.json` and `candidate.json` for inputs and choices. Use `rep >= 0` in
`c.jsonl` and `h.jsonl` for measured runs. `comparison.csv` summarizes them.

- **Timing.** `elapsed` starts before `Trainer::with_suit_sharing` and ends
  when `run_with_reports` returns. It includes setup, training, both best
  responses and starting-street reports. Process launch, JSON and final
  assertions fall outside it. We requested eight threads and used `f32`.
  Eleven spots shared suits and 25 used physical storage.
- **Stopping.** Each spot fixed a target of 0.01–0.15% of the starting
  pot and a cap of 500–4,000 rounds across methods. Compact measured mean
  best-response gain against the average strategy at round one, every
  tenth round and the cap, stopping at the first passing check.
  The four-second limit includes setup and can overrun as work finishes.
- **Memory.** The logical limit was 512 MiB per solve. The largest
  estimate was 34,352,731 bytes. Peak process memory from macOS
  `time -l` reached 38,387,712 bytes. Both occurred on `hF4`. The
  [predictors](cfr-research.md#what-does-compact-predict) add 50% to
  learned table storage alone.
- **Checks.** The largest mismatch between total EV and the pot was
  0.0000283% of the pot. The largest difference between a reported gain
  and best-response EV minus strategy EV was 0.0000381% of the pot.
