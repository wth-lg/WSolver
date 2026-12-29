# When a bluff changes the call

On Q♠ 9♠ 4♠ you have A♣ K♣, a 10 bb pot and 50 bb left.
You act first. If you always bet half the pot with this hand,
will the other player call more or less? Try a guess before solving.

## Follow the money

1. Press **⌘K**, type **holdem locks**, press Return and open
   **Bluff with ace-high**. You can also open **Player reads** in Library.
   The first solve lets both players choose freely.
2. Open **What if?**. Keep **Hand** selected and choose **Bet 5 only**.
   This fixes just A♣ K♣ at the start of the flop. Choose **Check memory**.
   Even this one edit increases the estimate from 6.38 to 12.84 MiB.
   Choose **Back to hands → Solve with lock**.
3. Choose **See replies → After Bet 5**. Keep **All hands** for now.
   Under *Deals here*, the bet happens on 40.05% of all deals originally
   and 46.97% with the rule. Among those bets, calling rises from 61.06%
   to 62.86%. Both players can adjust everywhere the rule leaves them free.
4. Open **Call 5**. The extra **1.80 percentage points** of calls include
   **+1.90** from changing how hands play and **−0.10** from changing
   which hands face a bet. Look at K♣ T♣. Its calls fall from 39.17% to
   10.85%. K♦ T♦ and K♥ T♥ each go the other way, from 39.17% to 65.14%.
   The overall change hides these differences.
5. Select the K♣ T♣ row to see the prices. Calling is worth about
   −0.000562 bb originally and −0.002706 bb with the rule. Folding is
   worth 0 bb. A large change in frequency can accompany a tiny change
   in value. Treat close calls cautiously. The stopping target applies
   to the game as a whole, without promising six accurate decimals for
   a particular hand. **Back to changes** or Escape restores your page.
   **Use as draft** starts editing the selected decision.
6. Choose **Back to replies → Holding AcKc**. Now only deals with A♣ K♣
   in your seat count. The bet goes from 53.99% to 100% and the opponent’s
   call from 59.98% to 64.03%. They cannot hold K♣ T♣ on these deals.
   They still play against the range they face, without seeing your cards.
   Their individual action values use that full compatible range.
   **After Check** has no deals with this holding under the new rule.

A reply is another decision on this street. **See replies** appears
where at least one move leads directly to such a decision. A dash for a
missing hand means no deals on that side. A zero frequency on a live
hand means it never chooses that action. Results marked provisional
stopped before at least one solve met its goal.

## Why the memory changed

Start again with **Bluff with ace-high**. With three spades on the flop,
clubs, diamonds and hearts can trade places without changing either
player’s initial range. The 49 possible public turn cards then take 23
cases, ten spades and thirteen ranks in the other suits. Private cards
are checked on each deal. Forcing only A♣ K♣ to bet leaves diamonds and
hearts interchangeable, giving 36 cases. Choose **Class → Bet 5 only**
instead and check again. The rule covers all four suited ace-kings.
The turn needs just 23 cases again. Only A♠ K♠ has a flush here.

To try a larger study, reopen the example with no pins.

1. Choose **What if? → Hand → Bet 5 only → Pin rule**.
2. Under **Compare decisions** open **AcKc**, type `Kd Ad` and press
   Return. Choose **Use as draft → Check only → Pin rule**.
3. Choose **Check memory**. With A♦ K♦ checking, A♣ K♣ betting and
   A♥ K♥ free, all 49 turn cards need separate storage. The estimate is
   20.71 MiB. **Solve once · 21 MiB** grants that amount for this run.
   The original study keeps its 13 MiB limit. You can also remove a pin.
   A solve with pins uses the pinned rules together and excludes the draft.

The [index](../src/postflop/sharing.rs) admits only suit permutations
that preserve the flop, subsequent public cards in order, exact hand
weights in both ranges and the final rules at each locked decision.
Every legal deal still counts. Removing a branch just because its regret
is negative would require a different argument. See [CFR research](cfr-research.md).

## Reproduce the measurements

The [single-hand input](../examples/locked-suits.json) uses equal weights
within each range. Out of position holds `AKs,JJ,87s` and in position holds
`AQs,TT,KTs,76s`. The tree allows a half-pot bet on each street and no
raises. The solved game has no rake. Run these from the source directory.

```sh
cargo run --release --locked -- solve-compact examples/locked-suits.json stock
cargo run --release --locked -- solve-compact examples/locked-suits.json pdcfr-plus
cargo run --release --locked --example locked_suits -- 4 3 > four.csv
cargo run --release --locked --example locked_suits -- 1 3 > one.csv
```

The [Rust comparison](../examples/locked_suits.rs) uses Compact Stock.
The arguments select workers and repetitions. Each timing includes trainer
construction, training, gap checks and reports. It excludes input parsing,
the separate estimate and an untimed warmup for each mode. Measurement
order alternates. These are medians of three runs on an Apple M3 Max
with macOS 27.3 and Rust 1.99.1. The [four-worker](locked-suits-four.csv)
and [one-worker](locked-suits-one.csv) results include the same game from
the 2♠ turn and a separate 20-round run at each setting.

The four-worker flop runs used a 0.1% pot target and a 500-round limit. Each pair reached it in the same number of rounds. The gap
averages the gains each player could make by changing only their own
permitted actions, measured as a percentage of the starting pot.

| Flop rule | Rounds | Gap %, separate / sharing requested | MiB, separate / requested | Median ms, separate / requested |
| --- | ---: | ---: | ---: | ---: |
| Free | 160 | 0.09130 / 0.09210 | 20.71 / 6.38 | 905.102 / 299.195 |
| Bet every suited AK | 160 | 0.08989 / 0.08989 | 20.71 / 6.38 | 883.724 / 292.758 |
| Bet A♣ K♣ | 150 | 0.09764 / 0.09764 | 20.71 / 12.84 | 864.412 / 530.372 |
| Also check A♦ K♦ | 160 | 0.08392 / 0.08392 | 20.71 / 20.71 | 939.907 / 940.688 |

Compare across each row. Different rules change the game. With one
worker the single-hand pair took 2963.247 and 1895.694 ms. Sharing
helped less on the smaller turn. For the two pins, the CSV shows
`actual=Physical` even when `requested=Suits`. Reordering floating-point
sums can change measured results, as in the free row.

`payload_bytes` counts the learned arrays. `with_reports_bytes` estimates
the solver and results together. Allow extra RAM for the app and other
processes. The single-hand case used 13,461,253 estimated bytes with
Stock. With PDCFR+ the extra prediction array raised that to 19,894,373
bytes and it took 220 rounds to reach 0.09404%. Compare methods on the
same game, target and hardware before changing the default. For the
exact calculation behind Play and Share, see the
[reply comparison](../src/navigation/distribution/changes.rs).
