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

This guide covers **0.86.0**. Each ZIP includes its own guide. To resume
[live progress](docs/local-tools.md#save-live-progress) from 0.74 or earlier,
keep the original app in a separate Finder folder. Only the same build
can resume it. Versions 0.75 through 0.86 share eight newer slots.
For studies using any method besides Stock, open 0.76 through 0.86.

## Mac quick start

**Would you bet now if an ace might come next?** Press **⌘K** and
open **Flop lab → 4-bet pot → Check memory**. Choose **8 · Quick →
Solve all three** and [follow K♣ Q♦ to the river](docs/flop-lab.md).
Check how much the answer changes [as the solver learns](docs/flop-methods.md).
A short run is a first look. Local solves can use up to 8 GiB of
solver arrays. Leave space for the app and macOS.

**What changes when the pot gets bigger?** Open **Turn lab → Open
4-bet pot → Solve both**. With K♣ Q♦, try checking first. Then play the
same hand for a 5 bb pot. [Compare the prices](docs/turn-lab.md),
practice a hand group or pick a different board in **More boards**.
Both streets are solved together. [See the nine methods](docs/turn-methods.md).

**Would you bet top pair?** From Home, choose **Deep preflop → Call and
choose flop**. After the call, the pot is 48.5 bb. Try **Practice flop**
to answer first, or **Solve flop → Compare moves** to see K♣ Q♦ on
Q♠ 8♥ 3♣. Check the same decision on fresh deals, [follow the bet to the
river](docs/after-preflop.md#play-to-the-river) or practice on **Five
new flops**. The earlier decisions stay fixed. Each new study adds
one round of betting and assumes no bets on later cards.
[Why the method changes](docs/board-methods.md).

**Would you call a 4-bet?** Open **Deep preflop** on Home. You have
10 bb in the pot. The first player raised to 24 bb. Choose **Practice
first** to play five hands without seeing the prices. Or choose **Solve
here** to see why [calling with K♣ Q♦](docs/preflop-focus.md) can cost
less than folding. Try **All 169 hands** or **Compare prices**. Use
**Setups → Saved setups** to name the table and reopen it later.
This model deals the board without further bets and takes no rake.

**See why the next card matters.** Choose **Study turn** on Home.
You have K♣ Q♦ on Q♠ 8♥ 3♣ 4♠. How often should you bet 23 bb into
46 bb? **Read guide** compares two answers. With a river bet allowed,
the estimate is 65.81%. When the river must check through, it is 99.88%.
Press **H** to replay the pot. Choose **Follow bets → Practice here**
to try the same decision with five hands. [Follow a hand to the
river](docs/two-streets.md) or [compare the nine methods](docs/two-streets.md#how-the-nine-methods-did).
This lesson keeps the earlier bets and ranges fixed.

**Try a decision in one click.** Choose **Call or fold?** on Home
or press **Command-K** and type `call drill`. The bet is 11.5 bb.
Press **1** to fold or **2** to call. Press **N** for the next question
or **S** for results. Only your first choice counts. [Play all five
hands](docs/call-drill.md), try your own pair or see why a good call can
lose money. Close or poorly supported decisions get no grade.

**Pick up where you stopped.** Press **D** on the question, type a
name and press Return. Open **Saved drills** from Home to continue,
replay the same five hands or draw another set. [Compare your two
attempts](docs/saved-drills.md#compare-first-answers) after answering.

To choose the seat, open **Follow actions** on a solved flop, turn
or river and press **P** to practice the current decision. Choose
**Play it out** after a move to see how that deal ends. See the
[Mac speed comparison](docs/speed.md#practice-a-sampled-decision).

**Would you bet top pair on the turn?** Press **Command-K**, type
`play river` and press Return. On the first deal, press **1** to check
and **2** to call. Press **Return** for the turn. Repeat **1** and **2**,
press **Return** for the river, then **1** to check. Choose **Review my
moves** to see where betting earned more. [Follow the same hand](docs/streets.md)
from the blinds through the payout, or [try a different bet and card](docs/streets.md#follow-a-different-line).
Each decision estimate assumes no more betting after its street.
[Compare six methods](docs/cfr-research.md#which-method-on-the-turn-and-river)
across six decisions or [check a rare call](docs/line-sampling.md)
with a new sample.

**Just want to try the flop?** Press **Command-K**, type `play flop` and
press Return. Check with **1**, then call with **2**. Choose **Why this
result?** to see the best five cards. Choose **Back to deal → Review
my moves** to compare your choices on two fresh samples. Repeat your pair
with **R** or draw another with **N** from the completed hand.
[Try a different flop or six players](docs/after-call.md) or
[compare six training methods](docs/cfr-research.md#which-method-after-the-call).
This exercise freezes preflop play and allows one bet on the flop.
The turn and river run out without further betting.

**Would you raise with king–queen?** Press **Command-K**, type `squeeze`,
press Return and choose **Practice squeeze**. Use **1**, **2** or **3**
to fold, call or raise. Choose **Next hand** to play up to five hands,
then **See results**. Close decisions stay ungraded. Choose **Study this
hand → Compare EV → Explain EV** from a reviewed decision to see what
each move costs. [Try different raise sizes](docs/squeeze.md#try-another-amount)
or [compare six training methods](docs/cfr-research.md#which-method-for-a-squeeze).
This preflop exercise stops betting after the calls. It has no rake
or fourth bet.

**Want to stop now and keep training later?** Choose **Home → Saved
progress → Try one round → Start example** on a first visit. Choose
**Refine live → Save progress**, enter a name and choose **Save on this Mac**.
After restarting, open **Saved progress → Replace Study** and choose
**Refine live → Continue**. [Keep up to eight live studies](docs/local-tools.md#save-live-progress).
The first round is a teaching example. Its 18.75% gap is still far
above the 0.03% target.

**Ready to try a different method?** Choose **Library → Catch a bluff →
Solve settings → Compact solver → PDCFR+ → Start live**. Open **Refine live**
and [save a second study](docs/local-tools.md#keep-the-method-with-the-study).
See [how the nine methods compare](docs/cfr-research.md#can-i-switch-methods-when-i-reopen-a-study)
on a river and a turn.

**Should you raise to 2.5 or 5 big blinds?** Press **Command-K**,
type `preflop raise sizes` and press Return. Choose **2.5 and 5 bb →
Train with sizes → Compare EV**. Try **Whole range**. Switch back
to **KQo**, then choose **Train here → Explain hand → Compare samples**. See why the
[answer for king-queen](docs/raise-sizes.md) can change on fresh cards.
To try your own amounts, return to the pot and choose **Raise sizes**.

**Five people called. Can you check for free?** Choose **Tools → Table →
Limp pots → Train six seats** on a first visit. For an existing study,
choose **Raise sizes → 2.5 bb only → Train with sizes → Five limps**.
Try a check, undo it and raise to 2.5 bb.
See [what the first caller pays](docs/overlimps.md). Undo the raise and
choose **[Train here](docs/retraining.md) → Explain hand**. Why did
the raise rate change? Follow the replies, then choose **See prices →
Test both** to try a different plan at each seat.

**Practice one spot without seeing the answer.** Choose **Tools → Table →
Button & blinds → Big blind → Train all three seats**. Open **All 14 spots →
Practice map → 06**. Pick a move and choose **Compare answer** to see
what it cost or how close the next choice was. **Back to hand** keeps
your place. [Explore the practice map](docs/button-and-blinds.md#practice-one-decision).

**Would you call with pocket eights?** Open **Review → Grade decision →
Compare later play → Choose method → All methods** on the bundled hand.
Select **Run 9 more → Call 9 bb → Check all at 0.001%**. The methods
that reach the tighter goal value a call at about 9 bb, but use it at
different rates. [Compare the ten answers](docs/hand-methods.md).
**Back to prices** returns to the method you started with.

**Practice before seeing the answer.** Open **Review → Practice decision**
on the sample river. Choose **Call 9 bb → Reveal recorded action →
Grade & compare → Check at 0.001%**. See why a
[closer look changes the top move](docs/session-speed.md#check-a-close-choice).
For a longer queue, try [grading up to four decisions at once](docs/session-speed.md).

**Which river decisions cost the most?** In **Review**, choose **Session →
Load sample queue → Grade session**. Choose **Close → Board report → By
high card → Total loss**. Open **Details** for the queen-high river and
choose **Retry graded**. [Replay the fold with pocket eights](docs/board-report.md)
to compare the price of calling with what actually happened.

**Will two methods play the same cards alike?** Press **Command-K**,
type `accuracy lesson` and press **Return**. Predict how far apart
two methods are on a 3 bb bet with pocket queens.
Choose **Check my pick**, then
**Tighten goal → Solve this goal**. Choose **Edit this study** to
investigate [which hands changed and what it cost](docs/three-methods.md).

**Which bet would you keep?** Press **Command-K**, type `sizing lesson`
and press **Return**. Decide between 3 bb, 8 bb and a shove. Choose
**Check my pick**, then allow **All-in raises** and try again. Choose
**Force 3 bb** to see which hands bluff and how often aces call.
[Read the hand and compare all nine methods](docs/three-sizes.md).

**Does a bet give away the river?** Press **Command-K**, type
`river lesson` and press **Return**. The players see the last card
and you see only the bet. Make a guess and choose **Test my guess**.
Choose **Explore suits → Clubs → J♣** to [follow the evidence](docs/river-lesson.md)
from all 48 possible rivers to a single card.

**Would you shove more often with a straight?** Press **Command-K**,
type `all-in lesson` and press **Return**. Choose **Solve both**. The
turn finishes first. Choose **See changes** to explore the hands that
shove more often or less often. [Read the prices and compare methods](docs/all-ins.md)
for these two independent three-way games. Choose **If both call** on
the flop and [try turning a ten](docs/runouts.md) after the bets go in.

**Who bets small most often, a straight, a pair or ace high?** Press
**Command-K**, type `three-way study` and press **Return**. Choose
**All hands**, pick one of the three hands and choose **Solve study**.
Select a hand to compare betting 3 big blinds (bb) with checking.
[Try the river](docs/three-way.md#try-every-hand-on-the-river) with all
1,081 legal hands per seat.

**Who gains when someone folds too often?** After solving **All hands**,
choose **Try a lock → Solve & compare**. This makes Seat 2 fold every
hand 75% of the time when facing the 3 bb bet. Choose **Moves** to see
how often Seat 1 makes that bet before and after. [Try your own
percentage](docs/three-way.md#what-if-seat-2-folds-too-often) or open a
single hand and choose **Lock moves**.

**Explore the answer.** From an individual hand, choose **Summary** to
return to the predictions, then **Summary** again to compare seats.
Choose **Explore hand → Range map → QJs**. Open Q♥ J♥ to see this exact hand.
Choose **Back to map → Back to play → Bet 3 bb → Range map** to see
what changes for the next player.

**Does the same pair still bet when you change its range?** Choose
**All hands → Edit setup** and open **Paint range** for Seat 1.
[Paint top pairs and straights](docs/three-way.md#paint-a-range-and-solve-again)
with three players at the table. Solve again and compare Q♥ J♥.
To try a different board, choose **Pick cards**. Point at a card to
preview how many hands it would leave each player.

**Would you bet a set against two players?** In a fresh **Three-way study**,
leave **Flop** selected. Choose **Solve study → Explore hand → Check →
See hands** to inspect the nines. Choose **Range view → Try a hand** to
play a random hand with the answer hidden.
[Follow the hand](docs/three-way.md#try-one-hand) or open **Saved setups**
to keep your own game. Each solve runs locally.

**Want to play first?** Choose **Home → Browse drills → Five quick hands**.
Pick a move on each hand, then choose **See results**. Switch from
**Big blinds** to **% of pot** and see which decision stands out.
Press **R** to review it, **T** to try it again or **M** to
[retry just the misses](docs/local-tools.md#five-quick-hands) when available.

1. On **Home**, keep **Catch a bluff**. Choose **Start lesson → Price the call**.
   Calling costs 10 big blinds (bb) and makes a 30 bb pot. Choose **1 in 3**.
2. Choose **Try a new bet**. Would you call 20 bb with the same queens?
   Pick **Fold** or **Call 20 bb**. One bluff in three falls short of the
   40% you need now. **Finish lesson** returns home without solving.
3. To solve the original 10 bb bet instead, choose **How to read Study →
   Solve in Study → Replace Study**. This discards unsaved edits and ends
   live training. **Hand mix** calls 49.9% with your queens. Try **Practice**
   and press **1** to fold or **2** to call, then **R** for
   [Answer details](docs/local-tools.md#review-this-answer).

[Take the lesson by keyboard](docs/local-tools.md#take-the-lesson-by-keyboard).
Study’s table and the Practice question expose cards, price and available
moves to Mac accessibility tools. Practice adds feedback after you answer.

**Can you bet half the time and still pick your bluffs?** Press
**Command-K**, type `holdem locks`, press **Return** and open **Remove a bluff**.
Choose **What if? → Overall rate → Solve overall rate → Which hands?**.
Kings bet about twice as often as threes. When you have your own solved
spot, search for `bet half`. [See where the 50% comes from](docs/opening-rate.md)
and what the opponent can still gain.

**Would you bet more kings?** In **Which hands?**, choose **Why mix?**.
See what you give up by bluffing less. **Choose hands** lets you try
your own trade. To [compare two solves](docs/opening-mirror.md), go
back to the rate and choose **Solve Mirror → Compare runs**.

**Will a bluff make them call more?** Press **Command-K**, type
`holdem locks`, press **Return** and open **Bluff with ace-high**.
Choose **What if? → Bet 5 only → Solve with lock → See replies**.
The call rate rises from 61.06% to 62.86%. Open **Call 5** and
pick K♣ T♣. It blocks the bluff and calls less often.
[Try the same study with two rules](docs/locked-suits.md) and
check how much memory it will need before solving.

**Should you call a pot-sized Omaha bet?** Press **Command-K**, type
`omaha locks` and press **Return**. Choose **Solve the call**. Your
opponent bets every set of kings and a quarter of their missed draws.
Only one in five bets is a bluff. [Change the bluff rate](docs/omaha-locks.md)
to 50%, then 75%, and watch the call change from a loss to a gain.

**Why does a solver call more often?** Press **Command-K**, type
`omaha menu` and press **Return**. Choose **Solve game**, press **3**
to bet 100 and pick A♠ Q♦ Q♣ 6♣. Open **Stock · Alternating › →
Compare all 9**. Select **PDCFR+**. The two strategies call 40.14% and
42.75% of the time. How much is the call worth in each?
[Read the two columns](docs/local-tools.md#compare-omaha-training-methods)
or [repeat the ten-game Mac study](docs/omaha-methods.md).

**How many bet sizes do you need?** Press **Command-K**, type
`omaha menu` and press **Return**. Choose **Compare bets → All menus →
Run comparison**. With the cost limit at **0.1%** the app suggests
two bets. Try **3%** to see why one size can be enough. Use
[the worked example](docs/local-tools.md#how-many-omaha-bet-sizes-do-you-need)
to check the values. **All games** shows the 16 menus. See the
[Omaha timings](docs/speed.md#what-changes-in-an-omaha-solve) for
how the Rust trainer reuses work between updates.

**Can a second bet size pay for itself?** Press **Command-K**, type
`omaha menu` and press **Return**. Choose **Solve game**, select the aces
and then select three kings. Which hand uses the bigger bet?
[Try both bets together](docs/local-tools.md#try-two-omaha-bets-together)
and see why a second size earns about 2.08 extra chips in this game.

**When does a pair bet?** From a fresh start, press **Command-K**, type
`omaha groups` and press **Return**. Choose **One pair → Keep group →
Draw filters → Any flush**. These ten hands bet about 52% of the time.
Open **Guide** to see why they account for only 17% of bets. Use **Move EV**
to price a bet with all ten. Then try [Practice group](docs/local-tools.md#study-an-omaha-group).

**How big should you bet?** On a fresh start, press **Command-K**,
type `omaha sizes` and press Return. Choose **Run comparison**.
In this river example offering a pot bet earns about 8.33 chips more
across your range than offering a half-pot bet. Open **How to read this → Why bluff?**
to try both prices. Then [practice that decision](docs/local-tools.md#compare-omaha-opening-bets)
with **Back to bets → Bet 100 → Solve & explore → Practice this decision**.

**Compare a hand.** Press **Command-K**, type `wop` and press Enter.
Choose **Paired river → Run both → Compare hands**. K♦ Q♦ checks 99.70%
with Stock and 98.29% with WOP-CFR. Select **Show KQs** to see what changes
when you hold the same ranks in a different suit.
Then [try two targets for J♠ T♠](docs/local-tools.md#try-a-tighter-target)
on a suited flop.

In **Review → Import hands**, choose [Try an ACR hand](docs/local-tools.md#try-an-acr-hand)
before pasting a file. Can you call with three kings? Press **1** to fold
or **2** to call. Try again after a fee, then change the opponent’s hands.
This lesson keeps your own results separate.

To study a few hands over more than one sitting, choose **Review →
Session → Load sample queue → Save queue**. Give the copy a name. After
restarting, [open the five questions](docs/local-tools.md#resume-a-saved-queue)
and grade them when you're ready. Copies include the full hand list and
are unencrypted on this Mac.

On **Home**, try **Count outs** or **Draw two ways**, then **Start lesson**.
Under **Another hand in Study**, **Open example** and **Practice example**
use a different river.
[New solve](docs/local-tools.md#local-tools) lets you set up a hand.
Use **Continue draft** to return to an unsolved Study.

## Call or fold with a straight?

Press **Command K** and select **Practice Omaha calls**. The first two
hands make the same straight. Press **1** to fold or **2** to call.
Choose **Next question** after the first hand and **Explain hand** after
the second. Look for a set of queens that only one of your hands rules out.

In **Find → Price an Omaha call**, [change the price or the betting hands](docs/omaha-calls.md).
Try `*` on both sides to compare every hand on that board. You can also
[export the chart](docs/omaha-calls.md#export-from-the-app) using the
installed app.

What changes if both players decide when to bet? Choose
**Tools → Omaha → Quick river → All hands**. [Follow the same straight](docs/omaha-river.md)
through a pot-sized bet, then compare seven methods on your Mac.

To keep your own betting sizes and ranges, press **Command K**, type
`Omaha setups` and press **Return**. Choose **Back to editor → Wide
river → My setups**. [Save the river and try a different bet](docs/local-tools.md#save-an-omaha-setup)
after reopening the app. The saved settings include both ranges in plain
text on this Mac.

## Keep a river hand

1. On your first visit to **Home**, choose **Open example**. In **Study**, select
   the exact suits you want and choose **Keep hand**.
2. Name the drill. Use **Back to Study** to add more hands, or choose
   **Save on this Mac → Start**. Pick a move to see its value.
3. After quitting and reopening WSolver, choose **Find → Personal drills →
   Resume**. You’ll return to the question or its feedback.
   [See what the drill saves](docs/local-tools.md#personal-drills).

Ordinary **Practice → History** stays in memory by default. Choose
[Save on Mac or Save details](docs/local-tools.md#save-practice-history)
to keep up to 200 answers. Details let you [retry eligible river mistakes](docs/local-tools.md#retry-saved).
Range scores stay in memory.

## Play five hands before looking at the chart

Press **Command-K** and type `cash practice`. Open **Practice cash
decisions**. Choose **Big blind faces a bet**, then **Start 5 deals**.
Play with **1** or **2**. Press **N** after an answer. At the end, retry
the most expensive choice by number. **Study hand** previews your
cards beside the whole range. **Replace Study** overwrites unsaved edits.

Try [Rotate flops](docs/local-tools.md#practice-cash-decisions) to see
each matching board before it repeats. **By reach** follows how often
the decision occurs on each board.

## Face a flop bet

Open **Ready cash** on **Home** or in **Library**. Choose **20 bb · Heads-up**
for 12 examples or **100 bb · Six-handed** for
[six deeper flops](docs/local-tools.md#six-handed-starts).

1. Choose **20 bb · Heads-up → Raised pot →
   [Practice facing a bet](docs/local-tools.md#practice-facing-a-bet)**.
   You’re on the button. Call 2.5 bb into 7.5 bb or fold?
2. Press **1** to fold or **2** to call. Choose **Next flop**. After four
   choices, select **See recap → Study this answer** beside any hand.
   Compare your first move with the other move. **Back to recap** or
   **Esc** returns to that row. Your Study stays intact.
3. Choose **Back to Ready cash → Limped pot → After the turn →
   [Compare two river hands](docs/local-tools.md#compare-two-river-hands)**.
   Answer both before checking how one suit changes the call.

To [compare the same decision across flops](docs/cash-reports.md), press
**Command-K → Compare cash flops**. See how the button's call rate changes
when each board counts equally. Filter by cards, open a row in Study
or use **Copy table** for a spreadsheet.

Want to choose the cards? [Study another flop](docs/local-tools.md#study-another-flop)
works at 20 and 100 bb. Pick a preflop line and three cards or
[deal a board that matches your filters](docs/cash-reports.md#deal-a-matching-flop).
Open a saved result or start an editable draft. Use **Check memory** to
see what the solve will need. **Solve spot** starts training.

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

## After three folds

In **Tools → Table → [Defend BB](docs/local-tools.md#defend-the-big-blind)**,
three players fold, the button opens to 2.5 big blinds and the small
blind folds. Choose **Try a hand** to practice the last decision. Press
**1** to fold or **2** to call. Compare both prices after you choose.
**Shared suits** learns one strategy for each starting hand. Compare
the group (**G**) with your exact cards (**E**) or explore the other
suits (**S**). This exercise allows one raise and runs out the board
after a call.

Choose **Back to lesson → [Check strategy](docs/local-tools.md#check-a-six-seat-strategy)**.
Try a different plan at each seat on the same test deals. Select
**Compare hands** and change who entered the pot. The grid shows
how often each hand plays. The results show what the new plan earned
over all hands at that seat.

Open **Tools → Table → [Limp pots](docs/overlimps.md) → Train six seats**.
After five calls, checking costs nothing. Raising to 2.5 bb costs
another 1.5 bb. Try either move, then choose **Undo move**.
Use **All 169 hands** to browse the range, **Compare EV** for fresh
estimates and **Compare CFR** to test six methods on the same deals.
Try **[Train here](docs/retraining.md)** with king-queen offsuit. Choose
**Test both** to see which players could profit by changing their plans.
This lesson has one raise size, no rake and no postflop bets.

Open **Tools → Table → [Button & blinds](docs/button-and-blinds.md)**.
Choose **Big blind → Train all three seats**. You have ace-king facing
a 2.5 bb open. You already posted 1 bb. Choose
**[Call 1.5 bb](docs/button-and-blinds.md#follow-ace-king-to-the-flop)**.
On A♥ 7♦ 2♣, compare checking with betting 2.75 bb. Even though the
model bets 86.4% of the time, the two moves differ by just 0.0022 bb.
Try **Change cards** to see how your hand changes the prices.

Return to the chart. Choose **Try 6 hands** to visit all three seats,
or **All 14 spots → [Practice map](docs/button-and-blinds.md#practice-one-decision)**
to focus on one decision. **Compare answer** shows how a different
move would have changed your estimated net in each training run.

**Check strategy** measures how much each seat gained by changing strategy
against the other two on fresh deals.

## Try another decision

- [Import a tournament list](docs/local-tools.md#import-a-tournament-list).
  Press **Command-K**, type `paste payouts`, then press **Return**.
  Try **Prize example** or **Read image…** with the sample
  [prizes](examples/tournament-prizes.png) and
  [stacks](examples/tournament-stacks.png). Check the numbers and the effect
  on your average prize before applying either list.
- [Test an extra size](docs/local-tools.md#test-an-extra-size) in Solver lab.
  Is a new 13 bb bet worth more than a 12 bb bet if you can still bet 6?
- [Compare blockers](docs/local-tools.md#compare-blockers) on a saved river.
  Why does changing a diamond to a heart affect how often the other player bets?

- In **Tools → Tournament ICM → [Preflop call](docs/local-tools.md#price-a-preflop-call)**,
  choose **Try 50% wins**. Why does moving chips between other players change the call?
- In **Tools → Three-way → [Train turn](docs/local-tools.md#train-a-three-way-turn)**,
  follow a short call and see which pot your aces can win.
- In **Tools → Table → [Folded cards](docs/local-tools.md#folded-cards)**,
  see why the same queens can call one bet and fold to the other.
- In **Study → Advanced sizes**, [save a betting plan](docs/local-tools.md#save-a-betting-plan)
  and preview what a raise costs on a different stack.
- In **Study → What if?**, [play against a player who never bluffs](docs/local-tools.md#play-against-these-rules).
  Compare the result of one deal with the average value of your choice.
- In **Tools → Table → [Blinds to flop](docs/local-tools.md#blinds-to-flop)**,
  see how a bet and call change the odds of the next card. Try the
  [Rare flop challenge](docs/local-tools.md#rare-flop-challenge) with pocket nines.
- In **Tools → Preflop → [Heads-up charts](docs/local-tools.md#read-a-heads-up-chart)**,
  [practice facing a shove](docs/local-tools.md#practice-a-preflop-decision)
  or choose **12 bb → Limp → Check**. [Study a flop](docs/local-tools.md#study-a-flop-from-a-chart)
  opens a separate game with both players’ weighted ranges.
- In **Tools → Omaha → Explore streets**, try [Ace blockers](docs/local-tools.md#compare-omaha-river-calls)
  to see how one suit changes a call. Or start [From blinds](docs/local-tools.md#play-omaha-from-the-blinds)
  and play a 12-chip pot to the river.
- [Open a supported ACR cash export](docs/local-tools.md#open-an-acr-export)
  or try [acr.txt](examples/acr.txt). Check a short call and see where
  the unmatched chips went.
- Drop [river.ohh](examples/river.ohh) into **Review**.
  [Grade the river raise](docs/local-tools.md#grade-an-open-hand-history) with aces.
  Why did a winning hand show an estimated loss?
- In a live **Compact solver** run, [Save progress](docs/local-tools.md#save-live-progress)
  keeps up to eight studies across all nine methods on this Mac. Compatible
  updates can reopen them.
- In [Inspect live strategy](docs/local-tools.md#inspect-a-live-strategy),
  use [Line report](docs/local-tools.md#line-report) to compare a few cards
  or the full grid, or [price two rivers](docs/local-tools.md#compare-two-live-rivers).
- For a large **Stock** flop, [check the memory estimate](docs/local-tools.md#review-a-wide-flop)
  before approving a one-time solve on Mac.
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
- Which river bets can you drop? In **Tools → Solver lab → Edit lines**,
  [try fewer sizes](docs/local-tools.md#try-fewer-sizes-here) with a limit on EV loss.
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
- In **Library → Flop reports**, [practice a flop line](docs/local-tools.md#practice-a-flop-line)
  or [compare two saved reports](docs/local-tools.md#compare-two-saved-flop-reports).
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
[compare the nine Study methods](docs/local-tools.md#compare-all-nine).

Open [Find](docs/local-tools.md#find-a-task) with **Command-K**.
Type `CFR` and choose **Compare CFR methods**.
In **River bluff**, set **Max rounds** to `1500` and choose **Run all 9**.
Four methods reach the target. Pick two rows to see the gap curves and
opening strategies. **All 9 methods → Copy table** exports all nine results.

Compact starts with Stock. For the latest engine timings see
[one pass for river folds and calls](docs/speed.md#one-pass-for-river-folds-and-calls).
See [how Stock and DCFR+ compared on Ready cash](docs/cash-methods.md)
or read the [SAP study](docs/sap-study.md) and [download its data](https://github.com/wth-lg/WSolver/releases/download/v0.20.0/WSolver-SAP-study.zip).

## Build from source

Use Rust 1.95 or later and the macOS command line tools.

```sh
export PATH="$HOME/.cargo/bin:$PATH"
scripts/bundle-mac.sh
open target/WSolver.app
```

The script builds and verifies `target/WSolver.app` (0.86.0, build 90).
See [Terminal commands and solver limits](docs/local-tools.md#solve-your-own-spot),
[`solve-compact` strategy reports](docs/compare-cfr.md#solve-one-method-and-inspect-queens)
and [Rust examples](docs/local-tools.md#rust-examples).
