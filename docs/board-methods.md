# Which method should I try on a new board?

Start with **Auto** in [Deep preflop](preflop-focus.md). In this tool the
solver trains **one betting round at a time**. At a later card, it keeps
the earlier actions and strategies. The players could not see that card
when they decided what to do.

**Board options → CFR method** lets you keep one rule across streets.
You can change the budget without changing the cards. **Use automatic**
returns to the recommendations. To compare two strategies, start at the
same decision, keep the betting menu and earlier play fixed, and change
one setting. First check how much an opponent could gain by changing
their play. A higher price for the example hand alone cannot tell you
which strategy is closer to equilibrium.

## What Auto picks

| Players still in | Flop | Turn | River |
| --- | --- | --- | --- |
| Two | Linear CFR | At 1,024 batches or more use Linear after check, bet, call and Stock DCFR otherwise. At 128 use Half prediction. | Half prediction |
| Three | Linear CFR | Linear at 256 or more. PDCFR+ at 32. | Half at 256 or more. PDCFR+ at 32. |
| Four | Linear CFR | Linear CFR | At exactly 128 batches, Half if all four checked both streets at a table of four or six. Linear otherwise. |
| Five or more | Linear CFR | Linear CFR | Linear CFR |

Those counts describe the available presets. Choosing a method manually
overrides this table. An opened file keeps each saved choice so a new
recommendation will not change its replay. Several defaults are starting
points for untested hands, stack depths, sizes or budgets. In particular,
the evidence for two players facing a flop bet comes from a **check,
half-pot bet and call**. A bet of a different size can change the answer.

## Reading the measurements

The [5,886 measurements](https://github.com/wth-lg/WSolver/releases/download/v0.84.0/Board-methods.csv)
form **900 groups**. One group compares training rules on the same
public history, board, earlier fits and training stream. Each batch uses
16 deals per pair of active players. In the last comparison we also gave
Linear a longer prefix of the same stream. Groups can share cards or
training data. They are not independent samples from all possible games.

The **measured** column is in percent of the pot at the start of that
street. Smaller generally means there is less to gain by changing a
strategy. There are two different calculations.

* **Exactly two dealt.** Find the best response of each player against the
  other's fixed strategy over every compatible pair of hands and board
  finish. Take the mean of the two possible improvements. This is
  exploitability in this round of this two-player, constant-sum game.
* **Extra seats.** For each active player, find a response on one set of
  deals and measure the change on a different set. The table reports the
  mean signed gain over those seats. A noisy response can lose money on
  the new deals. All 23 negative measurements are included. This number
  cannot certify a multiplayer equilibrium. Even with two players left,
  extra folded hands require the sampled calculation here.

**selected** uses the first set. **error_mean** averages the individual
standard errors and is not the error of the overall mean. **check_draws**
gives draws per block and pair. **exact** refers to evaluation. Both paths
still train for a finite number of batches. **flop** contains all cards
known at that point, so a row with eight card characters is a turn. Times
are in seconds for training that round on a shared M3 Max. They exclude
the earlier fits and the response check.

## What changed after a bet?

Use 100 bb stacks, no ante, no rake, one half-pot bet and one 2.5× raise.
The two-seat and three-seat tables start with a 2.5 bb raise and calls.
With six seats the pot is 48.5 bb after a 4-bet, a call and four folds.
Both live hands have 76 bb behind. Keep the folded cards in the deal.

Across 18 boards compare a flop that checked through with a bet and calls.
With two live hands the first player checked before the bet. With three the
first player bet and both opponents called. All the players checked the
turn before the river comparison. Fit the flop with Linear and the turn
with Linear after a bet or with three players, otherwise Stock. Use 1,024
batches with two live hands and 256 with three. Each sampled check uses
4,096 proposals per block and pair.

| Seats dealt | Flop | Turn Stock median | Turn Linear median | River Half median |
| --- | --- | ---: | ---: | ---: |
| Two | Checked | 0.0653% | 0.1004% | 0.0113% |
| Two | Bet and call | 0.0465% | 0.0183% | 0.0092% |
| Three | Checked | 0.4578% | 0.3667% | 0.4219% |
| Three | Bet and calls | 0.4753% | 0.3013% | 0.3150% |
| Six | Checked | 0.0812% | 0.1003% | 0.0139% |
| Six | Bet and call | 0.0692% | 0.0087% | 0.0207% |

Of the four candidates on the two-seat turn, Stock led on 13 of 18 boards
after checks. Linear led on 15 after a bet and call. Linear's worst gap
after that bet was 0.1633%, larger than Stock's 0.0729%. With four
folded seats Linear led on all 18 after a bet. Half had the smallest
river median in all six panels. PDCFR+ won more individual boards in
three of them. With three players and only 32 batches the ranking changed
with the history. Keep PDCFR+ available for that quick look.

## Four players on the river

Would a longer run of a simpler method be just as useful? Compare 128
batches of Half prediction against 192 of Linear. Start with a 2.5 bb
open and three calls. With six seats, the two players after the opener
fold. Always check through the turn. Average two different starting
offsets on each of nine new boards. Each response block uses 2,048 draws
per pair.

| Seats dealt | Flop | Mean Linear 128 | Mean Linear 192 | Mean Half 128 | Boards Half beat Linear 192 |
| --- | --- | ---: | ---: | ---: | ---: |
| Four | Checked | 1.9075% | 1.4637% | 1.0912% | 8 of 9 |
| Six | Checked | 1.8229% | 1.3560% | 1.1260% | 7 of 9 |
| Four | Bet and calls | 1.3813% | 0.9013% | 0.8984% | 3 of 9 |
| Six | Bet and calls | 1.3820% | 0.9565% | 0.9602% | 4 of 9 |

On the two checked lines, median times were 1.28 and 1.20 seconds for
Half, 1.23 and 1.36 for longer Linear. PDCFR+ had the smallest mean with
two extra folds. Half held up better across both checked configurations.
After a bet there was no consistent win at comparable cost.

## Repeat a group in Rust

Run these from the project directory. The final number selects a board
starting at 1. Omit it for the full series. Output is CSV.

```sh
cargo run --release --locked --example linked_board -- compare matched-bet 2 1
cargo run --release --locked --example linked_board -- compare cost-check 6 1
```

| Series | Seats | Fits |
| --- | --- | ---: |
| initial, following | 2, 3, 6 | 1,944 + 972 |
| standard, first-bet | 2, 3, 6 | 405 + 216 |
| matched-check, matched-bet | 2, 3, 6 | 432 + 432 |
| quick-check, quick-bet | 3, 4 | 459 + 306 |
| confirm-check, confirm-bet | 3, 4 | 216 + 216 |
| cost-check, cost-bet | 4, 6 | 144 + 144 |

The [example](../examples/linked_board/compare.rs) and its
[series settings](../examples/linked_board/compare/history.rs) give the
exact cards and rules. Start with an individual series. Comparisons
between separate series may change the preceding policies or budgets.

## Where speed came from

With two dealt seats on a flop, 49 cards remain before accounting for
private hands. Because there are no later bets in this model, the order
of the last two cards does not affect the payoff. The solver can visit
1,176 pairs once each, excluding the private cards of both players and
weighting by legal joint probability. For specific hole cards on both
sides only 990 pairs remain. On the turn, 48 possible rivers reduce to 44.
On the river there is one finish. The finite training process and the
cost of pricing its final strategy are separate.

On a raised pot with two seats, compare 4,096 pricing draws with the full
calculation on the same strategies. Use Q♠ 8♥ 3♣, then two checks, 4♠,
two checks, J♦. Median times from ten alternating pairs on a shared Mac
with eight workers requested follow.

| Street | Sampled path | Full path | Check with K♣ Q♦ over all legal deals |
| --- | ---: | ---: | ---: |
| Flop | 330.81 ms | 103.69 ms | +2.8727 bb |
| Turn | 228.84 ms | 2.90 ms | +4.2296 bb |
| River | 0.188 ms | 0.185 ms | +4.8257 bb |

The river already skipped duplicate work on the sampled path. In a
separate 15-node river test, eliminating those duplicates reduced
planned storage from 21,421,728 to 4,115,432 bytes. That shortcut does
not apply to a table of six with four hidden folded hands. For bigger
tables, skipping untouched action rows and pricing response draws in
parallel helped most with four or five active players. The new code
preserves the original order when summing the results.

[Price timing data](https://github.com/wth-lg/WSolver/releases/download/v0.84.0/Board-prices.csv)
· [CFR papers and implementations](cfr-research.md)
· [Training both streets together in Study turn](two-streets.md)
