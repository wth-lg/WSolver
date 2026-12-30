# Would you shove more often with a straight?

Press **⌘K**, type `all-in lesson`, press **Return** and choose **Solve both**.
You have **K♥ J♦** in Seat 1. There are 11 big blinds (bb) in the pot
and 17 in your stack. You can check or put in all 17. The other two
players have 9 and 23 bb behind. Seat 3 has the button.

Look at the two boards before reading the answer. On **3♥ Q♣ 9♦** you
have king high. The **10♣** gives you a straight from nine to king. A
third club on the river could let an opponent with two clubs make a flush.

## Read the prices

The turn finishes first. **Stop comparison** keeps a completed turn.
**Retry flop** runs the unfinished board again. These are the values from
the two included studies with PDCFR+.

| Board | Check | Shove | How often K♥ J♦ shoves | How often Seat 1 shoves across all hands |
| --- | ---: | ---: | ---: | ---: |
| [Flop](../examples/three-study-all-in-flop.json) | +2.797 bb | +3.235 bb | 99.395% | 16.097% |
| [Turn](../examples/three-study-all-in-turn.json) | +17.726 bb | +17.449 bb | 11.685% | 11.591% |

**The straight checks more often.** The shove frequency falls by 87.710
percentage points. The prices are the average net result from the start
of each decision if you choose that move and then follow the computed
strategy. A check still lets another player bet. On the turn, checking
earns about 0.277 bb more in this calculation. Explore the check and
look at each opponent’s bets and your replies to understand the price.

Each game starts with **all available hands for each player**. There is
no history of checks or bets before the turn in the second study. A turn
reached after observing flop play would generally have different ranges.
There are no raises, no rake and no more bets on later streets. A player
who faces an all-in can call for less. The solver accounts for side pots.

- **If both call** follows your shove and both calls for the selected hand.
  [Compare every possible next card](runouts.md) and find out why a
  profitable shove can lose money against two callers.
- **Explore flop** or **Explore turn** opens that exact hand. Use **Range
  view** to follow a bet or **Try a hand** to practise. **Both boards**
  returns without training again.
- **Change hand** lets you compare any two cards that fit both boards.
  Try the aces. A♠ A♥ shoves 31.583% on the flop and 37.237% on the turn.
  These values come from the stored strategies.
- **See changes** counts each of the 1,128 shared combinations once. Shoves
  increase for 468 hands and decrease for 617. The other 43 are within
  0.001 percentage points. Changes use the original frequencies before
  rounding. Choose a column to sort or a row to see the prices. J♣ 4♣
  gains a flush draw and its shove rate rises by 99.966 points. A♦ K♦
  drops by 94.349 points.
- **Open flop** and **Open turn** take you to the editable setup. Try
  reducing the stack or adding a smaller bet. Those changes require a new
  solve. **Back to setup** from the paired view leaves your old setup intact.

## What the goal measures

Each check fixes two players’ strategies and lets the third make the
best possible decisions using their own hand and the public information.
Repeat for each player. Divide the largest improvement in bb by 11 and
multiply by 100. The target of **0.5% of the starting pot** allows up to
0.055 bb for one player to gain on average over all deals. An individual
hand can have a much larger difference between moves. The target does
not guarantee the accuracy of any one frequency or prove convergence
to a three-player equilibrium.

## Which method reached the goal first?

The [54 runs](three-all-ins.csv) use three repetitions of each method
on each board. Every run checks at five-round intervals up to 75 rounds
with six workers and a 128 MiB solver budget. The entries give the
retained round, largest gain as a percentage of the pot and median time
in seconds. A dagger means the method missed the goal.

| Method | Flop round | Gain | Seconds | Turn round | Gain | Seconds |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| PDCFR+ | 30 | 0.3999% | 21.920 | 35 | 0.4325% | 1.125 |
| PCFR+ | 35 | 0.4405% | 24.161 | 35 | 0.4908% | 1.035 |
| Half | 35 | 0.4180% | 23.989 | 35 | 0.4445% | 1.048 |
| DCFR+ | 60 | 0.3254% | 47.150 | 60 | 0.4387% | 1.890 |
| CFR+ | 65 | 0.3867% | 47.325 | 60 | 0.4597% | 1.849 |
| DCFR | 65 | 0.4942% | 51.095 | 75† | 0.5279% | 2.216 |
| Stock | 65 | 0.4327% | 43.686 | 70 | 0.4923% | 2.119 |
| HS-15 | 75 | 0.4481% | 61.466 | 65 | 0.2253% | 2.303 |
| HS-30 | 75† | 0.7665% | 51.423 | 75 | 0.2425% | 4.260 |

PDCFR+ was fastest on the larger game and reached the same turn checkpoint
as PCFR+ and Half. PCFR+ won the turn by 90 milliseconds over PDCFR+.
PDCFR+ stays the default here. The extra methods let you check a
sensitive conclusion with another update rule. See the [CFR methods](cfr-research.md#what-changes-between-methods)
and [nine full rivers](three-way.md#which-method-finished-first-on-full-rivers).
A method reaching a threshold sooner can still have a larger residual
gain. Two boards cannot establish a universal winner.

The release builds ran on a 16-core M3 Max with 64 GiB. Other work
including builds was running at times. The clock covers game preparation,
training, and best replies. It excludes reading the input, printing JSON
and the later calculation of per-hand prices. Repetitions rotated the
method order by three places and alternated which board went first.
`place` records the order of a method within the repetition.
`ms` gives elapsed milliseconds. `peak_bytes` is the solver estimate for
one game. Leave room for the app, the retained strategy and the operating
system. The `ev` and `reply` columns give the averages and best replies
in bb for each seat. `bet_pct` covers Seat 1’s entire range. Each
method reproduced its kept round, gains, seat values and aggregate
bet rate across the three runs.

## How the Mac divides the work

When nobody can bet again, dealing the last two cards in either order
leads to the same payoff. Before excluding the players’ hands there
are 49 × 48 ÷ 2 = **1,176** final pairs on the flop, or **48** rivers
with the turn known. A complete three-player deal removes six private
cards, including cards held by anyone who folded. It leaves **903** pairs
or **42** rivers. When a later street still has a decision, order matters.

The [worker pool](../src/three/physical/sweep/forced.rs) splits the
independent showdowns in batches of at most 48 boards, then combines
their values in a fixed order. The [parallel CFR paper](https://arxiv.org/abs/2605.19928)
discusses other opportunities to batch work. WSolver uses CPU threads
and preserves each legal card, including asymmetric weights and locks.

In a separate three-round check with the target disabled, the flop solve
after layout preparation took 15.735 seconds with one worker and 3.102
with six. The turn took 0.663 and 0.128 seconds. All 28,224 flop and
27,072 turn strategy entries, the policy values and the best replies
matched bit for bit between worker counts. Pricing every first decision
on the flop took another 3.710 or 0.704 seconds in a separate measurement.
These short runs measure throughput. Their gains exceeded the lesson goal.

## Repeat locally

From the source directory, run the commands below. The app executable
also accepts the same arguments. A full nine-method comparison on the
flop can take several minutes.

```sh
cargo build --release --locked
target/release/wsolver three-study examples/three-study-all-in-turn.json --estimate
target/release/wsolver three-study examples/three-study-all-in-turn.json
target/release/wsolver three-study examples/three-study-all-in-flop.json
target/release/wsolver three-study examples/three-study-all-in-turn.json --compare
target/release/wsolver three-study examples/three-study-all-in-flop.json --compare
```

The regular command reports `result.total_ms` through the solve and
`result.decision_ms` for the requested decision. Look up `KhJd` under
`decision.hands`. The entries in `policy` and `prices.after_bb` follow
the order in `decision.actions`. To measure the short worker comparison,
edit a copy of the JSON. Set `workers` to 1 or 6, `rounds` to 3,
`target_pct` to 0, `check_every` to 25 and `memory_mib` to 4096.
