# Bet half the time

Suppose you have a pair of kings or a pair of threes, equally often.
The other player has queens. On K♣ T♦ 7♥ 4♠ 2♣ the kings always win a
showdown and the threes always lose. There is 10 bb in the pot. You
can check or bet 10 bb.

**You want to bet on half the deals. Which hands should you bet?** Try
to answer before opening the result.

## Try the river

1. Press **⌘K**, type `holdem locks`, press Return and choose **Remove a bluff**.
   Wait for the original solve. This time, leave the threes free to bluff.
2. Press **⌘K**, type `bet half` and press Return. This also works from
   a reply. The experiment starts at the first decision in this Study.
   You can also open **What if? → Overall rate**.
3. Keep **Bet 10 overall** and **50%** selected. Choose **Solve overall rate**.
   Look at **Opening EV (bb)**. The original strategy earns about 7.50 bb
   from this point. Betting half the time earns about 6.67 bb. This is the
   average over all deals, including the ones where you check.
4. Choose **Which hands?**. The original bet rate was about 75%. With the
   new target, the kings bet about twice as often as the threes.

| Holding | Share of deals | Bet with this hand | Adds to the 50% | Share of bets |
| --- | ---: | ---: | ---: | ---: |
| Kings | 50% | 66.61% | 33.31 points | 66.61% |
| Threes | 50% | 33.39% | 16.69 points | 33.39% |

Picture 100 deals. You bet about 33 times for value and 17 times as
a bluff. Select a row to see the prices for that hand. Return with
**Which hands?**, then choose **Back to rate → See replies**. After
your bet the queens call about 33% of the time, down from about 50%.
These are measurements at the lesson's 0.03% pot target. Other stopping
points can change the mixes.

A different rule, **make every hand bet 50%**, gives the queens an easy
call. Half of your bets are bluffs. Calling 10 bb to win the 20 bb in the
middle is profitable against that mix. Your value falls to **5 bb**.
Use [the two Terminal examples](compare-cfr.md#bet-half-the-time-across-the-range)
to compare those rules. The Terminal example fixes one exact pair of
queens and asks for a smaller gap. All six queen pairs in the lesson
face the same choices here.

Try **Why mix?** to exchange a bet between kings and threes and see
the two prices. [Compare Standard and Mirror](opening-mirror.md) to see
how accurately each method estimates this game's value.

## Find the bets on a flop

Try **Bluff with ace-high** in the same group of lessons. Open
**What if? → Overall rate**. Set **Bet 5** to **44.33%**, solve and
choose **Which hands?**. Press **⌘F** and type `AKs`. You can also look
for a rank, a pair like `JJ` or exact cards like `K♣ A♣`.

- **Deal share** counts the private deals that can actually occur.
  Suited ace-king accounts for 61 of 227 equally weighted legal deals
  here, or 26.87%. A card in one hand cannot be in the other.
- **Adds (pp)** multiplies each holding's share of deals by how often
  it makes the move. Summing across the four suited ace-kings gives
  **18.82 percentage points** of the 44.33%.
- **Move share** asks which hands you see once the player bets. Dividing
  the contribution by 44.33% gives **42.45%** of bets. Calculations use
  unrounded values. If the player never bets, this share is undefined.
- Sort by **Largest change** to find hands that adjusted most, even when
  they were rare. Filtering leaves the full solve and its denominator
  alone. **Clear** brings the other hands back.

## Trust the right number

Matching the rate is one condition. A small **gap** tells you how much
either player can still gain against the other's fixed play, averaged
over the two seats. The bettor can switch which hands make the bet but
must still hit the rate. The other player can respond freely. For example,
shifting bets toward kings can require giving up another profitable bet.
Choosing the highest displayed action EV separately for each hand can
break the rule.

**Provisional** means a solve missed its target. **Close** flags a price
change no larger than the combined best-response gains of both solves.
It is a warning about scale. A small overall gap gives no guarantee for
a rare hand. **Incomplete** means the original average was unavailable.

This one-shot experiment supports one action at the first decision of an
unraked heads-up Hold’em Study. Start from a solve without hand locks.
Draft pins stay available and sit out the experiment. A Native original
uses Compact Stock for the comparison. A Compact original keeps its
method. The original Study and its saved progress stay unchanged.

## Check the answer by hand

Let `x` be the chance of betting kings, `y` the chance of betting threes
and `t = (x + y) / 2` the requested rate. With no raises, the kings can
always call after checking and the threes can always fold. Betting into
a check can only cost the queens extra chips. After the opening bet,
the queens can fold or call. The bettor earns the smaller of

- `5 + 5y` if the queens fold,
- `5 + 5x − 5y` if the queens call.

For a fixed `t`, one expression rises with `y` and the other falls.
They meet at `x = 4t/3` and `y = 2t/3`. At 50%, this gives exactly two
thirds and one third, worth 6⅔ bb. Above 75% the kings already bet
every time, so `x = 1` and `y = 2t − 1`. The value peaks at 75%.

## How the solver keeps the rate

[GTO Wizard describes adjusting an incentive](https://blog.gtowizard.com/announcing_frequency_locking_2_0/)
as the opponent responds. Ranking the initial hand prices once can miss
that response. [Davis, Waugh and Bowling](https://arxiv.org/abs/1809.07893)
study constrained CFR with Lagrange multipliers. We use the projection
approach in [Regret Circuits](https://arxiv.org/abs/1811.02540) by
Farina, Kroer and Sandholm.

At the opening decision, the board and two weighted ranges fix the
relative mass of each legal deal. Later, changing play can change who
reaches a decision. That is why this particular rule starts at the root.

The following steps describe Standard. [Mirror](opening-mirror.md#what-changes-inside-the-solver)
uses a different update for the first decision.

1. [Project the opening strategy](../src/postflop/frequency.rs) onto the
   requested rate while keeping every hand's probabilities nonnegative
   and summing to one. Minimize squared changes weighted by compatible
   deal mass. A single price shift moves the chosen action for all hands.
2. Play and average that feasible strategy. For the opening learner
   [adjust its training feedback](../src/postflop/train/frequency.rs).
   In conditional chip units let `x` be the raw recommendation, `y` the
   feasible play, `d = x − y` and `g` the action values. Feed back
   `g − max(0, ⟨g,d⟩ / ⟨d,d⟩) d` using deal-weighted inner products.
   Keep `g` when displacement is negligible. The projection inequality
   `⟨d,u − y⟩ ≤ 0` for every feasible `u` bounds the gain from changing
   the feasible play by the regret against this feedback.
3. Measure real chip prices. The [best response](../src/postflop/frequency/opening.rs)
   ranks hands by how much the required action gains over the best
   alternative, spending the target on the largest gains first. Equal
   gains at the cutoff share the same fraction.

The projection keeps the target feasible to numerical precision. It
does not establish a new convergence rate for a discounted or predictive
method. Use the [method comparison](compare-cfr.md#compare-methods-at-one-rate)
to check the remaining gains.

## Which method finished first?

[All 38 measurements by game and method](opening-rate.csv) cover 362 timed
solves on an Apple M3 Max with 64 GiB memory. These are four examples with
different goals. Each row below compares methods within one game.

| Game and rule | Gap target, % pot | Stock | PDCFR+ | Observation |
| --- | ---: | ---: | ---: | --- |
| River, bet 10 on 50% | 0.01 | 0.580 ms | 0.034 ms | Half and PDCFR+ needed 40 rounds each. |
| Paired river, bet 9 on 35% | 0.001 | Miss | Miss | All ten missed at 3,000 rounds. WOP-CFR had the smallest gap at 0.01092%. |
| Turn, check 50% | 0.15 | 32.4 ms | 64.0 ms | DCFR+ met the goal in 90 rounds and 30.3 ms. |
| Flop, bet 5 on 44.33% | 0.1 | 311.3 ms | 490.4 ms | Stock, DCFR and DCFR+ took 160 rounds each. |

For a first try, keep Stock. Try a predictive method on the small river.
The flop used 6,677,072 estimated bytes with Stock and 9,724,992 with
PDCFR+. WOP-CFR spends its first 500 rounds training before averaging,
so only the two longer river budgets include it. Times above are
medians to target. Treat close timings as ties. In particular, a fast
miss on the paired river says little about time to target.

Reproduce from the repository root with Rust and `jq`. The last command
removes the hand lock from the existing example in memory. This is the
input labeled `locked-suits` in the table.

```sh
cargo build --release --locked --bin wsolver
x=target/release/wsolver
"$x" compare-cfr examples/river.json 10 --long --frequency bet:10 50
"$x" compare-cfr examples/long-river.json 10 --long --frequency bet:9 35
"$x" compare-cfr examples/turn.json 9 --predictive --frequency check 50
jq -cS 'del(.locks)' examples/locked-suits.json |
  "$x" compare-cfr - 9 --predictive --frequency bet:5 44.33
```

The run used Rust 1.99.1, the release profile and the solver code in
[4f5a5e2](https://github.com/wth-lg/WSolver/commit/4f5a5e2533eed2fd0c05fa2891d1a8391424c5d5).
Each method got one discarded warmup per game and one timed run at
each position in the order. The clock includes trainer setup and all
training through the last check. It excludes process startup, input
parsing, CLI validation, JSON output and the detailed street reports.
Estimated bytes exclude temporary setup, allocator and thread overhead.
Each method reached the same stop, strategy value and gap across its
repeats here. A blank `median_target_ms` indicates a miss. A percentage
in the CSV uses 50 for half. The command's frequency fields use 0.5.
