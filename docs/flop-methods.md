# Choosing a method on the flop

Start with **DCFR+**, then read **Local gap**. In the [first exercise](flop-lab.md)
the most frequent move at eight rounds leaves over 5 bb on the table
for one hand. Once you have a result, **Compare methods** lets you
see how sensitive that strategy is to the training rule. The table
reports opening checks across the range. Open the solution to see a
particular hand.

## How to read a result

Against the average strategy, each player gets a separate best reply.
They know their own cards and any cards or actions revealed so far.
They cannot condition a flop choice on the next card. If one player
could gain 0.03 bb and the other 0.01 bb by changing strategy, the
average gain would be 0.02 bb. In a 5 bb pot that is a 0.4% local gap.

We compare gaps at the **same round count**. Two schedules can
reach a particular goal in different times. To compare that experience,
set a goal in **Stop rule** and inspect both rounds and time. During a
comparison the app keeps the original strategy. A single new solve
can fit when a comparison cannot.

## The 34 games

Seventeen flops each appear in two games. The opening bet is half pot
on each street with no raises. Both players can check. All possible
rivers are included after each turn. Earlier actions supply the ranges.

- **Odd cases** have a 5 bb raised pot and two seats. All 49 turn cards
  are possible before conditioning on the private cards.
- **Even cases** have a 48.5 bb 4-bet pot. Four of six players have
  folded. Their ranges still affect card probabilities. The two live
  players know the turn is one of two cards. This is a different game
  from the one with all turns. Its gap applies only to this restriction.

Cases 1–18 formed the initial comparison. We kept cases 19–34 separate
to check the choice on new flops. Each of the 34 games got nine fresh
fits with six workers, Compact history and 64 rounds. The first method
rotated between games. We measured the current average every eight
rounds. That gives 306 fits and 2,448 measurements. Only the last
measurement of each fit counts in the tables.

### The decision rule

We set the following requirements before comparing the results.
For either pot, a new start had to achieve the lowest median, beat
DCFR+ on at least two thirds of flops, do at least as well on the
worst case and reach a gap of 0.5% on at least as many games. It had
to pass each requirement again in the second group of flops.

Each cell below shows the **median / largest** gap as percentages of
the flop pot. A smaller number is better.

| Method | Raised, first 9 | Raised, next 8 | Four folds, first 9 | Four folds, next 8 |
| --- | ---: | ---: | ---: | ---: |
| DCFR+ | 0.2554 / 0.4029 | 0.2351 / 0.2964 | 0.1434 / 0.3391 | 0.1988 / 0.2535 |
| HS-15 | 0.2291 / 0.3595 | 0.2300 / 0.3445 | 0.1924 / 0.3165 | 0.2090 / 0.3052 |
| HS-30 | 0.2357 / 0.3868 | 0.2632 / 0.3813 | 0.2241 / 0.3304 | 0.2321 / 0.3179 |
| Stock | 0.3145 / 0.4145 | 0.2922 / 0.3682 | 0.1677 / 0.2808 | 0.2168 / 0.3200 |
| DCFR | 0.3178 / 0.4222 | 0.3185 / 0.3635 | 0.2302 / 0.3772 | 0.2383 / 0.3854 |
| CFR+ | 0.7865 / 0.9671 | 0.7364 / 0.9134 | 0.5114 / 0.8611 | 0.5111 / 0.6071 |
| PCFR+ | 0.6361 / 0.8798 | 0.6226 / 0.7595 | 0.5061 / 0.8570 | 0.6499 / 0.8832 |
| PDCFR+ | 0.5422 / 0.7016 | 0.4476 / 0.5675 | 0.4216 / 0.6632 | 0.5642 / 0.7697 |
| Half | 0.5584 / 0.7430 | 0.4946 / 0.6483 | 0.3875 / 0.7245 | 0.4583 / 0.6058 |

**HS-15 had the lowest raised-pot median in both groups.** It beat
DCFR+ in five of the first nine and two of the next eight. Its largest
gap rose above the DCFR+ maximum in the second group. With four folds,
DCFR+ led both medians. On the new flops DCFR+ had the smallest gap
in six of eight raised pots and six of eight 4-bet pots. Both DCFR+
and HS-15 met the 0.5% threshold in all 34 games. We kept DCFR+ as
the starting choice for both pots.

No inference here covers arbitrary ranges, extra bet sizes, rake,
a third live player or changing the preflop policy. The observations
share boards and ranges. They provide a local check on a choice of
default, with no statistical guarantee on other games.

## What changes between methods?

The game and the way we measure a reply stay fixed. All nine methods
use the same [Rust update rules](../src/postflop/update.rs) as the
[Turn lab comparison](turn-methods.md).

- [CFR+](https://arxiv.org/abs/1407.5042) clips accumulated regret at
  zero. [DCFR](https://arxiv.org/abs/1809.04040) discounts positive and
  negative regrets separately. Stock uses a different averaging schedule.
- [HS-15 and HS-30](https://arxiv.org/abs/2404.09097) change the
  discounting schedule using the planned number of rounds. In case 2,
  HS-15 ended an eight-round run at **12.65638%**. At round eight of
  a 64-round run the gap was **17.59162%** with the same six workers.
  A sequence of independent short runs would trace a different curve.
- [DCFR+ and PDCFR+](https://arxiv.org/abs/2404.13891) combine clipping
  and discounting. PCFR+ and PDCFR+ also use a prediction from the last
  local regret. Half is a local experiment using half the prediction
  with PCFR+ averaging. See the [CFR review](cfr-research.md) for the
  distinction between a training rule and a choice of game model.

## How much does memory matter?

Compact rounds cumulative regrets and average weights to 32 bits.
Double retains 64 bits. Both use 64-bit chance and payoff calculations.
On cases 1 and 2 we repeated all nine methods with Double. We compared
the final results with the same Compact run for each method. The
table gives the **largest absolute differences** at round 64.

| Game | Gap in percentage points | Opening check in percentage points | First player's value in bb |
| --- | ---: | ---: | ---: |
| Raised | 0.093262 | 0.921019 | 0.000811 |
| Four folds | 0.009647 | 0.055692 | 0.000363 |

These differences are rounded up. The largest gap and frequency shifts
in the raised pot occurred with PDCFR+. DCFR+ had the lowest gap in
case 1 in both modes. Stock did in case 2. Check close results in
Double if it fits. The results on two games give no upper bound for
other cases.

In case 1, 192,798,144 action entries each save eight bytes in Compact.
This cuts the training estimate from 4,980,807,936 to 3,438,422,784
bytes. Intermediate checks reuse space for one turn. Each player still
has access to every legal move and card in the original game.

The design draws on the [Alberta public chance work](https://poker.cs.ualberta.ca/publications/AAMAS12-pcs.pdf)
and the [precision choices in postflop-solver](https://b-inary.github.io/postflop_solver/postflop_solver/).
A restricted turn list explicitly conditions the earlier game. It
does not estimate the full deck by [chance sampling](https://arxiv.org/abs/2607.27035).
[Recent GPU work](https://arxiv.org/abs/2609.11923) also highlights
reuse of a fixed game structure. These Mac runs used the CPU.

## Replay a comparison

From the source directory, build once and run a single method or all nine.

```sh
cargo build --locked --release --example linked_board
app=target/release/examples/linked_board
"$app" flop compare 2 8 6 hs-15 compact
"$app" flop compare 2 64 6 hs-15 compact
"$app" flop compare 1 64 6 all double
```

The [0.86.0 release](https://github.com/wth-lg/WSolver/releases/tag/v0.86.0)
includes the measurements and summaries. Use case, method, round,
planned rounds and history to compare rows. Each chip tick is half a
big blind. Times include intermediate measurements and can be affected
by other work. The desktop and command-line comparison may check at
different intervals, so compare results at the same horizon and read
the actual round count.
