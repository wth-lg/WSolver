# WSolver

On **Home**, choose **Start lesson** to face a river bet with queens.
How often do you need to win to call? Find the price, then play the hand
in **Practice**. WSolver runs offline on your Mac without an account.

[Download the latest WSolver for Apple Silicon](https://github.com/wth-lg/WSolver/releases/latest)
· [Mac examples and Terminal commands](docs/local-tools.md)
· [Poker research guide](docs/README.md)

Under **Assets**, choose the Apple Silicon app ZIP. Unzip it in Finder and
open **WSolver.app**. Keep **examples** and **docs** beside the app.
This guide covers 0.7.0. For an earlier download, use the guide in its ZIP.

The app is signed ad hoc, without an Apple Developer ID or notarization.
macOS may block the first launch.

## Mac quick start

1. Choose **Start lesson → Price the call**. The pot holds 20 big blinds
   (bb). Your 10 bb call makes a 30 bb pot, so you need to win **1 in 3**
   to break even. Choose that answer.
2. Choose **How to read Study → Solve in Study**. The percentage beside
   **Call 10** shows how often the model calls. It calls about half the
   time even though it needs to win only one call in three.
3. Open **Practice → Play hand** and choose **Call 10**. You might lose
   the pot even with zero expected value (EV) loss. Try **New hand → Fold**
   and [compare the two choices](docs/local-tools.md#play-a-hand).
   Choose **Back to Practice** to return or [start a drill](docs/local-tools.md#practice-a-decision).

To skip the lesson, choose **Resume Study** on **Home**.
[Set up a hand](docs/local-tools.md#set-up-a-different-spot) or
[save a decision](docs/local-tools.md#save-a-decision-facing-a-raise).
**Save spot** keeps the setup and line for a fresh solve. To keep this
strategy too, check **Include solved results** and choose **Save solution**.
Return via [Library → Saved solutions → Reopen](docs/local-tools.md#reopen-a-saved-solution).

![Queens facing a 10 bb bet in WSolver 0.6.0 Practice](https://github.com/wth-lg/WSolver/releases/download/v0.6.0/Practice.png)

*Practice in WSolver 0.6.0.*

## Try another hand

- **Library → Flop reports** · [Compare how often players call a shove](docs/local-tools.md#browse-flops) across five flops.
- **Study → Advanced sizes** · [Try a 9 bb bet and a 40% raise](docs/local-tools.md#save-a-decision-facing-a-raise).
- **Review** · [Explain the river call with eights](docs/local-tools.md#open-a-graded-hand-in-study) or [find a PokerCraft hand](docs/local-tools.md#review-a-pokercraft-hand).
- **Practice → History** · [Retry a costly choice](docs/local-tools.md#retry-a-practice-mistake) with the same cards.
- **Tools → Table → Wide ranges** · [Test a different strategy on fresh deals](docs/local-tools.md#train-wide-preflop-ranges).
- **Equity → Multiway** · [Estimate three players’ pot shares](docs/local-tools.md#sample-wide-ranges) before the flop.
- **Tools → Table → Bubble** · [Compare chips and prizes](docs/local-tools.md#compare-chips-and-prizes) facing the same shove.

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
The bundle uses the Cargo version (`0.7.0`) and a separate build number
(`11`) from `[package.metadata.macos]` in Cargo.toml.
The app stays at `target/WSolver.app` even if you set `CARGO_TARGET_DIR`.
The commands below assume the default Cargo output directory.

<details>
<summary>Command-line demo, input formats and solver limits</summary>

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

</details>
