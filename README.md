# WSolver

[Download WSolver for Apple Silicon](https://github.com/wth-lg/WSolver/releases).
Choose the Apple Silicon app ZIP under **Assets**, unzip it in Finder and open
**WSolver.app**. You can study and practice offline without Rust or an account.

- **Study** and **Practice** solve heads-up no-limit Hold’em spots on the
  flop, turn or river. **Library** holds lessons and your saved decisions.
- **Equity** compares two weighted Hold’em or four-card Omaha high ranges at showdown.
- [Local tools](docs/local-tools.md) cover hand histories in the app’s command
  line and Rust examples for runout reports, Omaha river play and tournament prizes.

## Try a bluff catcher

1. Open **Library** → **Catch a bluff**. You have queens and face a bet of
   10 big blinds (bb) into 10 bb. You beat a bluff but lose to three kings.
2. Choose **Practice** and decide whether to call or fold. Compare the
   expected payoff (EV) of both actions. EV loss is the difference between
   the best action and your choice. Here, either choice should cost very little.
3. **Next hand** hides the answer again. Return to **Study** to inspect
   the strategy. Other lessons cover a mixed river strategy, a turn draw
   and a short-stack flop.

## Follow a decision and save it

Open **Library** → **Read a split** for the opening river. Choose **Check**,
then **Bet 6 bb**. The first player now faces a 6 bb call with 18 bb in
the pot. Select a colored square, then a specific pair of cards to compare
action frequencies and EVs from the start of the spot. The grid weights
hands by how often the acting player reaches this decision. Actions that
end the street show the outcome.

Choose **Save spot** in Study or Practice, enter a unique name and press
Return. WSolver saves the board, pot, effective stack, ranges, bet sizes,
thread count, target gap and actions so far. It omits practice answers and
solver results. Choose **River start** to go back.

In **Library**, search by name or board and choose **Open** to solve again
at the saved decision. If the line is unavailable, **Solve from start**
keeps the settings and returns to the first decision. Editing the setup
also clears the line.

Alpha 4 reads alpha 3 archives. Older versions may reject the archive once
you save a decision beyond the start. Back up
`~/Library/Application Support/WSolver/spots.json` before switching versions.
If WSolver cannot read the file, it leaves it unchanged. Restore a valid copy
and choose **Refresh**. Guided lessons remain available. **Delete** asks
for confirmation.

## Compare showdown equity

Open **Equity** and choose **Use Study** to copy the Hold’em board and
starting ranges. The actions you followed in Study do not narrow these
ranges. Edit either seat and choose **Calculate equity**. Choose **Omaha 4**
→ **Example** for a deal where each hand must use exactly two hole cards
and three board cards. Each tie counts for half the pot. No betting is modeled.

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

The desktop offers one or two bet sizes as percentages of the pot on the
current street and a half-pot bet on later streets. It allows no raises.
Bets reaching 95% of the stack become all-ins. For more choices use the CLI.

Each desktop solve has a 1,536 MiB tree budget, 2,000 iterations and a
15-second training deadline checked between iterations. Setup and final
evaluation can take longer. The gap is exploitability as a percentage of
the starting pot. Click the gap to see iterations and estimated memory.
A time or iteration limit means the target was missed.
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
For Cargo version `0.1.0-alpha.4`, the bundle shows version `0.1.0` and build `4`.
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
- [Three players](examples/three.json) supports turn and river spots with
  individual stacks. Players act in array order. All can win the initial
  pot. `gains_pct` gives each player's possible gain, and
  `exploitability_pct` is their mean. A small mean can hide a larger
  individual gain. DCFR has no general convergence guarantee in this game.
  Three-player spots do not accept locks.

## Set limits and integrate

- Each job gets a private Rayon pool. Set `threads` to 1–64 (default 2),
  `max_iterations` to 1–100,000 and `max_seconds` to a positive value up
  to 3,600 (default 60). The engine checks time after each iteration.
  Setup, a full iteration, best-response checks and reporting can overrun
  the deadline. Engine `seconds` excludes WSolver's preliminary estimate.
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
