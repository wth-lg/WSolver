# Local tools

[Open the Mac app](../README.md) for guided practice. The same app can
write JSON in Terminal. Everything below runs locally.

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
```

From a source checkout, run `cargo build --release --locked` and use
`solver=./target/release/wsolver` instead. A single `-` can replace one
input path to read from standard input.

**Replay** accepts single-board English PokerStars USD no-limit Hold’em
cash histories (UTF-8, up to 1 MiB). Check each record’s `status` for
errors. Hand amounts are in cents. In [the all-in sample](../examples/all-in.txt), hand 202
returns $5 to Ash, shown as a payment of `-500`. All-ins require two dealt
players. Side pots are unsupported.

**Analyze** uses the heads-up postflop choices in `review.decisions`.
Check `review.omissions` for gaps. Both indices start at zero. In
[the request](../examples/analyze.json), `hand_index: 2` picks the third
[record](../examples/replay.txt) and `decision_index: 4` picks Pine’s
river fold with two eights facing 9 big blinds (bb).

Supply both players’ ranges at the start of that street. Replay never
infers them. Analysis solves a limited betting tree without rake. Inspect
`spot` for the exact assumptions. For `graded`, compare the action EVs
in bb and `ev_loss_bb` for the observed choice. In this sample, calling
beats folding by about 9.18 bb under the supplied ranges. A missed target
or a wager above the effective stack can produce `no_grade`. Read the
reason before changing the ranges or budget.

## Rust examples

Use a [source checkout](https://github.com/wth-lg/WSolver/tree/v0.1.0) with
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

The Rust API `wsolver::icm::shove` models a preflop shove or fold followed
by a call or fold. Only two seats act. In the first two examples, `AcKc`
calls against `QdQh` for chip EV but folds for prize EV with a third stack
still in the tournament. Check each player’s gain from changing strategy
alone. A missed target means the result is still an estimate. This betting
model is available only in Rust. The desktop ICM tool prices stacks.
