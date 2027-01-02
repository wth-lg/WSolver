# What a WSolver result tells you

Why does a solver call a river bet with queens only half the time?
Try the [river demo](../examples/river.json), then remove the bluffs. The change in the answer
shows how much a strategy depends on the hands and actions you give the solver.

[Play three streets](flop-lab.md). Follow the same top pair through
two checks and see how the chance of an ace changes with your own cards.
[Compare nine methods](flop-methods.md) on 34 games or try your own.

[Try the turn twice](turn-lab.md). Play top pair in a small pot and a
4-bet pot. Learn why a move with the highest frequency can have a
slightly lower price. Check the [two-street method study](turn-methods.md)
or compare nine methods on the board you choose.

[Continue to a flop](after-preflop.md). Compare checking with betting on
Q♠ 8♥ 3♣. Try another card, [practice without hints](after-preflop.md#practice-without-hints)
or inspect [how a called flop bet changes the turn tests](board-methods.md#what-changed-after-a-bet).

[Face a 4-bet](preflop-focus.md) before the flop. Compare what calling
earns now with the return for the whole hand. Play a round, check two
independent estimates for each move or review [six preflop update
rules](preflop-focus.md#how-the-six-updates-compare) on [fresh deals](preflop-focus.csv).

[Save your first round](local-tools.md#save-live-progress) with pocket
queens, continue to round 20 and keep both versions. Compare the measured
gap before trusting the answer.

[Call or fold?](call-drill.md) Compare five hands facing the same bet.
Review the cost of each choice and retry the decisions you missed.
[Save and replay a set](saved-drills.md) to see which choices changed.
[Check the new timings](speed.md#practice-a-sampled-decision) on one Mac.

[Play to the river](streets.md) with one deal and up to three betting
rounds. Trace every payment and check each choice. Compare the
[144 training runs](streets.csv) on six boards and the [two ways to
sample a decision](line-sampling.md) on [five lines](reached.csv).

[Play a flop](after-call.md) with two to six players. Read the pot,
follow a check and a bet, and review both moves. See the
[six-method comparison](cfr-research.md#which-method-after-the-call)
and [72 runs](after-call.csv).

[Would you squeeze?](squeeze.md) Play up to five preflop decisions.
Review each move once you choose it. Here a squeeze means raising after an open and a call.
Try [six methods](cfr-research.md#which-method-for-a-squeeze) and inspect
[the measured gains](squeeze.csv) against each seat.

[Which raise earns more?](raise-sizes.md) Compare two sizes for one hand
and the whole range. Follow the caller and separate the effects of new
cards from changes in the other players' strategies.

[Did training see enough of your hand?](retraining.md) Compare how
often king-queen raises before and after more practice, then test
each plan against the other players.

[Five calls and a raise](overlimps.md) walks through the big blind's
choice and the first caller's response. The [200-run comparison](overlimps.csv)
covers four update schedules and six methods in a cash checkdown.

[Which hands should you practice?](button-and-blinds.md#practice-one-decision)
Try one of the 14 positions and compare your move in two training runs.
[Read the sampling study](late-cfr.md#does-more-even-coverage-help) to see
how we checked more even coverage against play on fresh deals.

[Why do two methods play the same hand differently?](hand-methods.md)
Compare all ten methods on a recorded choice. Check the gap, keep the
wager fixed and change how you respond to a raise.

[Check a close choice](session-speed.md#check-a-close-choice) with
pocket eights. Keep the game fixed and see how much the estimate moves.
[Time a queue](session-speed.md) with one to four independent solves.

[Find a costly river fold](board-report.md) with the Board report.
Compare the money lost in one hand with the modeled cost of its final decision.

[How close are two passing strategies?](three-methods.md) Predict the
difference in one bet with pocket queens. Try a tighter goal, search
both solutions for one hand and price a change in either direction.

[Which bet should you keep?](three-sizes.md) Predict a river bet
with and without raises. See the cost of always betting 3 bb. Compare
all nine methods on the same cards and follow a saved restriction.

[How often is the river a club?](river-lesson.md) Start with the board,
then listen to the checks and a bet. See how learning a player’s cards
changes the answer again.

[What if both players call?](runouts.md) Follow K♥ J♦ into the side pot,
compare possible turn cards, then see how each river changes your result.

[Which player gains from a fold?](three-way.md#what-if-seat-2-folds-too-often)
Compare two strategies on the same river. Set a rate for a hand, a
class or a group. See who benefits when all three players adjust and
how much one player could gain if the other two kept playing the same way.

[Paint your first range](three-way.md#paint-a-range-and-solve-again).
Give a player top pairs and half-weight straights. Compare the same
Q♥ J♥ decision before and after changing the range. Then
[change just one board card](three-way.md#preview-a-blocker).

[Try every hand on a three-way river](three-way.md#try-every-hand-on-the-river).
Use the range map to compare suited and offsuit hands, then see
[how nine CFR methods performed](three-way.md#which-method-finished-first-on-full-rivers)
on nine boards. The [measurements](three-rivers.csv) include runs that
missed the target.

[Explore a three-way flop](three-way.md#try-one-hand). Follow a check to a set of nines,
compare the price of betting with the price of changing future play and
try the same spot with the answer hidden.

The original engine comparison and [Mac experiment](mac-experiment.md)
are historical. They used the CLI at `0.1.0-alpha.1` (commit `25de672`).

[Try two ways of solving the same opening](opening-mirror.md). Measure
how much each player could gain by changing strategy, then see why a
profitable bluff might still have to give way to another hand.

The workflow table below covers 0.86.0. Start with the
[Mac quick start](../README.md#mac-quick-start) or [local tools](local-tools.md).
To compare the same decision on different boards, try [cash flop reports](cash-reports.md).
To play first, try [five quick hands](local-tools.md#five-quick-hands). Compare each
answer by chips or pot share and replay just the costly choices. On saved
flops, [practice either seat](local-tools.md#practice-cash-decisions)
and retry exact hands without changing your initial score.
[Compare all nine Study methods](local-tools.md#compare-all-nine) in the app or see
[Stock and DCFR+ on Ready cash](cash-methods.md).
[Compare the same Omaha hand across nine methods](local-tools.md#compare-omaha-training-methods)
and see [which won on ten games](omaha-methods.md). The exact Omaha
trainer reuses its action-value storage for forecasts.
When reading a long trial, check whether the selected point met the goal.
See [how we measured the latest change to the heads-up solver](speed.md#one-pass-for-two-or-three-choices) for both faster and slower examples.

## Why queens sometimes call

On Mac, [remove the bluffs](local-tools.md#remove-the-bluffs) in Study.
In Terminal, run `cargo run --release --locked -- demo` from the repository root.
On `Kc Td 7h 4s 2c`, the first player holds either three kings or a pair of threes,
with equal starting weights. The only bet is 10 big blinds (bb) into 10 bb.
Queens beat only the threes.

1. Read `nodes[0].actions` in order. The second value of each hand's `strategy` is its bet
   frequency. Kings bet almost always. Threes bluff about half the time.
2. At `nodes[1]`, queens face about one bluff for every two bets with kings. Calling wins 20 bb
   against a bluff and loses 10 bb against kings. That makes the call worth about zero,
   the same as folding. Why call half the time? A bluff risks 10 bb to win 10 bb,
   so it breaks even when queens fold half the time.
3. To rule out bluffs, add `"locks":[{"line":[],"hands":"3d3s","strategy":{"check":1}}]`
   as a top-level field in a copy of the demo. Save it as `locked.json`.
   Run `target/release/wsolver solve locked.json`.
   Now only kings bet. Queens fold almost always, and the call's expected value (`ev`) drops to −10 bb.

A frequency describes how often to act. EV describes the average payoff if you take that action
and follow the continuation strategy. Compare both for the same hand. A rare play can cost very little.

## Which Reddit claims hold up?

A [July 27, 2026 comment on building a solver](https://www.reddit.com/r/Poker_Theory/comments/1inpk8x)
suggests building a betting tree and running counterfactual regret minimization (CFR).

### Are the pot, stack, ranges and sizes enough?

Only with the rest of the [game rules](https://arxiv.org/abs/1302.7008) and [starting state](https://docs.rs/crate/chop-solver/0.7.0/source/src/spot.rs) fixed. Specify the board, street,
player to act, prior commitments, legal raises, all-in rules, future cards and payouts. Facing a bet and facing
a check allow different actions even with the same pot. In the alpha, a range assigns weights to
two-card combinations. The solver excludes hands that share cards and normalizes the
products of the two players' hand weights over compatible deals.
Adding a legal bet size changes the game even if the ranges stay the same.

### Does CFR find an equilibrium?

A player sees their own cards and the public history. Histories they cannot distinguish at a
decision form an **information set**. Even a best response with queens must use the same call
frequency against both possible hands.

[CFR](https://proceedings.neurips.cc/paper/2007/file/08d98638c6fcd194a4b1e6992063e944-Paper.pdf) compares each action's payoff with the current mix,
weighting histories by chance and the opponent's play. The difference is the action's regret for that round.
Vanilla CFR chooses among actions in proportion to their positive cumulative regrets when any exist.

Perfect recall means each player remembers their observations and actions. In a finite two-player
zero-sum game with perfect recall, CFR averages each player's strategies using that player's own
probability of reaching the decision. As both players' average regrets vanish, the average strategies
approach a Nash equilibrium, where neither player gains by changing strategy alone.
The current strategy can still oscillate.

The rake-free heads-up game has a fixed total payoff, so subtracting a constant per player gives a
zero-sum game. Rake that varies with the final pot can change that total.
[Chop's best-response check](https://docs.rs/crate/chop-solver/0.7.0/source/src/solve.rs) holds one strategy fixed and measures the other's
gain from switching to its best legal response, then swaps roles. Locks constrain those responses.
`exploitability_pct` is the **mean** of the two gains divided by the starting pot, times 100.
In a 10 bb pot, 0.15% means 0.015 bb on average. Individual hands can lose more.
The check covers only this tree and these starting ranges. It says nothing about omitted bet sizes.
Only `stopped: "target"` confirms the requested tolerance. For an example of an unfinished
solve, run `target/release/wsolver preflop examples/preflop.json` at this release.
It stops at the iteration cap. Compare `exploitability_pct` with the target in the input.

### Has vanilla CFR become obsolete?

Vanilla CFR still gives a reference for testing small games. [CFR+](https://poker.cs.ualberta.ca/publications/2015-ijcai-cfrplus.pdf) floors cumulative
regrets at zero, alternates player updates and can weight later strategies linearly.
[Discounted CFR (DCFR)](https://arxiv.org/pdf/1809.04040) discounts past positive and negative regrets separately and
weights the strategy average toward recent play. Both can improve convergence. Public examples
cannot establish which method most commercial solvers use. Compare time to a measured gap on
the same tree before choosing an update.

### When does dense storage exhaust memory?

[Chop's default storage](https://docs.rs/crate/chop-solver/0.7.0/source/src/cells.rs) uses two 32-bit floats per action and private hand at each
decision. Regret and strategy sum alone cost 2 × 4 = 8 bytes per entry. Every extra bet can
add decisions on many future boards. A tree can exhaust memory even if the first street fits.
Run `target/release/wsolver estimate examples/turn.json` before widening a tree.
The estimate includes nodes, training arrays and showdown tables. Temporary buffers
can push peak memory higher. Scaled 16-bit storage saves space at a cost in precision.

### Which shortcuts preserve the answer?

**Suit isomorphism** can be exact. A suit swap must preserve the relevant public history,
dead cards, [both ranges and weights](https://docs.rs/crate/chop-solver/0.7.0/source/src/solve/suits.rs), [locks](https://docs.rs/crate/chop-solver/0.7.0/source/src/lock.rs), chance probabilities, actions and payoffs.
Count every equivalent deal and map private hands back when sharing a subtree. A higher weight
on just one suited combination can break a symmetry that the board permits.
In [a locked flop study](locked-suits.md), forcing one suited ace-king
to bet still allows two other suits to share work. The same four-worker
solve to a 0.1% target took 530 ms with sharing and 864 ms without it.
In [Solver lab](local-tools.md#compare-suit-storage), **Share suits** trains
equivalent runouts together. The [Rust example](local-tools.md#try-the-compact-trainer-and-suit-maps)
shows the actual storage used. Exact symmetry preserves the game, but changing
the order of floating-point sums can change the measured gap.

**Negative regret** alone cannot justify deleting an action. An opponent's strategy can change.
[Regret-based pruning](https://papers.nips.cc/paper_files/paper/2015/file/c54e7837e0cd0ced286cb5995327d1ab-Paper.pdf) bounds how soon a zero-probability action could recover, revisits it by then
and accounts for missed updates to regrets and averages. This preserves convergence, though
individual iterations can differ. Clipping or discounting negative regrets changes the bound.

### Who wrote the papers?

[Michael Bowling led Alberta's poker group](https://poker.cs.ualberta.ca/members.html) and coauthored the original CFR paper.
[Noam Brown](https://noambrown.com/) worked on Libratus at Carnegie Mellon and coauthored the pruning and DCFR
papers with Tuomas Sandholm. The attribution to Professor Brown at Alberta mixes the two.

### Does a solver require C++ or Rust?

C++ and Rust are options for fast inner loops. [OpenSpiel's Python CFR implementation](https://github.com/google-deepmind/open_spiel/blob/master/open_spiel/python/algorithms/cfr.py)
shows the algorithm has no such language requirement.

## Why the alpha uses Chop

[WSolver](https://github.com/wth-lg/WSolver/blob/25de6723dd8f8d19a55c43bcd760f18c68f18e45/Cargo.toml) depends on [chop-solver 0.7.0](https://github.com/Dacello/chop-solver/blob/c2b110025710dbf4002ca0e7f313c5949de0b3ce/README.md). Its Rust API lets the CLI
estimate memory before training and return both strategy and a measured gap in one job.
The [Rust wrapper](https://github.com/wth-lg/WSolver/blob/25de6723dd8f8d19a55c43bcd760f18c68f18e45/src/lib.rs) creates a private Rayon thread pool and checks the heads-up tree budget.
Chop holds the tree in memory. It alternates DCFR updates between players, enumerates
legal runouts with suit sharing and evaluates the average strategy. A solve returns the
[requested decisions on the starting street](https://docs.rs/crate/chop-solver/0.7.0/source/src/solve/report.rs). To study a later street, supply the ranges
that reached it and solve again.

Other Rust engines offer different ways to retain results or control a solve.

| Project | What a client can do |
| --- | --- |
| [b-inary postflop-solver](https://github.com/b-inary/postflop-solver/blob/9d1509fe5077d019825f833eed04b16d342dfda1/src/game/interpreter.rs) | Move through a retained tree by action or dealt card. |
| [native-solver 0.2.0](https://docs.rs/crate/native-solver/0.2.0/source/CHANGELOG.md) | Read policy snapshots while training continues on a compiled tree. |
| [Equilibrium Poker](https://github.com/pedrohasf/equilibrium-poker/blob/94924ae70080fa2c4ea61de8410dd4d0a7dd2ff8/core/src/ffi.rs) | Use a C interface from Swift to receive progress and request a stop. |
| [GTOpen](https://github.com/MatthewPDingle/GTOpen/blob/a64e17d9347f6d02fdba674fa7416d14b733e359/docs/technical_reference.md) | Request DCFR or CFR+ over local HTTP with [CPU or CUDA execution](https://github.com/MatthewPDingle/GTOpen/blob/a64e17d9347f6d02fdba674fa7416d14b733e359/README.md). Predictive CFR+ runs on the CPU. |

## What recent research changes

[Which CFR methods are worth comparing on a Mac?](cfr-research.md)

[Li and Huang at ICLR 2025](https://proceedings.iclr.cc/paper_files/paper/2025/hash/8c1b5863a6b0f925617b917bb2f55be0-Abstract-Conference.html) estimate values to prune actions and group information sets.
That changes the choices or distinctions available to a player. Measure the resulting strategy
against the original game. [Zhang, McAleer and Sandholm at AAAI 2026](https://doi.org/10.1609/aaai.v40i20.38784) instead vary discount
exponents over a planned run. Their [Apple M2 poker experiments](https://arxiv.org/html/2404.09097) motivated the Mac comparison
on fixed trees. Study’s **Native** method and CLI `solve` use [Chop's fixed DCFR schedule](mac-experiment.md).

The [36-spot Mac comparison](compact-mac.md) and its v0.17.0 benchmark
archive predate the [Compact river setup change](local-tools.md#continue-a-compact-solve).
Use those timings as historical measurements. The [SAP study](sap-study.md)
compares round counts on 24 new spots and explains why Stock remains
Compact’s default.

The [Compact solver in Study](local-tools.md#choose-a-study-solver) offers
six standard methods (Stock, HS-15, HS-30, CFR+, DCFR+ and reference DCFR)
and three local predictors (PCFR+, PDCFR+ and Half). The HS schedules
depend on the planned round limit. Compact predictors use 50% more memory for
learned tables at the same layout. [Solver lab](local-tools.md#compare-training-methods)
runs two methods on the same game. [Inspect chart](local-tools.md#inspect-a-gap-checkpoint)
shows the measured gap and both players’ EVs at a selected check.
[`compare-cfr`](compare-cfr.md) runs
the six standard methods by default. Add `--predictive` for the nine in Study
or `--long` for ten. The [long trial](local-tools.md#compare-one-hand-across-methods)
in Solver lab pairs WOP-CFR with one of the nine. Compare all actions
for the same opening hand, then [try a tighter target](local-tools.md#try-a-tighter-target).
To inspect one method’s strategy and action EVs, use
[`solve-compact`](compare-cfr.md#solve-one-method-and-inspect-queens).
Its output includes private hands. The separate
[river study](local-tools.md#compare-river-training-schedules) compares schedules on a fixed river.

Three 2026 preprints explore other approaches. [Visiting a subset of public cards](https://arxiv.org/html/2608.14761v2) helped early
on the authors' turn problems. Full coverage performed better later. [GPU-CFR](https://arxiv.org/html/2609.11923v1) arranges
tree operations into batches for CUDA graph replay. Its timings depend on that hardware.
[Last-iterate research](https://arxiv.org/html/2609.38162v2) gives conditions for local linear convergence of a different update
in two-player zero-sum matrix games. Its poker experiments do not certify the last DCFR strategy here.

## How GTO Wizard connects study and practice

In GTO Wizard's [Study mode](https://help.gtowizard.com/study-mode/), choose an available cash preset and a single-raised pot
between the button and big blind. Try `As 7d 2c` and a big blind check. Pick a button hand
and compare betting with checking. Use the [controller icon](https://blog.gtowizard.com/how-to-use-practice-mode-in-gto-wizard-to-improve-your-game/) to turn the decision into
a drill. Select [Spot mode](https://help.gtowizard.com/how-to-use-the-trainer/), play it again, then review the hand and its
[EV loss](https://help.gtowizard.com/measure-performance/). The example assumes access to that preset.

GTO Wizard’s column links to public guides. Access varies by plan. The last column
describes the local tools in this checkout. On [Home](local-tools.md#local-tools),
try the [larger bet with queens](local-tools.md#take-the-lesson-by-keyboard) before solving the original hand.
**Classic** is the default deck. **Four colors** changes the suits for this session.
The comparison covers selected tasks. Games, actions and training methods differ.

In **Study → Solve settings → Compact solver**, **Apply → Solve spot**
runs regular checks. **Run guarded** starts one solve with the same limits.
Both seats train every round. Some checks end early when one seat alone
rules out the target. Fewer updates can leave an older complete report
at the time limit. **Cancel solve** or **Esc** discards the run.

To [inspect a live strategy](local-tools.md#inspect-a-live-strategy), choose
**Study → Solve settings → Compact solver → Start live**, then
**Refine live → Inspect live strategy**. Follow the actions and pick an
exact card. **Show turn EV** and **Show river EV** price one hand in net
big blinds from solve start, including earlier payments. **Follow measured play**
uses the live average after your move. **Improve my later moves** picks
your best later unlocked actions against the same opponent strategy.
Loss compares each move with the best EV under the same plan. A star
flags an untrained equal mix. The gap covers the whole game. Live
inspection uses chips without rake. [Save progress](local-tools.md#save-live-progress)
keeps up to eight live studies on this Mac. You can resume each of the
nine methods after compatible updates. [Compare gaps after a restart](cfr-research.md#can-i-switch-methods-when-i-reopen-a-study)
and see how much memory each method uses.
[Line report](local-tools.md#line-report) compares up to four cards or the
full grid of 49 turns or 48 rivers. River comparisons keep the turn fixed.
Each hand counts in proportion to how often it reaches the decision.

| Study task | GTO Wizard documents | WSolver 0.86.0 |
| --- | --- | --- |
| Build a range | [Range Builder](https://help.gtowizard.com/how-to-use-the-range-builder/) and [reached ranges](https://help.gtowizard.com/ranges-tab/) | [Paint ranges](three-way.md#paint-a-range-and-solve-again) in a three-seat study. Use groups, individual suits or text. Preview blockers before choosing a card. The [map after solving](three-way.md#find-a-hand-in-the-map) shows the hands that reach a decision. |
| Inspect a hand | [Single Size Solutions](https://blog.gtowizard.com/single-size-solutions-are-live-new-pricing-50x-more-solutions/) and [range and equity filters](https://help.gtowizard.com/ranges-tab/) | [Ready cash](local-tools.md#ready-cash) opens 12 heads-up studies at 20 bb and [six flops at 100 bb](local-tools.md#six-handed-starts) from Home or Library. [Study another flop](local-tools.md#study-another-flop) uses the 20 bb chart or 100 bb assumed ranges. [Deal a matching flop](cash-reports.md#deal-a-matching-flop) can start a fresh solve at the selected decision. [Matchups](local-tools.md#choose-a-cash-matchup) opens editable cash examples with preset ranges. [Find](local-tools.md#find-a-task) searches tasks. [Tree](local-tools.md#walk-the-betting-tree) shows how often a line occurs. [Copy ranges](local-tools.md#copy-ranges) exports one seat’s exact hands and weights at a time. Switch between [Table and Grid](local-tools.md#switch-between-table-and-grid), [choose exact suits](local-tools.md#choose-a-hand-and-read-the-gap), inspect [hand groups](local-tools.md#compare-hand-groups), compare actions on the [EV map](local-tools.md#read-the-ev-map), [compare two hands](local-tools.md#compare-hands) or [filter and reopen saved solutions](local-tools.md#reopen-a-saved-solution). [Export a copy](local-tools.md#export-a-saved-solution-on-mac) or [keep a shared decision](local-tools.md#keep-a-shared-decision) for private practice. Compare [equity by deal share](local-tools.md#read-the-equity-graph), [blockers](local-tools.md#compare-ranges) or [next cards](local-tools.md#compare-cards). A [Decision report](local-tools.md#compare-one-decision-across-cards) follows one range or holding across cards and opens the selected decision with both ranges. |
| Find a recurring decision | The [Hand History Analyzer](https://help.gtowizard.com/how-to-use-the-hand-history-analyzer/) filters boards and EV losses. [Analyzer reports](https://blog.gtowizard.com/redesigned_analyzer_and_upgraded_gto_reports/) connect filtered hands to practice. | [Board report](board-report.md) groups your local postflop choices by line, board or high card. Filter grades by individual EV loss, inspect exact steps and retry matching choices. Grading uses a limited heads-up model and up to 32 queued decisions with supplied ranges. |
| Reuse a betting tree | [Apply Only Bet Sizes](https://blog.gtowizard.com/introducing-nodelocking/) keeps ranges, pot and stacks in place. | [Betting plans](local-tools.md#save-a-betting-plan) saves street and seat rules locally. Preview the legal amounts at the new stack before applying. |
| Study a four-card range | [GTO Wizard’s Omaha analysis](https://blog.gtowizard.com/plo-just-changed-forever/) and [Breakdown](https://help.gtowizard.com/breakdown-tab/) | [Study an Omaha group](local-tools.md#study-an-omaha-group) in a local heads-up game. Intersect filters, compare values with later decisions fixed and practice reached hands. |
| Choose an opening bet | [Dynamic Sizing 2.0](https://blog.gtowizard.com/introducing_dynamic_sizing_2/), [automatic Omaha sizes](https://blog.gtowizard.com/mega-release-20-upgrades-for-holdem-and-plo4/) and [three-way sizing](https://blog.gtowizard.com/custom-solutions-upgrade-and-easier-preflop-icm-setup/) | [Choose one river bet](three-sizes.md) in a three-player game. Compare the cost on each hand, re-solve each choice and keep a restriction at that decision. [Try two Omaha bets together](local-tools.md#try-two-omaha-bets-together). Choose up to three fixed bets per seat and two shared raise sizes per street. [Compare every subset](local-tools.md#how-many-omaha-bet-sizes-do-you-need) of up to four opening prices for one seat. Set a limit on the value you are willing to give up and open the suggested menu. Later menus stay fixed. |
| Change assumptions | [Fixed, automatic and dynamic sizes, rake](https://help.gtowizard.com/how-to-build-custom-solutions/), [strategy locks](https://help.gtowizard.com/how-to-use-nodelocking/) and [frequency locks](https://blog.gtowizard.com/announcing_frequency_locking_2_0/) | [Choose one overall opening rate](opening-rate.md) in heads-up Hold’em. Each hand can adapt. [Lock Omaha hands](omaha-locks.md) at a single decision, set exact mixes and compare the opponent’s reply and the cost in chips. [Compare hands](local-tools.md#compare-one-hand-across-methods) ranks opening frequency changes across two methods. [Native and Compact](local-tools.md#choose-a-study-solver) solve heads-up Hold’em without rake and allow [up to five actions per decision](local-tools.md#set-up-a-different-spot). You can [refine a live Compact solve](local-tools.md#refine-a-live-solve) or approve a [larger Stock flop](local-tools.md#review-a-wide-flop) for one run. On a starting river, [preview a hand, class or range](local-tools.md#preview-a-class) against fixed play and a best response. [Save river rules](local-tools.md#reuse-river-rules) to try the same assumptions again. Both solvers support [What if?](local-tools.md#remove-the-bluffs) rules on the starting street. [Inspect replies](locked-suits.md) to separate changes in how hands play from changes in how often they arrive. Check the memory needed on a Compact flop or turn. [Play the other seat](local-tools.md#play-against-these-rules) on a qualifying river. [Tools → Solver lab → Compare sizes](local-tools.md#compare-opening-sizes) tests opening bets. [Simplify sizes](local-tools.md#simplify-sizes) checks which bets you can drop within a loss limit. [Edit lines](local-tools.md#edit-lines) removes a bet or raise at one decision for every hand. [Cash games → From Study](local-tools.md#compare-cash-fees) compares play with and without rake from the flop, turn or river. [Quick river](local-tools.md#compare-river-fees) uses a separate game without raises. |
| Plan from flop to river | [Postflop and multiway](https://blog.gtowizard.com/gto-wizard-ai-custom-multiway-solving/) | [Flop lab](flop-lab.md) solves the last two players from the flop. Include all turns or condition on specific cards. Compare moves, review the range, quiz a hand and follow later bets. Earlier ranges stay fixed. This game excludes rake. |
| Learn two streets together | [Custom solutions](https://help.gtowizard.com/how-to-build-custom-solutions/) | [Turn lab](turn-lab.md) solves the turn and river together when two players remain from two to six dealt. Set both menus, compare all nine methods, practice a hand group or reopen a saved turn. Earlier ranges stay fixed and the calculation excludes rake. |
| Follow a turn into its rivers | [December release](https://blog.gtowizard.com/mega-release-20-upgrades-for-holdem-and-plo4/) covers heads-up reports. | [Study turn](two-streets.md) fits both streets after a six-seat start. Compare all 48 rivers, weight each by chance, rank filtered cards and practise the decision. Use [live decisions](river-lesson.md) or [all-in outcomes](runouts.md) to compare individual cards, ranks and suits. Filter by private hands and inspect net returns for each seat. |
| Compare two boards | [Three-way benchmarks](https://blog.gtowizard.com/gto_wizard_ai_3_way_benchmarks/) examine performance across different games. | [Compare every shared hand](all-ins.md) between an all-in flop and a fresh turn. See the largest changes or switch to a single exact hand. |
| Lock a three-way strategy | [Nodelocking](https://help.gtowizard.com/how-to-use-nodelocking/) and [aggregate frequency targets](https://blog.gtowizard.com/announcing_frequency_locking_2_0/) | [Choose a hand, a group or a range](three-way.md#choose-your-own-hands-and-rates) and fix rates per hand. Compare seat values and move frequencies. Aggregate targets remain outside the three-player engine. |
| Practice | [Saved drills and stats](https://help.gtowizard.com/manage-training-drills/), plus [fresh boards for a line](https://blog.gtowizard.com/mega-release-20-upgrades-for-holdem-and-plo4/) | [Five quick hands](local-tools.md#five-quick-hands) compares each choice in chips and pot share. Retry the same decisions that cost over 0.01 bb. [Defend BB](local-tools.md#defend-the-big-blind) hides both prices until you choose. Compare exact cards and groups, then [check the strategy](local-tools.md#check-a-six-seat-strategy) at any of 62 decisions in a single-raise game. In [Personal drills](local-tools.md#personal-drills), keep selected river hands and resume at the saved question or feedback. [Practice facing a bet](local-tools.md#practice-facing-a-bet) deals four flops. **Study this answer** compares the exact hand, class and range without leaving the recap drill. [Compare two river hands](local-tools.md#compare-two-river-hands) changes one suit at the same price. [Range exercise](local-tools.md#practice-a-whole-range) scores one decision across legal deals, outside History. [Play hand](local-tools.md#play-a-hand) keeps both hands through later streets. [New board](local-tools.md#try-a-new-board) redraws a spot. [Five boards](local-tools.md#try-five-boards) gives a separate recap. [Review this answer](local-tools.md#review-this-answer) compares moves in place. [Practice](local-tools.md#practice-a-decision) hides setup ranges and shows which streets allow bets. [Forecast mix](local-tools.md#forecast-a-mix) compares your percentages with the model for one hand. Practice drills recap first attempts. [Practice a flop line](local-tools.md#practice-a-flop-line) shows the extra payment and the board’s share of draws. [Pin a local decision to Home](local-tools.md#drill-a-saved-decision) and set an optional review date. Resume a paused set from Home in the same window with the answer still hidden until you play. [Named presets](local-tools.md#save-a-drill-preset) reuse settings across solves. [History](local-tools.md#retry-a-practice-mistake) filters answers by street, position and grade. [Details](local-tools.md#review-a-rare-decision) shows line reach, hand mix and action EV. Saving is optional. [Save on Mac](local-tools.md#save-practice-history) keeps summaries. **Save details** keeps prices for [eligible river retries](local-tools.md#retry-saved) after reopening. [Progress](local-tools.md#read-practice-progress) charts average loss. [Costs](local-tools.md#find-costly-decisions) ranks groups by total graded EV loss. |
| Compare flop decisions | [Weighted reports and texture filters](https://help.gtowizard.com/aggregate-reports-guide/) | [Practice cash decisions](local-tools.md#practice-cash-decisions) deals by reach or rotates the eligible boards. [Compare cash flops](cash-reports.md) opens four decisions across three or four bundled flops per starting game. Switch between reach and equal weights, filter by cards or texture, copy a spreadsheet table or study a specific decision. [Flop reports](local-tools.md#browse-flops) runs custom batches. |
| Review past play | [Uploads with approximate or partial matches](https://help.gtowizard.com/how-to-upload-your-hand-histories/) and [hand tracking](https://blog.gtowizard.com/mega-release-20-upgrades-for-holdem-and-plo4/) | Review reads supported USD no-limit Hold’em cash hands from English PokerStars, [PokerCraft](local-tools.md#review-a-pokercraft-hand), [ACR](local-tools.md#open-an-acr-export) and [Open Hand History](local-tools.md#grade-an-open-hand-history) files. ACR supports 2–9 seats and OHH supports 2–10. Both can replay a single-pot all-in at a larger table when the street starts with two remaining players with chips and equal contributions. Two dealt players are required for all-in grades and for PokerStars and PokerCraft all-ins. Postflop grades require a street that started heads-up and both ranges. [Preflop model](local-tools.md#price-a-preflop-decision) estimates choices for your exact cards in two-seat hands with a sampled checkdown. [Study this flop](local-tools.md#study-this-flop) proposes the broadest betting menu that fits the selected memory budget for both reached ranges. [Compare river price](local-tools.md#compare-a-river-call-after-rake) tests a final heads-up call under a fee assumption. [Try an ACR hand](local-tools.md#try-an-acr-hand) teaches the price of a short call. Neither price grades the hand. [Preview and add hands](local-tools.md#combine-hand-histories) without losing [notes and tags](local-tools.md#keep-review-notes-and-tags). Optional, unencrypted [saved copies](local-tools.md#save-a-week-in-review) keep the filters and replay step. Opt in to [save a session queue](local-tools.md#resume-a-saved-queue) with its ranges and budget, then reopen it or match the questions to a reordered list. [Recover older copies](local-tools.md#recover-an-older-review-copy) to read notes on rejected payouts. [Results](local-tools.md#read-recorded-results) charts recorded net. [Saved range pairs](local-tools.md#reuse-review-ranges) work for one decision, [a whole hand](local-tools.md#review-a-whole-hand) or [filtered matches](local-tools.md#add-matching-decisions). [Session](local-tools.md#review-a-session) ranks groups by total, mean or largest modeled loss. [Decision patterns](local-tools.md#decision-patterns) counts choices and grades across all hands or the current filter. Retry all grades or a group by street, action, situation or position. [Compare the original model with practice](session-speed.md#check-a-close-choice) after revealing the recording. |
| Follow a call | [Multiway Hold’em](https://blog.gtowizard.com/mega-release-20-upgrades-for-holdem-and-plo4/) | [Play a flop](after-call.md) with a selected board, exact private hand and opening bet. Keep all six earlier ranges, including folded hands. [Continue to the river](streets.md) or [inspect a range](line-sampling.md) after each move. [Practice any open decision](call-drill.md) or [reopen a saved drill](saved-drills.md) before seeing the estimate. One opening size per street with no postflop raises or rake. Each new round freezes prior play and assumes no future bets after that round. |
| Follow multiple raises | [Multiway preflop solving](https://blog.gtowizard.com/introducing-multiway-preflop-solving/) | [Deep preflop](preflop-focus.md) lets two to nine players fold, call, raise or move all-in with editable stacks and sizes. Inspect earlier actions, condition on folded hands, refine a hand price, [save a setup](preflop-focus.md#change-the-game-or-save-a-setup) or [practice before seeing prices](preflop-focus.md#play-before-seeing-the-prices). Earlier strategies stay fixed during the reply. This preflop calculation assumes no further betting on the board. No straddles or rake. |
| Carry a preflop hand to the board | [Single Size Solutions](https://blog.gtowizard.com/single-size-solutions-are-live-new-pricing-50x-more-solutions/) | [Choose a flop after a call](after-preflop.md), keep all the players' ranges and solve one round at a time. Compare two moves, filter a hand group, save a decision or play five new boards. [Complete pricing](board-methods.md#where-speed-came-from) requires two dealt seats. Earlier prices still assume later cards check through. |
| Try a squeeze | [Multiway preflop sizing](https://blog.gtowizard.com/introducing-multiway-preflop-solving/) and [trainer](https://help.gtowizard.com/how-to-use-the-trainer/) | [Open and reraise](squeeze.md) at a six-seat cash table. Choose up to two amounts each. Compare the next decision or try a short quiz. Calls close the action after the reraise. No postflop bets or rake. |
| Change player count | [Up to nine seats preflop](https://blog.gtowizard.com/introducing-multiway-preflop-solving/), [up to six reaching the flop in that model](https://blog.gtowizard.com/mega-release-20-upgrades-for-holdem-and-plo4/) and three-way postflop solving for [cash](https://blog.gtowizard.com/now_live_3_way_solving_nodelocking_2_0_and_50k_icm_ft_sims/) and [tournament ICM](https://blog.gtowizard.com/preflop-icm-solving/) | [Limp pots](overlimps.md) allows up to five calls and six players at showdown, with [one or two opening amounts](raise-sizes.md), no reraises and no postflop bets. [Train here](retraining.md) replays a decision with more training and tests each player's plan on fresh deals. [Button & blinds](button-and-blinds.md) prices 14 preflop decisions after three fixed folds. [Follow two or three players to the flop](button-and-blinds.md#try-your-own-cards) and edit the cards with the preflop moves fixed. The model allows a half-pot bet and checks down later streets. [Heads-up charts](local-tools.md#read-a-heads-up-chart) compare preflop actions at 8, 12 and 20 bb with no later bets. [Study a flop](local-tools.md#study-a-flop-from-a-chart) carries the ranges into a separate game. [Blinds to flop](local-tools.md#blinds-to-flop) teaches a fixed 4 bb game with five weighted runouts. [Table](local-tools.md#play-a-preflop-table) supports 2–9 seats preflop with exact deals or [sampled chip strategies](local-tools.md#train-wide-preflop-ranges). Compare [six-seat preflop moves](local-tools.md#read-a-six-seat-chart) or [call your last chip on the flop](local-tools.md#call-your-last-chip). The [Blocker demo](local-tools.md#compare-two-rivers) plays the turn and selected rivers for chips after a fixed preflop line and a checked flop. [Several flops](local-tools.md#compare-several-flops) lets 2–3 seats play for chips or prizes through the flop or along [selected paths](local-tools.md#follow-selected-paths) to the river. [All streets](local-tools.md#edit-the-three-seat-game) uses selected, weighted boards for 2–6 seats playing for [chips](local-tools.md#follow-a-side-pot) or [ICM prizes](local-tools.md#compare-prize-decisions), including [outside stacks and satellite tickets](local-tools.md#play-for-tickets). [Three-way study](three-way.md) follows three players from a flop, turn or river through every legal runout with optional raises, practice and per-hand prices. [Range map](three-way.md#find-a-hand-in-the-map) shows the mix for each hand class and the combinations behind it. [Quick solve](local-tools.md#follow-three-players) and the [three-player CLI](../examples/three.json) start on the turn or river without locks. [Train turn](local-tools.md#train-a-three-way-turn) follows a short call to the river and prices one hand at a time without raises or rake. [Folded cards](local-tools.md#folded-cards) compares two fixed fold patterns at a six-seat table. |
| Import prizes or chips | [Tournament setup from a screenshot](https://blog.gtowizard.com/mega-release-20-upgrades-for-holdem-and-plo4/) | [Import a tournament list](local-tools.md#import-a-tournament-list) from a pasted table or a local PNG or JPEG on Mac. Review an enlarged amount, correct a digit and compare expected prizes before applying. Exact ICM accepts 2–10 seats and one labelled list at a time. Full lobby and poker table layouts are outside this reader. |
| Change game or payout | [Four-card Omaha and tournament payout comparisons](https://blog.gtowizard.com/mega-release-20-upgrades-for-holdem-and-plo4/) | [Practice Omaha calls](omaha-calls.md) and compare every four-card hand on a fixed board against a supplied betting range. [Try Omaha](local-tools.md#try-omaha) teaches the two-card rule. [Omaha preflop](local-tools.md#face-an-omaha-shove) prices a call against two assumed shove mixes. [Explore streets](local-tools.md#explore-omaha-streets) supports up to 64 weighted hands per seat in heads-up PLO4, one raise per street, [nine methods](omaha-methods.md) and two update orders. [Omaha setups](local-tools.md#save-an-omaha-setup) saves up to 32 cash games locally and copies individual setups as text. [From blinds](local-tools.md#play-omaha-from-the-blinds) sets the pot and stacks for a cash flop. [Wider turn](local-tools.md#refine-a-wider-omaha-turn) plays a restricted menu across 40 rivers per legal pair. [Quick river](omaha-river.md) compares seven methods across all legal four-card hands on a fixed board without raises or rake. [Prize example](local-tools.md#call-for-chips-or-prizes) compares chip and prize strategies. [Practice this decision](local-tools.md#practice-an-omaha-decision) draws a reached Omaha hand. [Play from here](local-tools.md#play-an-omaha-hand) follows a chip hand to the end. [Compare calls](local-tools.md#compare-omaha-river-calls) shows how an ace changes an Omaha river price. [Preflop call](local-tools.md#price-a-preflop-call) prices one all-in decision with supplied odds and outside stacks. [Bubble](local-tools.md#compare-chips-and-prizes) compares chip and prize decisions preflop. [Tournament ICM → Hold’em](local-tools.md#compare-a-holdem-river-call) offers two rivers or [a funded Study setup](local-tools.md#fund-a-study-spot). [Bounties](local-tools.md#price-a-knockout) prices one fixed or progressive knockout all-in without posts. The [Push / fold KO example](local-tools.md#call-with-ace-king) compares ace-king against queens with posts. [Large field](local-tools.md#estimate-prizes-in-a-large-field) estimates prizes for up to 1,000 players from stacks alone. |

For two worked examples, [test an extra bet](local-tools.md#test-an-extra-size)
in two newly solved games and [compare blockers](local-tools.md#compare-blockers)
by holding the strategy fixed.

Rust callers can [condition deals on a sampled line](local-tools.md#condition-a-sampled-line),
[continue a Compact solve](local-tools.md#continue-a-compact-solve),
[price a live turn or river hand](local-tools.md#price-a-live-river-hand),
[evaluate Omaha play in tournament prizes](local-tools.md#evaluate-omaha-play-in-prizes),
[train with smaller betting menus](local-tools.md#restrict-a-betting-menu),
[price a move with two kinds of later play](local-tools.md#price-one-action-two-ways)
or [compare Hold’em strategies for prizes](local-tools.md#price-holdem-for-prizes).
See also [bounty training](local-tools.md#train-with-bounties),
[Omaha training](local-tools.md#test-an-omaha-strategy)
and [pot-limit bet sizes](local-tools.md#follow-betting-through-the-river).

Rust callers can [price and train three-seat turns](local-tools.md#price-and-train-three-seat-turns)
or [condition on given preflop frequencies](local-tools.md#condition-a-sampled-line)
while keeping folded cards out of play.

In Table’s exact preflop game, [All streets](../examples/train_streets.rs) and
Three-way, **Gain** measures the improvement a seat could make against the
others’ average strategies (`gains_pct` in the three-player CLI). A small
mean can hide a large gain. Discounted
counterfactual regret minimization (DCFR) has no general convergence
guarantee in multiplayer games.

[Equity → Multiway](local-tools.md#sample-wide-ranges) splits one pot
by exact enumeration or seeded sampling. A sampling bound describes
uncertainty in one seat’s equity. It says nothing about strategy quality.
In **Wide ranges → Evaluate** and the [Rust example](../examples/table_evaluate.rs),
paired standard errors describe test sampling for fixed strategies.
A stronger reply may exist.

[Library → Flop reports → Compare](local-tools.md#browse-flops) and the
[Rust comparison](local-tools.md#count-flops-before-betting) weight each
complete board by its deal probability and how often play reaches the
chosen decision. A frequent call can carry little weight on a board where
the opponent rarely bets. [Suggest boards](local-tools.md#suggest-boards)
previews additional flops. Run once, then change decisions or group by
suits, pairing or high card. [Inspect one flop](local-tools.md#inspect-one-flop)
to see its weight or edit a copy. [Practice a flop line](local-tools.md#practice-a-flop-line)
uses all eligible flops by default. Open a group to practice just its flops.
[Reopen a saved comparison](local-tools.md#continue-a-saved-flop-report)
to continue pending boards or retry misses. [Compare two reports](local-tools.md#compare-two-saved-flop-reports)
to see how the action changes when you adjust a range.

From an [individual Review grade](local-tools.md#open-a-graded-hand-in-study),
**Open in Study** solves the same decision again with the chosen ranges
and no rake. **Explain hand** shows the selected cards, the call price,
showdown equity and action values. In Rust, [line equity](local-tools.md#measure-equity-after-a-bet)
shows each seat’s live hands, their deal shares and their showdown equity.

To try the study loop locally, [start the lesson](../README.md#mac-quick-start)
and play the river in **Practice**. Return to **Study** and choose **River start**
to see how often each hand bets.
