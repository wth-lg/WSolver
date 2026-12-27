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
three choices cost about 9.23 bb in total under the supplied ranges.
Pine’s fold tops `ranked`. Check `rows` for one unsupported choice and one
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
```

Study and the `solve` command use Chop’s native discounted CFR (DCFR).
The [Rust example](../examples/river_study.rs) also runs
`wsolver::river::Trainer` on a fixed heads-up river without rake. This
trainer runs serially. Compare the fixed exponents in `Stock` with
`Hs15`, which varies them over the planned iteration budget. Check the
measured gap for each run.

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
