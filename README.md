# WSolver

[Download the latest WSolver for Apple Silicon](https://github.com/wth-lg/WSolver/releases/latest).
Under **Assets**, choose the Apple Silicon app ZIP. Unzip it in Finder and
open **WSolver.app**. Keep **examples** and **docs** beside the app for the
[local command-line tools](docs/local-tools.md).

Study, practice and review hands offline without Rust or an account.
This guide covers 0.2.0. If the latest release is older, use its bundled guide.
The app is signed ad hoc, without an Apple Developer ID or notarization.
macOS may block the first launch.

## Mac quick start

1. Open **Library** → **Catch a bluff**. In this heads-up Hold’em lesson,
   queens face a bet of 10 big blinds (bb) into 10 bb on the river.
   You beat a bluff but lose to three kings.
2. Choose **Practice**. Click **Fold** or **Call 10**, or press the number
   on the action. Each answer shows how often the solver plays each action
   and its expected payoff (EV). Here **Close** means both actions are
   within 0.01 bb of the best EV.
3. **EV loss** is the difference between the best EV and your choice.
   The session tracks answers, grades and total EV cost. Only solves that
   meet the target count toward the grade and cost.
   Press Space or Return for another deal. Hands can repeat because the
   deal reflects how often each hand reaches the decision.

![Practice in WSolver 0.1.0 on the Mac](https://github.com/wth-lg/WSolver/releases/download/v0.1.0/Practice.png)

## Save a decision facing a raise

1. Return to **Study** with **Catch a bluff** open. Choose **Advanced sizes**.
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

## Compare hands, review play and value tournament chips

- **Equity** → **Preflop** → **Example** compares `AsAh` with `KdKc`.
  The aces have 81.26% equity across all possible boards. **Use Study**
  copies the Hold’em board and starting ranges before any actions.
  In **Omaha 4** → **Example**, each high hand uses exactly two hole cards
  and three board cards. All three modes split ties and ignore betting.
- In **Review** → **Examples**, open **Filter**. Select **River**, then
  **Bet** → **Fold** → **Apply**. Only hand #103 matches. At Pine’s fold,
  choose **Grade decision**. Calling beats folding by about 9.18 bb with
  the sample ranges. For your own hands, supply both street-start ranges.
  Grading covers supported heads-up postflop decisions. For several hands,
  try the [Terminal session report](docs/local-tools.md#rank-decisions-in-terminal).
- **Tools** → **Preflop** → **Load example** → **Solve preflop** starts
  with kings and 20 bb. Choose **Respond** to see who shoves over a raise
  to 2.5 bb, then **Face shove** to compare calling 17.5 bb with folding.
  This two-player model ends before the flop.
- In **Tools**, choose **Reset example** under **Tournament ICM** for
  stacks `50,30,20` and prizes `60,40`.
  Seat 1 risks 30 chips against seat 2. With no ties or dead chips, it needs
  a 58.57% win rate to break even in prize money. The independent chip model
  (ICM) assumes equal skill. It values stacks without using cards.
- **Tools** → **Push / fold** → **Example** → **Compare** shows how prizes
  change a decision. With stacks `8,6,6` and prizes `60,40`, `AcKc` facing
  `QdQh` gains about 0.55 chips by calling instead of folding, but gives up
  about 4.82 in expected prizes. The third player sits out.

Review accepts a subset of single-board English PokerStars USD no-limit
Hold’em cash histories (UTF-8, up to 1 MiB). All-ins require two dealt
players. Side pots are unsupported. Choose **Import hands**, paste the
text and select **Load hands**. Dropping a file onto Review loads it
immediately. Imports replace the current list and stay in memory on this Mac.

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
See the [poker research guide](docs/README.md) for background.

## Build from source

From this checkout, use Rust 1.95 or later and the macOS command line tools.

```sh
export PATH="$HOME/.cargo/bin:$PATH"
scripts/bundle-mac.sh
open target/WSolver.app
```

For a terminal launch, run `cargo run --release --locked` without arguments.
The script bundles the same executable and a Dock icon, signs the app ad hoc
and verifies the signature. Distribution signing and notarization are separate.
The bundle uses the stable Cargo version (`0.2.0`) and a separate positive
integer build number (`6`) from `[package.metadata.macos]` in Cargo.toml.
The app stays at `target/WSolver.app` even if you set `CARGO_TARGET_DIR`.
The commands below assume the default Cargo output directory.

## Run the command-line demo

```sh
cargo run --release --locked -- demo
```

Who should bluff into a 10 bb pot? In [the demo](examples/river.json), the
first player has either three kings or a pair of threes. The other player
has queens. The only bet is 10 bb. Look at the second entry in each
`strategy` array. The kings should bet almost always, the threes should
bluff about half the time, and the queens should call about half the time.
A bluff breaks even when the opponent folds half the time. A call breaks
even when one bet in three is a bluff.

## Solve your own spot

```sh
target/release/wsolver estimate examples/turn.json
target/release/wsolver solve examples/turn.json
target/release/wsolver solve - < examples/flop.json
target/release/wsolver preflop examples/preflop.json
target/release/wsolver three examples/three.json
```

Edit a copy of a sample. WSolver uses the native
[chop-solver 0.7.0](https://docs.rs/chop-solver/0.7.0/chop_solver/) spot
and result types. The heads-up postflop solver runs discounted CFR (DCFR)
on the selected betting tree. It deals all remaining public cards, with
equivalent suits grouped by default. The result applies to the given
ranges and actions. There is no rake.

- Give `board` three, four or five distinct cards. Set `pot` and the
  effective stack behind (`stack`) in big blinds at the start of the street.
- `oop_range` acts first. Both it and `ip_range` accept comma-separated
  hands such as `AA,KQs,AJo,44:0.5,AhKh`. Weights run from 0 to 1. Later
  entries replace earlier weights. Board cards block conflicting hands.
- Supply a menu for each remaining street, including the current one.
  `{"bet":[50,100],"raise":[75],"allin":false}` offers half-pot and pot
  bets and a raise of 75% of the pot after calling. Each menu needs `bet`,
  which may be empty. Use `turn_ip`, for example, to override the IP menu.
  The engine filters undersized raises. It offers all-ins by default and
  converts sizes reaching `allin_threshold` (default 0.95 of chips behind)
  to all-ins even with `allin:false`.
- `lines` selects decisions on this street. `[[],["check"],["bet:5"]]`
  asks for the root, the response to a check and the response to a 5 bb bet.
  Sized steps select the closest aggressive action. Use the returned
  amounts to check which sizes the tree offers. Empty or omitted `lines`
  returns the root. Use `after` to start partway through a street with
  the ranges that reached that point.
- To study a player who never bluffs with threes, add
  `"locks":[{"line":[],"hands":"3d3s","strategy":{"check":1}}]` to the
  river demo. Locked frequencies must sum to one. Best responses respect
  each player's own locks.

## Read the result

A successful solve writes one JSON document to stdout. `nodes` follows
`lines` in order. Player 0 is out of position and player 1 is in position.
An action's `amount` is the total that player will have put in on this
street. For each combo, `strategy` gives average frequencies and `ev`
gives the expected payoff in bb from the start of the spot, both in
`actions` order. A null EV means no compatible opposing hand has
appreciable reach. `reach` includes the combo's starting `weight` and its
own previous action probabilities. `opponent_reach` gives the fraction of
the opposing range weight reaching the node.

`exploitability_pct` is the mean gain available to the players through
unilateral best responses, as a percentage of the starting pot. A target
of `0.1` means 0.1% of the pot. Only `stopped: "target"` means the solve
met `target_exploitability`. Treat `"iterations"` and `"deadline"` as
unfinished estimates. Check the measured gap before studying them.

- [Preflop](examples/preflop.json) models opening or folding, facing a
  shove or fold, then calling or folding. It uses a fixed equity table.
  Stacks include posted chips. The starting pot is posted plus dead money.
  The sample stops at 1,000 iterations before reaching its target. The
  Mac example allows 2,000 iterations.
- [Three players](examples/three.json) supports turn and river spots with
  individual stacks. Players act in array order. All can win the initial
  pot. `gains_pct` gives each player's possible gain, and
  `exploitability_pct` is their mean. A small mean can hide a larger
  individual gain. DCFR has no general convergence guarantee in this game.
  Three-player spots do not accept locks.

## Set limits and integrate

- The CLI’s native solves use a private Rayon pool. Set `threads` to 1–64
  (default 2), `max_iterations` to 1–100,000 and `max_seconds` to a positive
  value up to 3,600 (default 60). Time is checked after each iteration.
  Setup, a full iteration, best-response checks and reporting can overrun
  the deadline. Engine `seconds` excludes WSolver’s tree check.
- Heads-up `estimate` reports `tree_nodes`, `total_mb` and `fits` without
  training. `seconds_per_iteration` is the engine's rough two-thread
  projection. `solve` rejects trees that fail the estimate. The budget
  covers nodes, strategy and regret storage, and showdown tables.
  Set `max_memory_mb` to 1–4,096 MiB (default 1,024) for postflop jobs.
  The three-player budget covers the expanded tree and training arrays.
  Peak process memory can be higher in either mode.
- Heads-up trees allow 50,000,000 nodes on the flop and 500,000 on the
  turn or river. Three-player trees allow 200,000 nodes counting the river
  subtree once. Menus allow ten bets (percent and bb combined) and
  ten raises (percent, bb and multiples combined). A geometric bet and
  the all-in option are separate. `raise_cap` allows 0–8 raises per street
  (default 3). Request up to 64 lines and 64 heads-up locks.
- To bound estimation work, WSolver rejects more than 100 million potential
  heads-up paths before stack or suit pruning. It multiplies the remaining
  card counts (49 then 48) by each street's check-through and bet sequences
  through the raise cap. It uses the larger raise menu for both players
  and excludes the separate all-in option. Reduce sizes or `raise_cap` if
  this rejects a shallow tree.
- In Rust, use `wsolver::solve(wsolver::from_json(bytes)?)?` and serialize
  the returned `Solution` with serde. For cancellation, launch the built
  `wsolver solve -` as a child, write one JSON spot (up to 1 MiB), close
  stdin and drain stdout and stderr. Terminate and reap that child to
  cancel. Consume stdout only after a successful exit. Invalid inputs
  produce an error on stderr and a nonzero exit.
