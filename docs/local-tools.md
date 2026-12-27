# Local tools

Start with the [Mac quick start](../README.md#mac-quick-start).
Try the examples in the app,
[run the bundled commands in Terminal](#replay-a-history-and-review-a-choice)
or [build the Rust examples](#rust-examples) from source.

## Deal a river in Study

1. Open **Library → Play a draw**. On `Qh 9h 4d 2c`, the first player
   (out of position, OOP) has already checked. Choose **Check** above the
   grid to check back as the second player (in position, IP).
2. Pick the ace of spades (`As`). The preview shows a 12 bb pot, 36 bb
   behind, 53 combinations for OOP and 67 for IP. The ranges reflect how
   often each hand checked. The new card removes hands containing it.
3. Choose **Solve river**. This starts a fresh game with those ranges.
   Its strategy can differ from the river play in the original turn solve.
   Choose **Back to turn** to try another card.

Deal after a check-through or a call on the flop or turn, with chips left
to bet. The solve must meet its target and the card must leave a possible
deal. A fold or a called all-in ends the betting.

## Count a draw once

In **Equity → Hold’em**, enter board `7h 8h 2s`, first range `9hTh` and
second range `AcAd`. Choose **Calculate equity → Breakdown**. Select a
made hand and a combination to see its best five cards and draws.

Any six or jack makes a straight (8 cards). Nine hearts make a flush.
The `6h` and `Jh` do both, so **8 + 9 − 2 = 15** distinct next cards.
These completions ignore the opponent’s cards and can still lose.
Equity uses both ranges and all legal runouts, splitting ties. Here the
first hand has 56.26% equity.

## Review a session

In **Review**, use **Examples** if you have replaced the sample hands.
Choose **Session → Load sample queue → Grade session**. With the
[sample ranges](../examples/session.json), three of five requests receive
grades for a total EV loss of **9.229 bb**. One choice is unsupported and one
is a duplicate. Choose **Inspect** on the first row to revisit hand #103.
Under those assumptions, folding the eights costs **9.184 bb** compared
with calling. Choose **Grade decision** to check that choice on its own.
[View the sample report in 0.2.0](https://github.com/wth-lg/WSolver/releases/download/v0.2.0/Session.png).

To find the same decision by action, open **Filter** in Review. Choose
**River → Bet → Fold → Apply**. Only hand #103 matches in the sample.

To review your own hands, choose **Import hands**, paste the text and
choose **Load hands**, or drop a file onto Review. Imports replace the
current list and clear the queue and report. They stay in memory.
See [supported histories](#replay-a-history-and-review-a-choice).

Find a heads-up postflop decision, enter both players’ ranges at the
start of that street and choose **Queue decision**. Add up to 32 choices.
**Grade session** starts the solves. Cancellation takes effect between
choices. Only graded choices count. If none qualify, there is no total.

## Compare river fees

In **Tools → Cash river**, choose **Example → Compare**. In this river
game only the first player can bet, and the only size is the 10 bb pot.
Under **OOP starts**, select the threes to see how often they bluff.
Then choose **IP vs 10 bb** for the queens’ call frequency.

The example takes 5% of the pot up to 1 bb. Uncalled chips return first,
even on a fold. The house takes 0.50 bb from the 10 bb pot after a fold
or 1 bb from the 30 bb pot after a call. The average fee depends on play.

| Stock DCFR | Average fee | Threes bet | Queens call when facing the bet |
| --- | ---: | ---: | ---: |
| No rake | 0 bb | 50.00% | 50.00% |
| Fee rule | 0.68584 bb | 52.59% | 48.72% |

Choose **HS-15 → Compare** to change how the trainer weights earlier
rounds. With the same inputs, the average fee was 0.68597 bb in one run.
Both schedules use a separate, serial trainer on a fixed river. The tool
has no raises. Study and the `solve` command use Chop’s native solver
without rake.

Each seat’s gain measures how much it could earn by changing its strategy
alone. The target limits their mean as a percentage of the starting pot.
Check both gains and the stop reason. Variable fees make this a
general-sum game, so a small mean does not guarantee convergence.

## Save a decision facing a raise

1. Open **Library → Catch a bluff**. Choose **Advanced sizes**.
   Under **OOP** (the first player), replace **Bets** with `50` for half
   the pot. Under **IP** (the second player), enter `3` in **Raise to**.
   Leave the raise cap at 1 and both all-in switches off.
2. Choose **Apply** → **Solve spot**. Select **Bet 5 bb** → **Raise to 15 bb**.
   The raise is a total of 15 bb. The first player already put in 5 bb,
   so **Call 10 bb** adds 10 to the 30 bb pot. Select a colored square and
   a card combination to compare the EV of folding and calling.
3. Before calling, choose **Save spot**, enter a unique name and press Return.
   In **Library**, search by name or board and choose **Open**. WSolver
   solves the saved setup again at the same decision. Practice answers and
   solver results stay out of the file.

**River start** returns to the first decision. Editing the setup clears the
line. If the saved line is unavailable, **Solve from start** keeps the setup.

Older simple setups still open. For a setup over the 1 MiB Study limit,
use **Edit copy** to shorten it. An older app may reject the whole archive
after you save a custom sizing menu or a line of actions. Back up
`~/Library/Application Support/WSolver/spots.json` before switching versions.
If the file is unreadable, WSolver leaves it unchanged. Restore a valid copy
and choose **Refresh**. Guided lessons remain available. **Delete** asks
for confirmation.

## Set up a different spot

Click the board or **Pick cards**. Choose **Clear**, then pick `Ah 7h 2s`
in order for a flop. Add `4d` for the turn or let WSolver draw from the
unused cards. Click a card on the board to remove it. You can also type
the board directly into the setup panel.

Choose **Paint range** beside either seat. Start with an example or paste
comma-separated hands into **Range text**. Pick a percentage and drag over
the grid. Use **Erase** or drag with the right mouse button to remove hands.

- Pairs sit on the diagonal. `AKs` means matching suits and `AKo` means
  different suits. Painting a square sets the weight for the whole class.
- Live combos exclude cards on the board. At 50%, four live combinations
  count as two weighted combinations. Use `AcKc:0.5` to weight just one.
- Later entries take priority. Erasing aces from `22+` can leave
  `22+,AA:0` in the text. Other hands keep their exact weights.

**Apply** saves the edit to the setup and clears the previous strategy
when the spot changes. **Cancel** or Escape discards the draft. Choose
**Solve spot** to calculate a new strategy or **Example** to start over.

To see card removal in **Study**, set the board to `Qs 9h 4d 2c 6s`.
Enter `AsAd,KhKc:0.5` under **Out of position** and `AsAh,TsTd:0.5`
under **In position**. Choose **Solve spot** and select **AA** at the start.

**Deal share** shows 40% for `AsAd`. The shared ace of spades rules out
`AsAh`, leaving only `TsTd` (weight 0.5). The kings pair with either hand
(0.5 + 0.25). That gives `AsAd` 0.5 of the 1.25 total weight. Later, Study
averages and Practice deals also reflect both players’ previous actions.

Study and Practice cover heads-up no-limit Hold’em from the flop, turn
or river. **Simple** offers one or two bet sizes, half-pot bets on later
streets and no raises. **Advanced sizes** lets each seat use different
bets and raise multiples on each street, with up to two raises per street.
Sizes reaching the threshold (95% of chips behind by default) become all-ins.
Each decision allows **three actions total**. Check leaves room for two
bets. Fold and call leave room for one raise. An extra all-in counts too.

In **Study** → **Solve settings**, choose **Estimate** to preview the tree
without training. Set the memory, iteration and time limits here. They
default to 1,536 MiB, 2,000 iterations and 15 seconds. If the tree is too
large, try fewer bet sizes or **Compact** tables, which trade precision for
memory. Choose **Apply** → **Solve spot**. The solve checks the budget
and reports the same estimate it used for that check.

Click the gap to see iterations and estimated memory. The gap measures
exploitability as a percentage of the starting pot. A time or iteration
stop means the target was missed. Time is checked between iterations.
Setup and final evaluation can add time. The app uses memory beyond the
tree budget.

## More Mac examples

- **Equity** → **Preflop** → **Example** compares `AsAh` with `KdKc`.
  The aces have 81.26% equity across all possible boards. **Use Study**
  copies the Hold’em board and starting ranges before any actions.
  In **Omaha 4** → **Example**, each high hand uses exactly two hole cards
  and three board cards. All three modes split ties and ignore betting.
- **Tools** → **Preflop** → **Load example** → **Solve preflop** starts
  with kings and 20 bb. Choose **Respond** to see who shoves over a raise
  to 2.5 bb, then **Face shove** to compare calling 17.5 bb with folding.
  This two-player model ends before the flop.
- In **Tools**, choose **Reset example** under **Tournament ICM** for
  stacks `50,30,20` and prizes `60,40`.
  Seat 1 risks 30 chips against seat 2. With no ties or dead chips, it needs
  a 58.57% win rate to break even in prize money. The independent chip model
  (ICM) assumes equal skill. It values stacks without using cards.
- For a [push or fold example](#compare-shove-and-call-decisions), compare chip and prize values.

## Replay a history and review a choice

In Terminal, change to the extracted Apple Silicon folder containing
`WSolver.app` and the included [examples](../examples). These commands
use the app’s own executable. You can also try the samples in **Review**.

```sh
solver=./WSolver.app/Contents/MacOS/wsolver
"$solver" demo
"$solver" replay examples/replay.txt
"$solver" replay examples/all-in.txt
"$solver" analyze examples/replay.txt examples/analyze.json
"$solver" session examples/replay.txt examples/session.json
```

From a source checkout, run `cargo build --release --locked` and use
`solver=./target/release/wsolver` instead. A single `-` can replace one
input path to read from standard input.

**Replay** accepts a subset of single-board English PokerStars USD no-limit Hold’em
cash histories (UTF-8, up to 1 MiB). Check each record’s `status` for
errors. Hand amounts are in cents. The `review` decisions use big blinds
(bb). In [the all-in sample](../examples/all-in.txt), hand 202
returns $5 to Ash, shown as a payment of `-500`. All-ins require two dealt
players. Side pots are unsupported.

**Analyze** uses the heads-up postflop choices in `review.decisions`.
Check `review.omissions` for gaps. Both indices start at zero. In
[the request](../examples/analyze.json), `hand_index: 2` picks the third
[record](../examples/replay.txt) and `decision_index: 4` picks Pine’s
river fold with two eights facing 9 bb.

Supply both players’ ranges at the start of that street. Replay never
infers them. Analysis solves a limited betting tree without rake. Inspect
`spot` for the exact assumptions. For `graded`, compare the action EVs
in bb and `ev_loss_bb` for the observed choice. In this sample, calling
beats folding by about 9.18 bb under the supplied ranges. A missed target
or a wager above the effective stack can produce `no_grade`. Read the
reason before changing the ranges or budget.

### Rank decisions in Terminal

**Session** processes 1–32 requests in order. In [the sample](../examples/session.json),
the same three choices as in [Review](#review-a-session) cost 9.229 bb in total.
Pine’s fold tops `ranked` at 9.184 bb. Check `rows` for one unsupported choice and one
`duplicate_request`. Only graded choices enter `total_ev_loss_bb` and
`groups` by street and action. A missed target contributes nothing to the
totals. These losses measure the cost of each choice in the model.

Only the first replayable copy of a hand ID and the first request for each
pair of indices are eligible, even if the first attempt fails. Run a separate
analysis to try different ranges. Save the requests to reproduce the setup.

Keep each range within 16 KiB and each input file within 1 MiB. The session
budget (`max_seconds`) defaults to 30 seconds and allows up to 120. Each
solve can use up to eight threads and 15 seconds of training. Setup, an
iteration and reporting can run past the deadline.

## Rust examples

Use a source checkout matching this guide with
[Rust and the build tools](../README.md#build-from-source). Run Cargo from
the folder containing `Cargo.toml`. The first build may download dependencies.

### Compare Hold’em hands before the flop

```sh
cargo run --release --locked --example preflop_equity
cargo run --release --locked --example preflop_equity -- 'AsAh,KhKd:0.5' 'AdAc,KhKs' 2
```

The default compares `AsAh` with `KdKc`. The second command gives two
ranges and a thread count. Three legal matchups remain after card removal.
Each lookup covers all 1,712,304 boards for that matchup. Zero new
evaluations means the exact counts came from the local table.

### Compare weighted ranges at showdown

```sh
cargo run --release --locked --example equity
cargo run --release --locked --example omaha
cargo run --release --locked --example omaha -- Ah7h2c3c 'KhQhJcTc:0.5,AdAs9d8d' Ac7d6s5s
```

Both accept `-- BOARD RANGE1 RANGE2 [THREADS [MAX_EVALUATIONS]]`. Give a
flop, turn or river. Hold’em accepts classes like `KQs`. Omaha high needs
explicit four-card hands and uses exactly two hole cards and three board
cards. In the last example the first hand gets half the weight of the
second. Player 1 has about 73.33% equity.

The calculators exclude conflicting cards and weight each legal pair by
the product of the two weights. Reach is a hand’s share of legal deals.
Equity includes every legal completion and half of ties. If the work
limit is exceeded, narrow the ranges. There is no betting in these results.

### Check a draw card by card

```sh
cargo run --release --locked --example hand_features
```

The [first hand](../examples/hand_features.rs) matches the [draw in Equity](#count-a-draw-once).
Read `Shared` to see which cards complete both draws.

### Follow a Hold’em line and compare rivers

```sh
cargo run --release --locked --example navigate
cargo run --release --locked --example runouts
cargo run --release --locked --example runouts -- As 8d 3c
```

`navigate` follows a turn check, bet, raise and call, then carries the pot,
remaining stack and weighted ranges to a fresh river solve. Both examples
fix selected turn actions so you can trace the weights.

`runouts` compares rivers after a check, bet and call. Each card’s probability
accounts for both ranges and blockers. Read equity and EV out of position
first, then in position. Frequencies come from fresh solves for the first
player on each river. They can differ from the original turn strategy.

The last command restricts strategy to three cards while keeping all rivers
for equity. Only solves that reach the target enter the weighted strategy
average. Check the share of deals covered before comparing averages.

### Compare river training schedules

```sh
cargo run --release --locked --example river_study
cargo run --release --locked --example raked_river
```

Study and the `solve` command use Chop’s native discounted CFR (DCFR).
The [river study](../examples/river_study.rs) also runs
`wsolver::river::Trainer` on a fixed heads-up river without rake. This
trainer runs serially. Compare the fixed exponents in `Stock` with
`Hs15`, which varies them over the planned iteration budget. Check the
measured gap for each run.

The [fee example](../examples/raked_river.rs) uses the same trainer’s
`run_raked` with `Schedule::Stock` for both cases in the
[Cash river comparison](#compare-river-fees). It prints expected rake,
best-response gains and each hand’s action frequencies and EVs.

### Study an Omaha river or tournament payouts

```sh
cargo run --release --locked --example plo_river
cargo run --release --locked --example tournament -- 50,30,20 60,40 1 2
```

`plo_river` solves heads-up Omaha high with four hole cards. It allows
checks, bets up to the pot or remaining stack, folds and calls. There are
no raises or rake. In the first spot the first player must check. The
weak hand should bluff about half the time and the player facing the bet
should call about half the time. The gap measures the average gain from
a best response as a percentage of the pot in this tree.
Only `Target` means the solve met its goal.

`tournament` takes 2–10 positive stacks, prizes in descending order and
two optional seat numbers starting at 1. The independent chip model (ICM)
assumes equal skill. Expected prizes use the payout units. The example
pays 60 and 40, then zero. Seat 1 risks 30 chips against seat 2. This
comparison transfers the smaller stack and assumes no ties or dead chips.

### Compare shove and call decisions

```sh
cargo run --release --locked --example shove
```

In **Tools** → **Push / fold**, choose **Example** → **Compare**.
The app and this example use `wsolver::icm::shove`. Stacks `8,6,6`
include posts of 0.5 and 1. The third seat sits out. A tie restores the
starting stacks. Against a shove from `QdQh`, the model calls with `AcKc`
for chips and folds for prizes. Calling gains 0.55 chips over folding but
costs 4.82 expected prize units with payouts `60,40`. The idle seat can
benefit when another player busts.

Read each seat’s gain from changing strategy alone in that model’s units.
A missed target means the result is still an estimate. Small gains do
not prove convergence in the general-sum tournament game.
