# Which hand should bet more?

You have kings or threes and want to bet on half the deals. Betting more
kings seems attractive. Which bets would you give up to make room?

## Try it on your Mac

1. Press **⌘K**, enter `holdem locks`, press Return and choose **Remove
   a bluff**. Wait for the Study to finish. Leave the hands unlocked.
2. Open **What if? → Overall rate**. Keep **Bet 10 overall**, **50%** and
   **Standard**. Click **Solve overall rate**. Both players get to adjust
   while the opening player maintains that rate.
3. Click **Solve Mirror**, then **Compare runs**. Both solves use the same
   cards, hands, rules and stopping target. Only the way the opening
   player learns at the first decision changes.
4. Choose **Inspect Standard → Which hands? → Why mix?**. Look at the
   changes for a trade of one bet in 100 deals. **Maximum** finds the
   largest legal trade in this direction. **Reverse trade** starts from
   the original strategy and moves the other way when possible.
5. **Choose hands** lets you change either holding and the alternative
   move. Use the left side for the hand that will bet less. Type a class
   like `AKs` or exact cards like `K♣ A♣` in either search. Return picks
   the first matching hand. Select **Use these hands** to see the price.
   Escape cancels your edits. Escape again returns to the filtered list.

### Read the two prices

On the [guided river](opening-rate.md), both hands have half the deals.
Moving one bet per 100 deals takes the threes from 33.39% to 31.39% and
the kings from 66.61% to 68.61%. The total stays at 50%.

| Holding | Change | EV of betting | EV of checking | Change per 100 deals |
| --- | --- | ---: | ---: | ---: |
| 3♠ 3♦ | Bet less | 3.3331 bb | 0.0000 bb | −3.3331 bb |
| K♠ K♥ | Bet more | 13.3334 bb | 10.0000 bb | +3.3334 bb |

Kings win more chips either way. What matters here is **how much better
betting is than checking**. Both differences are about 3.33 bb, so the
net gain from switching is just 0.0003 bb per 100 deals at this precision.
Extra training could change the sign. In the exact solution, those
differences are equal against the fixed replies. Moving lots of bets to
kings could still make you easier to play against if queens adjust.

**Why mix?** holds both players’ later decisions fixed. It leaves the
Study and both results alone. Each side moves the same fraction of all
compatible deals. A hand dealt less often needs a bigger change to its
own rate. On a menu with several sizes, one alternative moves the
opposite way. Every opening action keeps its total frequency.
At 0% or 100% there is nothing to redistribute.

### Read the comparison

In the Mac lesson, at a target of 0.03% of the pot, Standard took 340
rounds and Mirror took 40. The second run is a fresh solve. Use
**Show Standard** or **Show Mirror** to inspect a completed result again.
A run that reached its time or round limit still needs a look at the gap.

| Opening update | Estimated lower value | Estimated upper value |
| --- | ---: | ---: |
| Standard | 6.66137 bb | 6.66672 bb |
| Mirror | 6.66654 bb | 6.66886 bb |

Both intervals contain the exact value of 6⅔ bb. In this heads-up game
with no rake, subtract the second player's best-response value from
the starting pot to get the lower end. The first player's best response,
subject to the rate, gives the upper end. The gap shown as a percentage
is half the interval width divided by the pot, times 100. These estimates
use floating-point arithmetic. They measure remaining play improvements.
They do not measure sampling uncertainty. Two strategies can have
overlapping value ranges and still play individual hands differently.

## What changes inside the solver?

For an opening hand `h`, let `w[h]` be its share of legal deals after
removing conflicting cards. Write `x[h,a]` for the probability of move
`a` with this hand. Every hand keeps a probability distribution. A
50% bet rule also requires the sum of `w[h] × x[h,bet]` to equal 0.5.

[Standard](../src/postflop/train/frequency.rs) projects each proposed
opening strategy onto this set and corrects the feedback for the
projection. [Mirror](../src/postflop/frequency/mirror.rs) keeps a second
strategy, the anchor `z`. It begins with uniform play projected onto
the same set. Once per opening update, it uses the same action values
twice, once to move the anchor and once to predict the next play.

```text
z ← project(z + step × g)
x ← project(z + step × g)     using the updated z
```

Here `g` is the vector of conditional chip values. Subtract each hand’s
mean across actions and divide the counterfactual values by compatible
opponent reach. Impossible hands have zero weight. The [projection](../src/postflop/frequency.rs)
uses squared Euclidean distance weighted by legal deals. Both operations
reuse buffers, so the prediction needs no additional tree traversal.

The step is the reciprocal of the largest of three quantities.

- The starting pot.
- Half the square root of the cumulative deal-weighted mean squared
  change in `g`. The previous vector starts at zero. Sum squared changes
  across actions within each hand.
- The largest absolute entry of `g` seen so far divided by 256. This
  bounds a single increment even for very rare hands.

Both updates keep the selected CFR rule for the rest of the tree. The
[constrained best response](../src/postflop/frequency/opening.rs) optimizes
continuation first, then spends the opening rate on the hands that gain
most per unit of deal mass. Every measurement uses the averaged profile
and actual chips. This option covers one action at the first decision
of an unraked, heads-up Compact study without hand locks. At a later
node, changing earlier play can change the hand weights.

### Where the idea came from

- [Davis, Waugh and Bowling](https://arxiv.org/abs/1809.07893) study
  constraints on strategies. [GTO Wizard’s explanation](https://blog.gtowizard.com/announcing_frequency_locking_2_0/)
  describes varying the incentive for a move during training. WSolver
  enforces the rate by projecting throughout the solve.
- [Stable-predictive CFR](https://proceedings.mlr.press/v97/farina19a.html),
  [adaptive optimistic mirror descent](https://proceedings.mlr.press/v134/hsieh21a.html)
  and [weighted counterfactual regret](https://www.ijcai.org/proceedings/2024/583)
  motivate predicting the next play and adjusting the step to changing
  payoffs. The schedule above is a WSolver experiment. The [recent
  last-iterate result](https://arxiv.org/abs/2611.36410) for matrix games
  does not certify this constrained alternating traversal.
- An early experiment shifted feedback by an estimated price of making
  the chosen move. It still missed all 30 paired-river targets at 20,000
  rounds. During development, the selected mirror schedule met 232 of
  242 targets against 143 with Standard. Those cases informed the choice
  of constants. The check below uses fresh boards.

## When is Mirror worth trying?

**Try Mirror if a tight river target stalls with several bet sizes.**
On the paired river the Stock method missed 0.001% with both updates
at the 3,000-round cap. Standard ended at 0.01206% and Mirror at
0.00116%. Raising the cap to 20,000 brought Mirror to target in 3,020
rounds. Standard still missed it. Among all ten methods, Mirror reached
this target on nine at the shorter budget and all ten at the longer one.
Standard missed on all ten at both budgets.

### Twelve new boards

We fixed the boards, sizes, rules and targets before running this check.
Each case uses a 10 bb pot, 60 bb behind and the same two weighted
ranges. Each row below covers four boards with ten methods per board.
A hit requires all ten timed runs of that method on that board to reach
0.001% of pot within 3,000 rounds. The last column counts cases where
both hit and Mirror took less median time.

| Opening rule | Standard hits | Mirror hits | Both hit | Mirror faster |
| --- | ---: | ---: | ---: | ---: |
| Bet 9 on 35% | 0 | 32 | 0 | — |
| Bet 3 on 35% | 6 | 35 | 6 | 5 |
| Check on 50% | 10 | 27 | 10 | 7 |
| **Total** | **16** | **94** | **16** | **12** |

Mirror reached 78 targets that Standard missed. Neither hit in 26
cases. Among the 16 comparable finishes the median ratio of Mirror
time to Standard time was 0.848. The slowest relative finish was
1.76 times as long with DCFR+ on K♠ 9♥ 9♣ 7♦ 5♠. Even Stock took
1,150 rounds there with Mirror and 700 with Standard. The new boards
share ranges and menus, and each rule uses different boards. These
figures cannot separate the effects of rule, runout and method.

### Check two earlier streets

All nine eligible methods met both targets with both updates. With the
turn check rule, the median time ratio across methods was 0.999. With
the suited flop, it was 1.043. Standard stays the default.

| Stock example | Target in pot % | Standard | Mirror |
| --- | ---: | ---: | ---: |
| Two-hand river, bet 10 on 50% | 0.01 | 930 rounds, 0.546 ms | 50 rounds, 0.039 ms |
| Turn, check 50% | 0.15 | 100 rounds, 32.8 ms | 100 rounds, 32.0 ms |
| Flop, bet 5 on 44.33% | 0.1 | 160 rounds, 309.9 ms | 170 rounds, 329.0 ms |

The CLI river example uses a tighter target than the Mac lesson. Across
all 168 pairs and 3,324 timed solves, achieved rates were within 0.000002
percentage points of the requested ones. Mirror needed an extra 96 to
1,656 estimated bytes in these examples. Its benefit came from fewer
rounds on some games. On the 120 new pairs the median ratio of elapsed
time per round including setup was 1.001. Treat small time differences
as noise. A single Mac does not represent all machines.

### Repeat a measurement

Use the same release build for each pair. In Terminal, `solve-frequency`
includes individual hands. `compare-cfr` times setup and training through
the last check. Its timing excludes process startup, input parsing,
command validation, JSON output and detailed street reports.

```sh
cargo build --release --locked --bin wsolver
x=target/release/wsolver
"$x" solve-frequency examples/river.json stock bet:10 50 --mirror
"$x" compare-cfr examples/long-river.json 10 --long --frequency bet:9 35
"$x" compare-cfr examples/long-river.json 10 --long --frequency bet:9 35 --mirror
jq '.board = "Kd Qh Js 9c 4s"' examples/long-river.json |
  "$x" compare-cfr - 10 --long --frequency bet:9 35 --mirror
```

Run the last command again without `--mirror` for Standard. In the
[paired results](opening-mirror.csv), each R01–R12 case changes only
`board` in `examples/long-river.json`. Split the board into pairs of
characters and use the listed action and percentage. The five control
spots use the following inputs.

| Spot | Input | Change | Comparison |
| --- | --- | --- | --- |
| lesson | `examples/river.json` | None | `10 --long --frequency bet:10 50` |
| paired | `examples/long-river.json` | None | `10 --long --frequency bet:9 35` |
| extended | `examples/long-river.json` | `max_iterations` 20000 and `max_seconds` 20 | `10 --long --frequency bet:9 35` |
| turn | `examples/turn.json` | None | `9 --predictive --frequency check 50` |
| flop | `examples/locked-suits.json` | Delete `locks` | `9 --predictive --frequency bet:5 44.33` |

Use `jq 'del(.locks)'` for the flop and
`jq '.max_iterations=20000 | .max_seconds=20'` for the extended river.
Pipe to the executable with `-` as shown above. Changing the round limit
can also change a method’s discount schedule.

Each method received a discarded warmup and one timed run at each
position in the order. The first update alternated between spots,
starting with Standard on R01. Each CSV row gives the median elapsed
milliseconds and, only for a method that always met its target, median
time to target. Prices and gains are chips per deal. `oop` means the
player acting first. A percentage of 50 in the CSV corresponds to a
frequency of 0.5 in the JSON. Memory columns give the estimated solver
bytes, excluding thread stacks, temporary setup and allocator overhead.

The input identifier covers bytes. Whitespace alone can change it. For
these runs the inputs were serialized in file key order with two-space
indentation, one entry per line and a final newline.

The M3 Max ran macOS 27.3 and Rust 1.99.1 with
[the solver at 457fd51](https://github.com/wth-lg/WSolver/commit/457fd51315d2aed202604b7c53346a02cbfa8a8e).
An earlier attempt stopped at R04. A [rounding fix](https://github.com/wth-lg/WSolver/pull/749)
keeps a nearly pure three-action projection from cycling. We restarted
the entire comparison with the same cases and caps after that change.
