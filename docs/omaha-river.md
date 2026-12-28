# Why call with the queens this time?

Try [Practice Omaha calls](omaha-calls.md) first. With **Q♥ Q♦ T♣ 8♣** on
**2♣ 7♦ 9♥ J♠ Q♠**, calling the pot-sized bet loses 70 chips on average
against the seven hands in that exercise. What if both players could
start with any four cards and decide when to bet?

1. Choose **Tools → Omaha → Quick river → All hands**. This starts a solve.
   Out of position (OOP) acts first. In position (IP) acts second.
   Both players start with 100 chips behind and the pot is 100.
2. Wait for **Target met**. Enter `Tc8cAcAd` in **Find OOP hand**.
   The solver uses T♣ 8♣ from your hand and 9♥ J♠ Q♠ from the board.
   In this run OOP bets 100 more than 99.99% of the time.
3. Select **Bet 100**. You now see IP's decision against **all hands that
   take that action**, weighted by how often each bets. The hand you
   inspected in step 2 stays hidden from IP.
4. Enter `Tc8cQhQd` for IP. It makes the same straight. Calling earns
   **53.23 chips** over folding in this model. The starting ranges and
   how the bettor chose to bet explain why the answer changed.

Use [Price a call](omaha-calls.md) when you already know which hands
bet. Use Quick river to work out who bets, who checks and how the
opponent responds. Here `*` gives all legal hands equal starting weight.
It makes a useful experiment. Play on earlier streets would usually
filter the hands reaching the river.

## Set up another hand

- Replace either range. Try `AcAd*` for every hand containing those two
  aces, or `AcAd6d6s:0.3,QcJs9s8c` for two weighted hands. Cards on the
  board and shared cards between players cannot be dealt again.
- Set the stack, pot and bet sizes. The stack caps each bet. **Capped
  bets** shows how two sizes become the same all-in. Enable **IP only**
  to force the opening check. Try the [pot bluff](local-tools.md#price-an-omaha-bluff).
- Check the hand counts and memory estimate. If the round limit is
  too high, choose the suggested maximum or narrow a range. **Solve
  river** starts a fresh solve. Cancel or change the setup to discard it.

This is heads-up four-card Omaha high. Each player must use exactly two
private cards and three board cards. A player facing a bet may fold or
call. There are no raises or rake. [Explore streets](local-tools.md#explore-omaha-streets)
supports raises and earlier decisions on smaller ranges.

## What the gap tells you

Both players learn by comparing actions with the policy they played.
WSolver reports their average strategies. It holds one strategy fixed
and finds the other player's best response, then switches sides. The
**gap** is the mean of the two possible improvements as a percentage of
the starting pot. At a 100-chip pot, a gap of 0.01% means an average
improvement of 0.01 chip. A particular hand can still have a much
larger error. A measured gap only covers the game you entered.

Choose **Method → Compare all 7**. Look for the runs that met the target
before comparing their times. A round ends after both players update.
WSolver checks the gap every 32 rounds and at the end. A time limit
applies to each method separately. Finishing the current round and
measuring the gap can take the run past that limit. **Provisional**
means the recorded gap still exceeds your target. **Solve** on a result
row reruns that method. Only one full strategy needs to fit at a time.

## Which method should I use?

Start with **DCFR+** for All hands. Try **DCFR** or **Stock** if your
game stalls. The table shows why the app offers a choice. These are
small experiments on this specific river game. The lowest median
gap changed when the ranges changed.

| Update | Median gap at 64 rounds, six games | Median gap at 64 rounds, four holdouts | Met 0.01% by 256, six games | Met 0.01% by 256, holdouts | All hands, rounds / seconds | Second full board, rounds / seconds |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Quick | 0.07759% | 0.02818% | 4/6 | 3/4 | 192 / 7.30 | 160 / 6.16 |
| DCFR+ | 0.03566% | 0.02396% | 5/6 | 3/4 | 160 / 6.13 | 128 / 4.99 |
| DCFR | 0.06540% | 0.02692% | 5/6 | 3/4 | 160 / 6.10 | 160 / 6.15 |
| CFR+ | 0.06889% | 0.10970% | 3/6 | 1/4 | 256 / 9.72 miss | 256 / 9.88 miss |
| Stock | 0.06790% | 0.02171% | 4/6 | 3/4 | 160 / 6.06 | 128 / 4.98 |
| HS 15 | 0.07617% | 0.02340% | 3/6 | 3/4 | 160 / 6.13 | 128 / 5.03 |
| HS 30 | 0.11050% | 0.02492% | 2/6 | 3/4 | 160 / 6.25 | 96 / 3.90 |

The last two columns use every legal hand on `2c7d9hJsQs` and
`9s8s7s6d3d` respectively with 33%, 50% and 100% bets. Each time
is one wall-clock observation for the entire solve call on an Apple
M3 Max with 64 GB of memory and eight worker threads. Tiny time
differences are inconclusive. CFR+ finished at 0.01466% and 0.01519%.
All methods missed on `9cTdJhQs3d` with one wide range facing four
hands of very different weights.

### Repeat the comparison

From the source directory with Rust installed, run

```sh
cargo build --release --locked --example omaha_methods
bin=target/release/examples/omaha_methods
"$bin" quick 2 64 0.001 1
for group in screen holdout; do
  "$bin" "$group" 8 64 0 1
  "$bin" "$group" 8 256 0.01 3
done
"$bin" deck 8 256 0.01 1
```

Arguments give the [fixture group](../examples/omaha_methods.rs),
workers, maximum rounds, target percent and repetitions. A zero target
keeps going unless the gap reaches zero. Each command writes a separate
CSV. The small `quick` run matches **Capped bets** with 64 rounds.
The screening games include paired boards, flushes and a forced
opening check. The holdouts include wider and uneven ranges. The
first method rotates across games and repeats. We count each board
once. Repeats agreed on all numeric outputs except elapsed time.
At 64 rounds, one, four and eight workers agreed to all twelve
printed decimal places across the ten smaller games.

## Why these seven?

The [CFR overview](https://poker-ai.org/how-cfr-shapes-the-future-of-online-poker-ai/)
explains the broad idea. Choosing a rule for this Mac needs a common
game, a common accuracy measure and elapsed time. Each run uses one
update rule throughout. Combining strategies from different runs would require measuring
the resulting strategy again.

- [CFR+](https://arxiv.org/abs/1407.5042) clips accumulated negative
  regrets and here uses linear averaging without a delay.
  [DCFR+](https://arxiv.org/abs/2404.13891) discounts before clipping
  and gives later strategies more weight.
- [DCFR](https://arxiv.org/abs/1809.04040) retains signed regret.
  DCFR uses the number of completed rounds for the discount. The
  original Quick rule uses the current round. Stock raises the
  exponent for averaging from two to three.
- [HS 15 and HS 30](https://arxiv.org/abs/2404.09097) vary the
  discounts over the planned horizon. Changing the round limit
  changes even the early iterations. Keep the same horizon across
  methods when making a comparison.

The [shared Rust coefficients](../src/postflop/update.rs) feed the
[river trainer](../src/equity/omaha/river.rs) at double precision.
The first player updates, then the second sees the new first-player
policy. Each average includes the player's own probability of getting
there. See [the research review](cfr-research.md) and
[the Reddit claims](README.md#which-reddit-claims-hold-up) for the
conditions behind pruning, suit symmetry and convergence.

## How a full deck fits

Each player has 178,365 possible hands after the board. For each
first hand there are 123,410 legal second hands, giving **22,012,024,650**
deals. Storing even one eight-byte number per legal deal would take
about 164 GiB. The [wide traversal](../src/equity/omaha/sweep.rs)
sorts hands by strength and counts wins, losses and ties using weighted
sums for each action. Inclusion and exclusion over shared cards removes
impossible deals. Grouping weights by exponent lets the solver subtract
blocked mass in integer arithmetic before returning to floating point.
This protects small surviving weights. It still trains a strategy for
each hand and keeps the calculations local.

[Parallelizing CFR](https://arxiv.org/abs/2605.14277) and
[GPU-CFR](https://arxiv.org/abs/2609.11923) motivate repeated operations
over precomputed indices. Here the work runs on CPU threads. GPU timing
claims do not carry over. The [open Rust Hold'em solver](https://github.com/b-inary/postflop-solver)
illustrates compact action storage. Four private cards require handling
more kinds of overlap. [GTO Wizard's PLO account](https://blog.gtowizard.com/how-gto-wizard-solved-plo/)
separates tabular river work from earlier streets. On this final street
there is no future board to [sample](https://arxiv.org/abs/2607.27035)
and no need to [predict a deeper game](https://arxiv.org/abs/2605.19928).

### Work and memory limits

[The planner](../src/equity/omaha/river/plan.rs) accepts up to 100,000
rounds subject to the work limits. The training API accepts 1–64 workers.

- Small games can enumerate pairs directly with up to 1,024 hands per
  seat, 65,536 candidate pairs and 200 million pair-size visits. In a
  separate timing check at eight workers, direct enumeration beat a
  forced sweep on all 22 compact configurations tested. A few larger
  compact cases favored a sweep at one worker.
- Larger games use a sweep with a two-billion hand-action limit.
  Training and response checks both count. The All hands setup fits
  387 rounds. Reducing it to one size and **IP only** allows 1,358.
- One separate 256-round run on the first full board with DCFR+ and
  eight workers took 9.54 seconds and measured a gap of 0.003934%.
  The plan allowed about 338 MiB of solver data. Peak resident memory
  for the command-line process was 391 MiB. The estimate excludes
  thread stacks, allocator overhead, the interface and the OS.
