# WSolver

Study poker hands offline on your Mac. Start with a pair of queens facing a
river bet. How often do you need to win to call?

[Download the latest WSolver for Apple Silicon](https://github.com/wth-lg/WSolver/releases/latest)
· [Local guide](docs/local-tools.md)
· [Poker research](docs/README.md)

Under **Assets**, choose the app ZIP. Unzip it in Finder and open
**WSolver.app**. Keep **examples** and **docs** beside the app. The app is
signed ad hoc, without an Apple Developer ID or notarization. macOS may
block the first launch. No account is required.

Practice history stays in memory by default. To keep up to 200 answers,
open **Practice → History**. Choose **Save on Mac** for summaries or
**Save details** to include the line and action values.
[Check what gets saved](docs/local-tools.md#save-practice-history)
before confirming. Range scores stay in memory.

This guide covers 0.20.0. For earlier versions, use the guide in the ZIP.

## Mac quick start

1. On **Home**, keep **Catch a bluff** and choose **Start lesson → Price the call**.
   With 20 big blinds (bb) in the pot, calling costs 10 bb and makes
   a 30 bb pot. You need 10 ÷ 30 to break even. Choose **1 in 3**.
2. Choose **How to read Study → Solve in Study**. Look for **Call 10**.
   The model calls about half the time with queens. Compare that frequency
   with the one-in-three chance of winning needed to break even.
   To see why always calling can backfire, [preview a change](docs/local-tools.md#try-a-different-move)
   before Practice.
3. Try **Practice → Call 10 → Review this answer** to compare calling
   and folding. Press **Esc**, then **History → Progress** to
   [track your results](docs/local-tools.md#read-practice-progress).

[Take the lesson by keyboard](docs/local-tools.md#take-the-lesson-by-keyboard)
or [review a Practice answer](docs/local-tools.md#review-this-answer).

On a fresh launch, **Open example** shows a different solved river.
Choose **Home** under the WSolver name for [New solve or Open saved work](docs/local-tools.md#local-tools).
**Browse drills** includes [five questions from a saved decision](docs/local-tools.md#drill-a-saved-decision).

WSolver starts with **Classic** cards. Hearts and diamonds are red.
Clubs and spades are black. Choose **Home → Four colors** for blue
diamonds and green clubs this session.

![Catch a bluff on Home in the latest WSolver release](https://github.com/wth-lg/WSolver/releases/latest/download/Home.png)

## Try another decision

- [Refine a live solve](docs/local-tools.md#refine-a-live-solve) without
  starting over, or [compare a call across river cards](docs/local-tools.md#compare-one-decision-across-cards).
- [Review a whole hand](docs/local-tools.md#review-a-whole-hand). Which cost
  more in the model, checking the turn or folding the river?
- [Practice a Review decision](docs/local-tools.md#practice-a-review-decision),
  [combine hand histories](docs/local-tools.md#combine-hand-histories) or
  [reuse a pair of ranges](docs/local-tools.md#reuse-review-ranges).
- In **Tools → Table → [Several flops](docs/local-tools.md#compare-several-flops)**,
  see why a fold makes a king-high flop more likely in a three-player game.
- [Try the Blocker demo](docs/local-tools.md#compare-two-rivers). Why does
  the chance of the ace of clubs change after a bet and a call?
- Which turn bet can you drop? In **Tools → Solver lab → Compare sizes**,
  try [Simplify sizes](docs/local-tools.md#simplify-sizes) from both seats.
- In **Tools → Push / fold → Bounties**, try the
  [KO example](docs/local-tools.md#call-with-ace-king). Does ace-king call
  against queens?
- In **Tools → Omaha**, choose [Try Omaha](docs/local-tools.md#try-omaha).
  Can you make a flush with four spades on the board? Then [compare chips
  and prizes](docs/local-tools.md#call-for-chips-or-prizes) on a tournament river.
- [Walk the betting tree](docs/local-tools.md#walk-the-betting-tree) and
  [copy each player’s range](docs/local-tools.md#copy-ranges) after a bet.
- [Review a rare decision](docs/local-tools.md#review-a-rare-decision)
  where the more frequent action costs over 5 bb.
- [Call for chips or fold for prizes?](docs/local-tools.md#compare-a-holdem-river-call)
  Try **Tools → Tournament ICM → Hold’em**.
- [Price a knockout](docs/local-tools.md#price-a-knockout) in
  **Tools → Tournament ICM → Bounties**. How much pays out right away?
- In [Tools → Cash games → From Study](docs/local-tools.md#compare-cash-fees),
  compare the same turn with and without rake.

Try a flop in [Matchups](docs/local-tools.md#choose-a-cash-matchup),
[practice a whole range](docs/local-tools.md#practice-a-whole-range)
or [follow a six-seat side pot](docs/local-tools.md#follow-a-side-pot).

You can also [try queens against a player who never bluffs](docs/local-tools.md#remove-the-bluffs),
[compare two suits](docs/local-tools.md#compare-hand-groups),
[read an EV map](docs/local-tools.md#read-the-ev-map) or
[try two training methods](docs/local-tools.md#compare-training-methods).
To [find a task](docs/local-tools.md#find-a-task), press **Command-K**.

Why does Compact start with Stock? The [SAP study](docs/sap-study.md)
found that the trial predictor never beat Stock on round count across
24 new spots. [Download the study data](https://github.com/wth-lg/WSolver/releases/download/v0.20.0/WSolver-SAP-study.zip).

## Build from source

Use Rust 1.95 or later and the macOS command line tools.

```sh
export PATH="$HOME/.cargo/bin:$PATH"
scripts/bundle-mac.sh
open target/WSolver.app
```

The script builds and verifies `target/WSolver.app` (0.20.0, build 24).
See [Terminal commands and solver limits](docs/local-tools.md#solve-your-own-spot),
[`solve-compact` strategy reports](docs/compare-cfr.md#solve-one-method-and-inspect-queens)
and [Rust examples](docs/local-tools.md#rust-examples).
