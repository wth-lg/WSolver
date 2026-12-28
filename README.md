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

This guide covers 0.23.0. For earlier versions, use the guide in the ZIP.

## Mac quick start

1. On **Home**, keep **Catch a bluff** and choose **Start lesson → Price the call**.
   With 20 big blinds (bb) in the pot, calling costs 10 bb and makes
   a 30 bb pot. You need 10 ÷ 30 to break even. Choose **1 in 3**.
2. Choose **How to read Study → Solve in Study**. Facing **OOP Bet 10**,
   the model calls **49.9%** of the time with queens. That’s a play
   frequency. One in three is the chance of winning needed to break even.
3. Try **What if? → Class → Fold only → Preview mix**. Now all six pairs
   of queens fold in the draft. Under **Gain from adapting**, the bettor
   can earn **+2.4998 bb** more per starting deal by changing when to bet.
4. Choose **Show this line**. The bet already happened and the bettor
   has no more moves. The gain is **zero**. Press **Esc** to return to
   the original Study. [Explore the two views](docs/local-tools.md#preview-a-class).

In **Practice**, press **1** to fold or **2** to call, then **R** to
[review your answer](docs/local-tools.md#review-this-answer). Or stay in
Study to [choose exact suits and read the gap](docs/local-tools.md#choose-a-hand-and-read-the-gap).

[Take the lesson by keyboard](docs/local-tools.md#take-the-lesson-by-keyboard).
Study’s table and the Practice question expose cards, price and available
moves to Mac accessibility tools. Practice adds feedback after you answer.

On a fresh launch, **Open example** shows a different solved river.
Choose **Home** under the WSolver name for [New solve or Open saved work](docs/local-tools.md#local-tools).

To practice tomorrow, choose **Save spot** in Study. Name the decision and
select **Include solved results → Save solution**. In **Library → Saved solutions**,
choose **Pin for practice**. After restarting, **Home → Practice 5 questions**
[draws fresh hands at that decision](docs/local-tools.md#drill-a-saved-decision).

For a shared `.wsol`, choose **Review file…** in **Saved solutions**.
Check the file before choosing **Add to Library**. Use **Drill here** on
[From file](docs/local-tools.md#keep-a-shared-decision) entries for private
practice outside Study, Home pins and History.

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
  To remove just one raise, use [Edit lines](docs/local-tools.md#edit-lines).
- In **Tools → Push / fold → Bounties**, try the
  [KO example](docs/local-tools.md#call-with-ace-king). Does ace-king call
  against queens?
- In **Tools → Omaha**, choose [Try Omaha](docs/local-tools.md#try-omaha).
  Can you make a flush with four spades on the board? Then [compare chips
  and prizes](docs/local-tools.md#call-for-chips-or-prizes). In **Prize example**,
  choose **Check → Bet 20 → Practice this decision**. [Switch to Chips
  and try a short stack](docs/local-tools.md#practice-an-omaha-decision).
- [Walk the betting tree](docs/local-tools.md#walk-the-betting-tree) and
  [copy each player’s range](docs/local-tools.md#copy-ranges) after a bet.
- [Review a rare decision](docs/local-tools.md#review-a-rare-decision)
  where the more frequent action costs over 5 bb.
- [Call for chips or fold for prizes?](docs/local-tools.md#compare-a-holdem-river-call)
  Try **Tools → Tournament ICM → Hold’em** or [bring the queens lesson](docs/local-tools.md#fund-a-study-spot).
- Choose **Library → Flop reports → Compare → Run comparison** with the
  default picks. Choose **Next** twice, then [Practice line](docs/local-tools.md#practice-a-flop-line)
  **→ 5 deals** to face a shove. Press **Esc** to return to the report.
  [Inspect a flop](docs/local-tools.md#inspect-one-flop) to see how much
  it counts or [suggest boards](docs/local-tools.md#suggest-boards).
- [Price a knockout](docs/local-tools.md#price-a-knockout) in
  **Tools → Tournament ICM → Bounties**. How much pays out right away?
- In [Tools → Cash games → From Study](docs/local-tools.md#compare-cash-fees),
  compare the same turn with and without rake.

Try a flop in [Matchups](docs/local-tools.md#choose-a-cash-matchup),
[practice a whole range](docs/local-tools.md#practice-a-whole-range)
or [call your last chip in the Six-seat lesson](docs/local-tools.md#call-your-last-chip).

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

The script builds and verifies `target/WSolver.app` (0.23.0, build 27).
See [Terminal commands and solver limits](docs/local-tools.md#solve-your-own-spot),
[`solve-compact` strategy reports](docs/compare-cfr.md#solve-one-method-and-inspect-queens)
and [Rust examples](docs/local-tools.md#rust-examples).
