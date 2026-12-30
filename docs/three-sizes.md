# Which bet would you keep?

Press **⌘K**, type **sizing lesson** and press Return. You have pocket
aces or pocket nines. The board is **3♥ Q♣ 9♦ T♣ 5♠** and there are 10
big blinds (bb) in the pot. You act first. You can check, bet 3 bb,
bet 8 bb or move all-in for 24 bb. If you only learned one bet size,
which would earn you the most?

The other players can fold or call. Seat 2 has pocket jacks or suited
8–3. Seat 3 has pocket tens or suited A–K. Pick a size and choose
**Check my pick**. WSolver plays out four separate games on your Mac.
The players learn a strategy for the original game and for each of
the three games where you can check or use just one size.

## Change one rule

Try **All-in raises**. Each player can now respond to a bet by raising
all-in. Leave the cards and stacks alone. Make another prediction. You
can switch between answers without repeating either calculation.

| Seat 1 can check or use | Return without raises | Return with all-in raises |
| --- | ---: | ---: |
| 3 bb | 3.1162 bb | 2.3947 bb |
| 8 bb | 2.3942 bb | 2.3944 bb |
| 24 bb | 2.3943 bb | 2.3953 bb |
| All three sizes | 3.1169 bb | 2.3944 bb |

**Without raises**, keeping 3 bb comes within 0.0008 bb of the original
return. Seat 1 uses it about 99.76% of the time. The next best single
size trails by 0.7219 bb. The most any player could still gain by changing
their own play alone in any of these four games is 0.0015 bb.

**With raises**, Seat 1 checks more than 99.999% of the time in all
four games. The top two single sizes are 0.0006 bb apart. One player
could still gain 0.0024 bb. **Too close to call** is a better answer
than picking the largest displayed number.

Return is the player's expected share of the pot less future chips they
put in, measured from the beginning of the study. These small differences
depend on the accuracy settings and the strategies learned by all three
players. The gap between a player’s return and their best reply measures
what they can gain against the two current opponents. It gives no
guarantee about their return at a three-player equilibrium.

## See why the opening bet disappears

On either answer, choose **Force 3 bb**. Seat 1 must now bet 3 bb with
every hand. The two new solves have the same restriction. Your first
two answers stay intact.

Seat 2 almost always folds. With no raises, Seat 3 calls about 53% of
the time. With raises, Seat 3 moves all-in to 19 bb about 71% of the
time after the fold. Look at the bars to see what goes into that total.

* **Pocket tens** make three tens. They beat both of Seat 1’s hands.
  Seat 3 shoves almost every time with them.
* **Suited A–K** loses to both hands at showdown. Seat 3 shoves about
  38% of the time when holding it. That is a bluff frequency *with A–K*.
  It answers a different question from “what fraction of shoves are bluffs?”
* **Pocket nines** make three nines. They catch the bluff, and Seat 1 calls
  the extra 16 bb about 81% of the time with them. **Pocket aces** beat
  the bluff too, but they remove two of the four possible suited A–K hands.
  Seat 1 almost always folds them.

With the bet forced, Seat 1’s return falls from **3.1176 to 0.8235 bb**
when raises become legal. That 2.2941 bb difference measures the rule
change while always betting. To price the freedom to check, stay in the
raising game and compare 0.8235 with 2.3947 bb in the first row above.
The option to check is worth about **1.57 bb** in this experiment.

## Try your own sizes

1. Choose **Back to answer → No raises → Edit example**. Review the
   cards and choose **Check setup → Use setup** to work with a copy.
   You can also start directly in [Three-way study](three-way.md).
2. Choose **Solve study → Explore hand → Compare sizes** at a decision
   with several bets or raises. **Keep 1** preserves checking, calling
   and folding where available. The amount for a raise is the total
   committed on this street.
3. First ask how much each hand would miss its best move **if everyone
   kept playing the old strategy after this choice**. Keeping 8 bb alone
   costs 0.5195 bb on average here. **Affected hands** shows who pays.
   A rare hand with a large loss may contribute very little overall.
4. Choose **Re-solve 4 games**. Everyone can now adjust from the start.
   Keeping 8 bb loses about 0.723 bb relative to having all three sizes.
   Inspect a row to see how frequently the decision occurs on this
   board, the action mix, and all three returns from the start. On a
   later decision a small change in overall return can hide a large
   change on the particular line.
5. To try one row, choose **Review setup → Done**. **Cancel** takes
   you back to the comparison. **Check setup → Use setup** applies
   the restriction. Choose **Saved setups → Save a copy** to keep it.
   Only that seat at that board and action sequence loses the omitted
   sizes. **Locked out** means the rule prevents using a move. A very
   small percentage means the move is available.

## Run the same example in Terminal

From the checkout, run

```sh
cargo build --release --locked --bin wsolver
solver=target/release/wsolver
study=examples/three-study-sizing.json
board='3h Qc 9d Tc 5s'
"$solver" three-study "$study" --sizes 0 "$board"
"$solver" three-study "$study" --sizes 0 "$board" --keep 1
"$solver" three-study "$study" --sizes 0 "$board" --keep 1 --margin-bb 1
```

The [example](../examples/three-study-sizing.json) uses PDCFR+, up to
six workers, 512 MiB for solving and 2,000 rounds per solve. It checks
after one round and every 25 rounds for a maximum gain of 0.025% of
the starting pot. To allow all-in raises, edit a copy and set
`"river": "3bb, 8bb, all-in / all-in"`. To force the 3 bb bet,
add this top-level field to either copy.

```json
{
  "locks": [{
    "seat": 1,
    "board": "3h Qc 9d Tc 5s",
    "line": [],
    "hands": "all",
    "actions": [
      {"action": "check", "fixed_bp": null},
      {"action": "3bb",   "fixed_bp": 10000},
      {"action": "8bb",   "fixed_bp": null},
      {"action": "24bb",  "fixed_bp": null}
    ]
  }]
}
```

Run `three-study` on the locked file without `--sizes`. Follow the
`child` numbers for the bet, fold and raise with `--at NODE "$board"`.
A lock uses the actual moves and cards. Node numbers can change when
you edit the tree.

* **Local** gives all subsets, including no bets. Each hand compares its
  best legal move before and after the restriction. Weight those losses
  by how often each hand reaches that decision. The frequency removed
  from the original mix is a separate statistic.
* **Comparison** solves the original game and each distinct subset of
  the requested size. Five prices and **Keep 2** take
  eleven games. The time limit applies to each solve. The `rule` on a
  trial can be appended to a copy of the original study’s `locks`.
* **Status** reports a measured leader only if all games reached the
  selected accuracy and played the decision, and the top two differ
  by more than both the largest remaining gain and your margin.
  The final command sets a 1 bb floor, so even the 0.7219 bb lead
  counts as close.

## Do all nine methods agree?

**PDCFR+, PCFR+ and Half** reached the target on every game. Each
favored 3 bb when players could only call or fold. Each found the
three bets too close to separate when raises were available.
PDCFR+ took the least time on both decisions here. That result is
specific to these cards, these sizes and this accuracy target.

**Stock** also put 3 bb about 0.72 bb ahead without raises. But it
hit the target in only two of the four games, even after allowing
2,000 rounds apiece. That makes the result inconclusive at the
requested accuracy. For this lesson, 0.025% of a 10 bb pot means
**0.0025 bb**. A smaller gain is better.

| Method | No raises, hits | Max gain (bb) | ms | All-in raises, hits | Max gain (bb) | ms |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| PDCFR+ | 4/4 | 0.00154 | 25.580 | 4/4 | 0.00238 | 122.334 |
| PCFR+ | 4/4 | 0.00236 | 48.694 | 4/4 | 0.00241 | 197.920 |
| Half | 4/4 | 0.00214 | 63.972 | 4/4 | 0.00247 | 274.140 |
| Stock | 2/4 | 0.00323 | 272.677 | 0/4 | 0.00945 | 1242.953 |
| HS-15 | 2/4 | 0.00759 | 259.088 | 0/4 | 0.00962 | 1249.757 |
| HS-30 | 2/4 | 0.01688 | 257.151 | 0/4 | 0.01119 | 1249.893 |
| CFR+ | 2/4 | 0.00368 | 321.874 | 0/4 | 0.00929 | 1245.625 |
| DCFR+ | 2/4 | 0.00410 | 262.671 | 0/4 | 0.00902 | 1248.494 |
| DCFR | 2/4 | 0.00396 | 290.480 | 0/4 | 0.01091 | 1244.273 |

Each column of hits counts the original and the three alternatives
once. Max gain is the largest single-player improvement available in
any of the four games, respecting the chosen restrictions. Times are
medians of three runs on an Apple M3 Max with 64 GiB and Rust 1.99.1.
They include setup, learning, best replies and the decision report.
The clock excludes reading or printing files. These small trees use
one training worker per game even with a limit of six.

[Download all 54 comparisons](three-sizes.csv) or run the
[Rust example](../examples/three_sizes.rs). It rotates the method
order on each pass. Across 216 games, each comparison matched the command line on
the four returns and bet rates, total rounds, memory estimate and
outcome within one billionth in the reported units. Repeats measure timing variation on the
same deals. They add no new boards.

```sh
cargo run --locked --release --example three_sizes -- 3 > sizing.csv
```

For larger ranges, see the [nine full rivers](three-way.md#which-method-finished-first-on-full-rivers).
To compare learning rules with different memory costs and update orders,
see [Which CFR research helps?](cfr-research.md).

## How much faster is it to run the games together?

In **Compare sizes**, look beside **Back to sizes**. The limit tells
you how many games can run together. The result also shows the estimated
space for the new solves. WSolver keeps your open study and reserves its
space first. For the lesson with no raises and six workers, setting
**Memory** to 6, 10 or 512 MiB in the app allowed one, three or four
games at a time. The four together needed an estimated 8.2 MiB.

The app and `--keep` can share spare workers across independent games
when there is one river board, each game trains on one worker, and
there is no time cap. Otherwise they run the games in sequence. Set
`"workers": 1` to do that explicitly. Earlier streets and wide river
ranges can already use several workers **within** a game. With a time
cap, each game gets its own clock.

For a batch, WSolver checks every game against an equal share of the
memory budget, including a 2 MiB stack for each concurrent game. The
CLI's `game_limit` is the maximum number of simultaneous games.
`batch_peak_bytes` covers solver data and extra worker stacks, excluding
the process itself, inputs, summaries and allocator overhead. The CLI
doesn't keep a study open while running the comparison, so it can
sometimes fit an extra game. You can stop a comparison and retry it.
The app shows the results once every game finishes.

| Method | No raises (ms) | Speedup | All-in raises (ms) | Speedup |
| --- | ---: | ---: | ---: | ---: |
| PDCFR+ | 7.984 | 3.20× | 34.557 | 3.54× |
| PCFR+ | 13.788 | 3.53× | 53.925 | 3.67× |
| Half | 22.435 | 2.85× | 90.355 | 3.03× |
| Stock | 119.415 | 2.28× | 312.554 | 3.98× |
| HS-15 | 118.865 | 2.18× | 314.476 | 3.97× |
| HS-30 | 119.038 | 2.16× | 314.688 | 3.97× |
| CFR+ | 119.683 | 2.69× | 312.734 | 3.98× |
| DCFR+ | 119.140 | 2.20× | 315.866 | 3.95× |
| DCFR | 119.369 | 2.43× | 310.128 | 4.01× |

[Download the parallel runs](three-sizes-parallel.csv). Each row
in that file used up to four games at a time. For each cell above,
take the median of three runs on the same Mac. Speedup divides the
earlier serial median by that time. For example, with raises PDCFR+
took **34.557 ms** instead of 122.334 ms. These separate runs include
timing noise. Even the 4.01× reading on four workers can vary with
system load. Neither these timings nor the fastest method transfer
automatically to other games.

All 54 comparisons matched the [serial results](three-sizes.csv)
on the reported returns, bet rates, rounds, gains and decisions.
Running more games at once allowed the slower methods to finish sooner.
The methods that missed the accuracy target still missed it.

```sh
cargo run --locked --release --example three_sizes -- 3 --parallel > together.csv
```

## Why solve every game?

GTO Wizard describes [testing candidate sets in small depth-limited
trees](https://blog.gtowizard.com/introducing_dynamic_sizing_2/) and
[extending automatic sizing to three-way play](https://blog.gtowizard.com/custom-solutions-upgrade-and-easier-preflop-icm-setup/).
WSolver lets you specify the candidates and follows the full study
through the river for each comparison. This costs more work as you
add sizes or start earlier. For finding new bet amounts, see
[Hawkin, Holte and Szafron](https://poker.cs.ualberta.ca/publications/AAAI12-betsizing.pdf).
For the limits of regret minimization with more than two players,
see [Gibson](https://arxiv.org/abs/1305.0034).
