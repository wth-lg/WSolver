# How many deals really count?

Five players check, the button bets and four players call. You're the
cutoff with K♣ Q♦ on Q♠ 8♥ 3♣. Your call costs 3 big blinds (bb) and
would make a 24 bb pot. How often did the computer actually see this
situation when it checked the price?

To try the decision with the answer hidden, follow the first two steps
and press **P**. [Play five hands](call-drill.md#when-the-app-skips-a-grade)
to see how training coverage affects the score.

## Try it on the Mac

1. Open **Tools → Table → Limp pots → Train six seats → Check → Study
   this flop**. Start from the default six-player game with five limps,
   the default flop above and a half-pot bet.
2. Choose **Solve this flop → Follow actions**. Press **1** five times
   for the checks, then **2** for a 3 bb bet. Press **2** four more
   times to call in the small blind, big blind, first seat and hijack.
3. With the cutoff to act choose **Inspect range**. The street sample
   has 62,677 fresh deals, but only **109 effective** across the range.
   Most hands in those deals would seldom take all the moves you chose.
4. Choose **Use line sample**. Now there are **59,175 effective** deals.
   The app draws hands that are more likely to get here. You can switch
   back with **Use street sample**.
5. Select **KQo → Choose suits** and price **K♣ Q♦**. Look at both
   checks. Choose **Back to range → Back to line** to continue.

## Read three different answers

The first repeat gives the following estimates for **calling minus
folding**. Positive values favor calling. SE is the estimated standard
error of the difference. Both choices see the same opponent cards and
runout on each deal.

| Question | Effective deals | Difference in bb | SE in bb |
|---|---:|---:|---:|
| All cutoff hands, street sample | 109 | −0.361 | 0.700 |
| All cutoff hands, line sample | 59,175 | −1.046 | 0.027 |
| All nine offsuit king–queens, street sample | 2 | +4.071 | 6.119 |
| All nine offsuit king–queens, line sample | 30 | +3.400 | 1.971 |
| K♣ Q♦ only, line sample 1 | 12,059 | +4.178 | 0.099 |
| K♣ Q♦ only, line sample 2 | 11,929 | +4.203 | 0.099 |

The range includes many weaker hands. KQo uses just part of that
sample. Selecting K♣ Q♦ fixes the cutoff's cards on every draw in
two separate batches. The first estimate pays +3.178 bb for calling
and −1 bb for folding, including the blind-sized limp in both outcomes.

**Why does the warning stay?** Only 22 training deals supported this
specific decision with K♣ Q♦. On 90 of the first 12,059 fresh deals
an earlier action depended on a fallback. SE measures sampling noise
for the fixed strategies. Extra pricing deals cannot repair gaps in
those strategies. Start with the usual sample and try the line sample
when effective support drops sharply or the two estimates disagree.

## When does it help?

These are median paired standard errors in bb. Each arrow goes from
the street sample to the line sample. Lower means less estimated noise.
Each column for a range or class uses four batches. For K♣ Q♦ there
are eight per sampler because each repeat checks the hand twice.

| Player facing a bet | All hands | KQo | K♣ Q♦ |
|---|---:|---:|---:|
| Big blind on flop | 0.1083 → 0.0830 | 0.5837 → 0.4775 | 0.1406 → 0.1371 |
| Big blind on turn | 0.3046 → 0.1790 | 1.0090 → 0.9413 | 0.4038 → 0.3285 |
| Button on river | 0.3441 → 0.3401 | 0.7040 → 0.7407 | 0.6567 → 0.6855 |
| Cutoff after four calls | 0.5572 → 0.0269 | 4.8663 → 1.9701 | 1.3404 → 0.0990 |
| Cutoff after two folds | 0.1969 → 0.0233 | 2.3185 → 1.4828 | 0.4763 → 0.0718 |

The river shows why the app keeps both choices. Conditioning increased
the median effective count for K♣ Q♦ from 13,432 to 14,993 while the
estimated error **increased**. The effective count measures concentration
of the weights. The variability of the payouts also matters.

Use the [Rust example](../examples/after_call/reach.rs) to reproduce
the [160 rows](reached.csv). The first three cases follow the
[squeeze line](cfr-research.md#replay-the-comparisons) through 4♠ 7♣.
The big blind checks on the flop and turn, then bets 46 bb on the river.
The two six-player flops differ only in whether the big blind and first
seat call or fold. Everyone still holds two cards.

```sh
cargo run --locked --release --example after_call -- reach 8 4
```

The strategies use seed 42 and Linear CFR after the flop is dealt.
The example alternates which sample runs first. Each range draws
262,144 candidate deals and shares them with KQo. Each fixed-hand
batch draws 65,536. The intervals for separate batches within a spot
do not overlap. The clock measures pricing only. On an M3 Max using
eight workers, the median cutoff range took 12.32 ms for the street
sample and 12.02 ms for the line sample after four calls. Four repeats
do not establish a speed advantage.

## Why the estimates target the same price

With a fixed public history, each player's probability of taking those
actions depends on their own cards. Both methods keep every seat's
earlier-street weights and exclude conflicts with the board and other
hands. Folded players still block cards.

- **Street sample.** Draw hands using the weights at the start of the
  street. Multiply each accepted deal's weight by the probabilities of
  all observed actions on the street.
- **Line sample.** Multiply each player's starting weights by their own
  action probabilities first. Scale the largest remaining weight per
  seat to one. A fixed pair must have positive weight. Draw hands from
  the adjusted weights, counting each observed action exactly once.

The [sampler](../src/table/sampled/six/flop/chance.rs) rounds positive
weights up to a multiple of 2⁻²⁴. Multiply the deal weight by each
unrounded weight divided by its rounded ticket weight. A constant
per seat cancels when dividing the weighted payoff sum by the weight
sum. This ratio can be biased in small samples. The effective count
is the square of the sum of weights divided by the sum of their squares.

The [CFR overview](https://poker-ai.org/how-cfr-shapes-the-future-of-online-poker-ai/)
gives useful background on sampling. [Generalized sampling](https://poker.cs.ualberta.ca/publications/AAAI12-generalmccfr.pdf)
and [correlated chance sampling](https://arxiv.org/abs/2607.27035) study
how to sample during learning. This option changes how WSolver checks
a decision **after** learning. Switching it leaves every trained strategy
and your current line in place.
