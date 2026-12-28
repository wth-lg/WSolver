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

This guide covers 0.29.0. Each ZIP includes its own guide. If you saved
[live progress](docs/local-tools.md#save-live-progress) in 0.28, keep that
app in a separate folder before updating. Resuming requires the same build.

## Mac quick start

1. On **Home**, keep **Catch a bluff** and choose **Start lesson → Price the call**.
   With 20 big blinds (bb) in the pot, calling costs 10 bb and makes
   a 30 bb pot. You need 10 ÷ 30 to break even. Choose **1 in 3**.
2. Choose **How to read Study → Solve in Study**. **Line reach** shows
   that about 75% of deals get to this bet. **Whole range at this decision**
   combines all hands that got here. **Class mix** covers every pair of
   queens. **Hand mix** shows how often the model plays each move with
   your exact suits. Here it calls **49.9%** of the time.
3. Choose **Practice** for a blind question. Press **1** to fold or **2** to
   call. Press **R** for [Answer details](docs/local-tools.md#review-this-answer)
   to compare the call price with the estimated loss.

Press **Esc** and choose **Next hand** to [forecast the mix](docs/local-tools.md#forecast-a-mix).
Back in **Study**, [choose exact suits](docs/local-tools.md#choose-a-hand-and-read-the-gap)
or use **What if?** to [try folding every time](docs/local-tools.md#preview-a-class).

[Take the lesson by keyboard](docs/local-tools.md#take-the-lesson-by-keyboard).
Study’s table and the Practice question expose cards, price and available
moves to Mac accessibility tools. Practice adds feedback after you answer.

On **Home**, try **Count outs** or **Draw two ways**, then **Start lesson**.
Under **Another hand in Study**, **Open example** and **Practice example**
use a different river.
[New solve](docs/local-tools.md#local-tools) lets you set up a hand.
Use **Continue draft** to return to an unsolved Study.

## Practice a solved hand

Choose **Ready cash** on **Home** or in **Library** to explore
[12 solved hands](docs/local-tools.md#ready-cash). Try **Raised pot → Ace high**.
Save any work you want to keep. **Open in Study** replaces the current spot.
Choose **Practice this decision → Drill → This decision → 5 → Start drill**.
You play the big blind on the flop. Check or bet 2.5 bb into 5 bb.

To keep a favorite, [save the solution](docs/local-tools.md#drill-a-saved-decision)
and choose **Library → Saved solutions → Pin for practice**.
On **Home**, choose **Practice 5 questions**. **Set goal** adds a label
and optional review date. **Resume question** continues a paused drill
in the same window.

For a shared `.wsol`, choose **Review file…** in **Saved solutions**.
Check the file before choosing **Add to Library**. Use **Drill here** on
[From file](docs/local-tools.md#keep-a-shared-decision) entries for private
practice outside Study, Home pins and History.

WSolver starts with **Classic** cards. Hearts and diamonds are red.
Clubs and spades are black. Choose **Home → Four colors** for blue
diamonds and green clubs this session.

![Catch a bluff on Home in the latest WSolver release](https://github.com/wth-lg/WSolver/releases/latest/download/Home.png)

## Try another decision

- In **Study → What if?**, [play against a player who never bluffs](docs/local-tools.md#play-against-these-rules).
  Compare the result of one deal with the average value of your choice.
- In **Tools → Table → [Blinds to flop](docs/local-tools.md#blinds-to-flop)**,
  see how a bet and call change the odds of the next card.
- In **Tools → Preflop → [Heads-up charts](docs/local-tools.md#read-a-heads-up-chart)**,
  [practice facing a shove](docs/local-tools.md#practice-a-preflop-decision)
  or choose **12 bb → Limp → Check**. [Study a flop](docs/local-tools.md#study-a-flop-from-a-chart)
  opens a separate game with both players’ weighted ranges.
- In **Tools → Omaha → Explore streets**, choose [From blinds](docs/local-tools.md#play-omaha-from-the-blinds).
  See how a raise and call make a 12-chip pot, then play to the river.
- Drop [river.ohh](examples/river.ohh) into **Review**.
  [Grade the river raise](docs/local-tools.md#grade-an-open-hand-history) with aces.
  Why did a winning hand show an estimated loss?
- In a live **Compact solver → Stock** run, [Save progress](docs/local-tools.md#save-live-progress)
  lets you continue training on this Mac with the same app build.
- [Inspect a live strategy](docs/local-tools.md#inspect-a-live-strategy) from
  turn to river, [refine it](docs/local-tools.md#refine-a-live-solve) or
  [compare a call across cards](docs/local-tools.md#compare-one-decision-across-cards).
- [Review a whole hand](docs/local-tools.md#review-a-whole-hand). Preflop,
  **Paid now** shows the cash added on one move. **Results** shows the
  hand’s net outcome. **Grade decision** estimates the cost of a postflop
  move under your chosen ranges.
  [Decision patterns → Current filter](docs/local-tools.md#decision-patterns)
  counts matching choices and shows how many you graded.
- [Practice a Review decision](docs/local-tools.md#practice-a-review-decision),
  [combine hand histories](docs/local-tools.md#combine-hand-histories),
  [study a flop](docs/local-tools.md#study-this-flop) or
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
- In **Tools → Omaha → Preflop**, [change the shove mix](docs/local-tools.md#face-an-omaha-shove).
  When does calling 10 into 22 pay? Then [try Omaha](docs/local-tools.md#try-omaha),
  [compare chips and prizes](docs/local-tools.md#call-for-chips-or-prizes)
  or [play through a hand](docs/local-tools.md#play-an-omaha-hand).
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
  [Save report…](docs/local-tools.md#continue-a-saved-flop-report) keeps your work.
  Reopen it to **Continue pending**, **Retry misses** or
  [compare two saved reports](docs/local-tools.md#compare-two-saved-flop-reports).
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

The script builds and verifies `target/WSolver.app` (0.29.0, build 33).
See [Terminal commands and solver limits](docs/local-tools.md#solve-your-own-spot),
[`solve-compact` strategy reports](docs/compare-cfr.md#solve-one-method-and-inspect-queens)
and [Rust examples](docs/local-tools.md#rust-examples).
