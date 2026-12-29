# Is it worth waiting 500 rounds?

**Start with Stock.** Try [WOP-CFR](cfr-research.md#what-changes-after-500-rounds)
on hands where you’re willing to wait for a tighter result. On one paired
river, it cut median time from 12.10 ms to 6.42 ms. On a wider river
it missed the same target ten times. [See all ten methods](long-cfr.csv).

## Try the paired river

On Mac, press **Command-K**, type `wop` and press Enter. Choose **Paired
river → Share suits → Run both**. Press **H** to [compare the two
strategies for a hand](local-tools.md#compare-one-hand-across-methods).

On **J♦ 7♠ 5♦ 2♣ 2♠**, the pot is 10 chips. Each player has 60 behind.
The first player can check, bet 3 or bet 9. The tree allows up to two
raises after the opening bet. Run the [same game](../examples/long-river.json)
from the project root.

```sh
cargo run --release --locked -- compare-cfr examples/long-river.json 10 --long
```

The target was 0.001% of the pot. Each method started from scratch. The
gap is the mean gain from switching to a best response, as a percentage
of the pot. The gains below are in chips. OOP acts first and IP acts last.

| Method on hR3 | Median ms (range) | Rounds | Averaged | OOP gain | IP gain | Gap |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Stock | 12.10 (11.95–12.21) | 1,590 | 1,590 | 0.000046 | 0.000138 | 0.000920% |
| WOP-CFR | 6.42 (6.33–6.58) | 1,000 | 500 | 0.000072 | 0.000104 | 0.000884% |

WOP-CFR’s extra prediction array increased learned storage from 11,400 to
17,100 bytes. The logical trainer estimate rose from 40,194 to 45,894 bytes.
It trained throughout the first 500 rounds. Skipping those early response
checks can also save time. This experiment compares the whole methods
and cannot separate that saving from the effect of the learning rule.

Both openings checked about 52% of the time (52.05% for Stock and 51.92%
for WOP-CFR), weighting each compatible pair of hands by its two range
weights. For **K♦Q♦**, the check frequencies were 99.70% and 98.29%.
A small gap over the whole game can coexist with different answers for
one hand. To decide whether a difference matters, compare [the values
of the actions](compare-cfr.md#check-method-in-study) too.

## Eight deals with repeated timings

We fixed the comparison set before measuring. The table shows median
milliseconds through trainer return, including setup and all warm-up
rounds. The fastest method had to hit the target on **every** repeat.
The [CSV](long-cfr.csv) includes every method, even when it missed.

| Game | Target | Stock | WOP-CFR | Fastest to target | Median ms |
| --- | ---: | ---: | ---: | --- | ---: |
| hR1 | 0.001% | 0.071 | 0.275 | HS-15 | 0.022 |
| hR3 | 0.001% | 12.10 | 6.42 | WOP-CFR | 6.42 |
| hR5 | 0.001% | 106.55 | 10 misses | DCFR | 105.33 |
| hR7 | 0.001% | 135.88 | 166.44 | DCFR | 130.13 |
| hT1 | 0.005% | 23.67 | 88.59 | HS-15 | 12.95 |
| hT3 | 0.005% | 93.71 | 107.44 | Stock | 93.71 |
| hF1 | 0.03% | 677.25 | 801.79 | Half | 451.70 |
| hF6 | 0.03% | 661.48 | 570.89 | PDCFR+ | 104.24 |

Stock, HS-15, DCFR and DCFR+ all hit 80 of 80 targets. WOP-CFR hit 70
and beat Stock’s median time on two of their seven shared finishes.
On **hR5** (T♦ 9♥ 8♦ A♥ K♦) WOP-CFR stopped at 3,000 rounds with a
0.001356% gap after a median 138.94 ms. With **A♦5♦**, its frequency
of betting 6.6 chips was 55.24% against Stock’s 63.81%. Treat the
missed result as provisional.

### Same round limit

We also ran each method once with a 1,200-round cap, a zero target and
30 seconds. WOP-CFR had a smaller gap than Stock on hR3, hF1 and hF6,
and a larger gap on hR5, hR7 and hT3. On hR1 and hT1 its measured gap
was zero at 501, so it stopped early. HS-30 stopped early on hR1 as
well. A computed zero is subject to single-precision rounding.

A method can leave a smaller gap after 1,200 rounds yet take longer
to reach a practical target. On hF1 the gaps at round 1,200 were 0.006109% for Stock and
0.000809% for WOP-CFR. Stock had already reached the requested 0.03%
at round 350, before the first measurement WOP-CFR could offer.

## Repeat the comparison

The inputs come from the [0.17.0 Mac archive](compact-mac.md#repeat-one-held-out-flop).
These are previously studied games. In an initial single run on all 24
hR, hT and hF cases, Stock reached 24 targets and WOP-CFR reached 23.
We repeated the eight cases above with ten measured solves per method
and deal after one discarded solve per method. The order rotated through
all ten positions. The fixed-round run used the same eight. The paired
river is a useful example of a win, selected after seeing the results.

To repeat hR5 with `jq`, put that archive in Downloads. For another
case, change the key and target using the table. To repeat the fixed-round
run, set the three limits above and use one repeat.

```sh
archive="$HOME/Downloads/CFR-Mac-20261227.zip"
unzip -p "$archive" cases.json |
  jq '.hR5 | .isomorphism = true | .target_exploitability = 0.001 |
      .max_iterations = 3000 | .max_seconds = 4' |
  cargo run --release --locked -- compare-cfr - 10 --long
```

We used [7012cf0](https://github.com/wth-lg/WSolver/commit/7012cf03adc0cd4376dc724ef2ca993c20619726),
Rust 1.99.1 and macOS 27.3 on one M3 Max with 64 GiB. Each timed solve
had 512 MiB, four seconds, 3,000 rounds and eight requested threads.
River training uses the calling thread. All cases requested suit sharing,
used full chance traversal and f32 storage, without rake or locks.
`compare-cfr` omits node reports. Each repeat produced the same rounds,
gains and gap within its method and case. Wall times vary with other work
on the Mac. Small differences, especially below a millisecond, are
sensitive to timing noise. See [how to read the fields](compare-cfr.md#read-the-json).
