# Local tools

On **Home**, pick a card lesson under **Guided lessons**, then choose
**Start lesson**. Try **Catch a bluff** to
[price a call with queens](../README.md#mac-quick-start).
In **Count outs**, choose **4 outs**. Any six wins on the river.
**Draw two ways** asks how many turn cards make a straight or flush.

- Press **⌘K** and open **Flop lab**. [Follow a hand](flop-lab.md)
  from the flop to the river. Choose **Single raise** for every turn,
  or **4-bet pot** for a two-turn exercise. Check the memory estimate
  after a change. Under **Resources**, use a suggested limit or choose
  up to 8 GiB on this Mac. Compare [nine update rules](flop-methods.md)
  and check the gap before acting on a small price difference.
- Choose **Turn lab** on Home or press **⌘K** and search for it.
  **Open small pot** and **Open 4-bet pot** give you the same top pair.
  [Try both](turn-lab.md) or use **More boards → Edit cards**. Open the
  [method guide](turn-methods.md) to see how often each rule reached its
  target. Use **Saved turns** for setups you kept on this Mac.
- Open **Deep preflop** on Home. **Practice first** (**P**) gives you
  [five choices before the answer](preflop-focus.md#play-before-seeing-the-prices).
  **Solve here** (**S**) estimates a reply for the player to act. Compare
  all moves (**D**), open the range (**G**) or inspect earlier choices
  (**I**, then **H**). **Table setup** (**T**) changes the seats, stacks,
  ante and legal raises. **Solve options** (**O**) controls the training
  budget, workers and methods. [Keep up to 24 tables](preflop-focus.md#change-the-game-or-save-a-setup)
  locally. This cash study uses two to nine players, no rake and a board
  dealt without further bets.
- From that table, choose **Call and choose flop** (**F**) to start
  [a separate board study](after-preflop.md). **Practice flop** hides
  the answer. **Solve flop** shows both prices. Open **Compare moves**
  (**C**), **Browse hands** (**G**), **Strategy check** (**I**) or
  **Review line** (**H**). **Five new flops** (**J**) changes the board
  between questions. See [which method Auto uses](board-methods.md)
  and [how to reopen a board](after-preflop.md#make-it-your-own).
- Open **Study turn** on Home to [train the turn and river
  together](two-streets.md). Use **Read guide → Compare hands**
  to find the hands behind a change in betting. Choose **Follow
  bets**, check twice and open **River report**. Compare the
  whole range with **This hand**. Return to an action and press
  **P** to practise that spot. The starting example uses one
  half-pot bet per street, with no raises or rake. Earlier
  six-seat strategies stay fixed. [Reproduce the comparison
  in Rust](two-streets.md#repeat-all-runs).
- On Home, [try five hands](call-drill.md) with **Call or fold?**.
  Press **H** for history, **E** for the estimates after you play
  and **S** for first choices. In **Follow actions**, press **P**
  to try the current seat. Use **Choose pair** to play your own
  cards outside the scored set. **Play it out** follows one deal.
- Press **D** on the question to [keep the drill](saved-drills.md).
  On Home, open **Saved drills**. Choose **Continue** to finish what
  you started or **Replay set** to compare your first answers on
  the same deals. **New hands** keeps the bet and deals another set.
  The saved list holds 24 named drills in its own file.
- Open **Command-K → Play to river**. [Play one hand](streets.md)
  from the flop to the river. Open **Action history** to trace the
  bets, then **Review my moves** to price each decision. Use
  **Follow actions → Inspect range** from a solved flop to
  [check a rare decision](line-sampling.md).
- Open **Command-K → Play a flop**. [Try a check and a call](after-call.md)
  from the big blind, inspect the best five and review each move.
  To keep your own preflop actions, choose **Study this flop** after
  the final call or check in **Limp pots** or **3-bet pots**.
- [Compare one hand across methods](#compare-one-hand-across-methods) in Solver lab.
  [Try a tighter target](#try-a-tighter-target) to see why a single hand can change.
- In **Ready cash**, [compare saved flops](cash-reports.md),
  [practice facing a bet](#practice-facing-a-bet),
  [compare two river hands](#compare-two-river-hands), [study another flop](#study-another-flop)
  or open [18 solved examples](#ready-cash).
- To play the exact river hand again, choose **Study → Keep hand**.
  Return through [Find → Personal drills](#personal-drills).
- Try [two Omaha calls with the same straight](omaha-calls.md) from
  **Find → Practice Omaha calls**. Enter your own bet and weighted hands
  in **Equity → Omaha 4 → Price a call**.
- On a fresh launch, **Another hand in Study** offers **Open example**
  and **Practice example** for a different river. Once you open it,
  **Current Study** offers **Resume Study** and **Practice this Study**.
- **New solve** opens a draft. Pick a street, pot and stack. **Cancel**
  leaves Study alone. **Edit in Study** replaces the current spot and any
  unsaved edits. Return via **Home → Continue draft** to
  [set the board, ranges and sizes](#set-up-a-different-spot) and **Solve spot**.
- **Guides & spots → Saved spots** lists [setups](#save-a-decision-facing-a-raise).
  Opening one starts a fresh solve under ordinary limits. To reuse just
  the sizes, [save a betting plan](#save-a-betting-plan). **Saved solutions** lets you
  [reopen a result](#reopen-a-saved-solution) without solving.
- **Browse drills → [Five quick hands](#five-quick-hands)** starts a set.
  **Practice a decision → Drill** lets you
  [start a set](#practice-a-decision). For a favorite, choose **Pin for practice**
  in **Saved solutions**. Look for [Practice 5 questions](#drill-a-saved-decision)
  under **Pinned on this Mac**.

You can also [run the bundled commands in Terminal](#replay-a-history-and-review-a-choice)
or [build the Rust examples](#rust-examples) from source.

Under **Deck this session**, **Classic** uses red hearts and diamonds
and black clubs and spades. Choose **Four colors** for blue diamonds and
green clubs. Each launch starts in Classic.

[Heads-up charts](#read-a-heads-up-chart) · [Omaha preflop](#face-an-omaha-shove) ·
[Open Hand History](#grade-an-open-hand-history) · [Combine histories](#combine-hand-histories) ·
[Review ranges](#reuse-review-ranges) ·
[Blocker demo](#compare-two-rivers) · [Simplify sizes](#simplify-sizes) · [KO example](#call-with-ace-king) ·
[Try Omaha](#try-omaha) · [Omaha setups](#save-an-omaha-setup) · [Save Practice history](#save-practice-history)

## Take the lesson by keyboard

On **Home**, keep **Catch a bluff**. You hold `Qd Qc` on `Kc Td 7h 4s 2c`.
Home keeps the opponent’s cards face down. In the lesson they could
have three kings or be bluffing.

1. On a fresh launch, **Start lesson** has focus. If Home highlights
   another task, Tab to **Start lesson**. Press **Return**, then **Return** again
   on **Price the call**. The opponent bets 10 bb into 10 bb.
2. A call costs 10 bb and makes a 30 bb pot. From **1 in 4**, press
   **Tab** once and **Space** to choose **1 in 3**. Read the feedback.
3. Press **Return** on **Try a new bet**. Choose **Fold** or **Call 20 bb**.
   With one bluff per two bets for value, you win a third of the time.
   You need 20 ÷ 50 = 40%. Calling loses 3.33 bb on average. Press
   **Return** on **Finish lesson** to leave without solving.
4. To continue from the answer, Tab to **How to read Study** and press
   **Return**, then **Return** on **Solve in Study**. Focus starts on
   **Cancel**. Tab to **Replace Study** and press **Return** to solve
   the original 10 bb bet. This discards unsaved edits and ends live training.
5. Once Study opens, Tab to **Practice** and press **Return**. Choose
   **1** for Fold or **2** for Call 10. Press **R** for **Answer details**.
   **Esc** returns focus to **Review this answer**. Tab to **Next hand**
   and press **Space**, or Tab to **Study** and press **Return**.

A light ring marks keyboard focus. A mint bar marks the open tab, tool
or Omaha mode. The lesson, Study table and Practice question give Mac
accessibility tools the visible cards, action and price. Practice leaves
the setup out of keyboard navigation and accessibility labels. The answer
adds your choice, grade and EV loss.

## Find a task

Click **Find** at the right end of the header on any tab. Type
`solver lab` and choose **Solver lab**.
Or press **Command-K** outside text fields and dialogs, type the same words
and press **Enter**. The up and down arrows move between results. **Esc**
closes Find. It searches built-in tasks on this Mac.
Type `board report` to [review decisions on similar boards](board-report.md)
using the hands currently open in Review.

## Ready cash

Choose **Ready cash** on **Home** or in **Library**. Pick one of 12 studies
under **20 bb · Heads-up** or six flops under
[100 bb · Six-handed](#six-handed-starts). Both groups use blinds of
0.5 and 1 big blind (bb), with no ante or rake.

Choose **Practice a line** to [play before seeing the chart](#practice-cash-decisions).
Choose **Compare flops** for a [side-by-side strategy report](cash-reports.md)
at either depth. Compare the same decision by reach or give each flop
equal weight. Filter the examples, copy the table, or open the exact
decision in Study. Press **Command-K → Compare cash flops** to resume
after opening a row.

### Heads-up starts

Choose **20 bb · Heads-up**. Each player starts with 20 bb.
The button posts the small blind and acts last after the flop.

1. Choose **Raised pot → Ace high**. The button raised to 2.5 bb and
   the big blind called. On `As 7d 2c` the pot holds 5 bb and each player
   has 17.5 bb left. The big blind acts first.
2. **Cancel** leaves your work alone. **Open in Study** replaces the
   current Study, including unsaved edits, with the stored result.
   Wait for pending work to finish. If a live strategy is open, return
   to Study and choose **Refine live → End live** first.
3. Choose **Practice this decision → Drill → This decision → 5 → Start drill**.
   Press **1** to check or **2** to bet 2.5 bb. Compare your move’s
   expected value (EV) with the best EV for the hand you drew. Choose
   **Next question** for another draw, then **See results** after five.

Try **Limped pot** to see what happens when the button calls and the
big blind checks. The pot starts at 2 bb. Each pot has four flops
(**Ace high**, **Connected**, **All clubs**, **Paired**). Two more
examples follow the ace-high flop. **After the flop** opens the `4h`
turn. **After the turn** opens the `Qh` river in the raised pot or
`Qd` in the limped pot. Read **How you got here** for the actions.
Both players can bet half pot on the flop and turn and 75% on the
river, capped by the stack. On the raised-pot river the only bet
is all-in for 10 bb. There are no raises. To try a different river,
see [when to use Native](#when-compact-cannot-preserve-the-hand-weights).

The [preflop chart](#read-a-heads-up-chart) assumes no later bets.
Each example starts a separate game with hand weights based on the
earlier actions and cards. The stored EV counts net bb from that
game’s start if you choose the move and then both players follow
the strategy. For **Raised pot → Ace high**, 120 rounds of training
gave a [gap](#choose-a-hand-and-read-the-gap) of 0.0851% of the 5 bb
starting pot. All 12 met the 0.1% goal for their own game.

See [Stock and DCFR+ on Ready cash](cash-methods.md) for measurements
from fresh solves on these boards.

### Six-handed starts

Choose **100 bb · Six-handed**. Six players start with 100 bb each.
Everyone before the button (BTN) folds. BTN opens to 2.5 bb. Only one
blind and the button see the flop. The blind acts first.

| Choose | What happens next | Pot | Each has left |
| --- | --- | ---: | ---: |
| **BB vs BTN** | The small blind folds, leaving 0.5 bb. The big blind adds 1.5 bb to call. | 5.5 bb | 97.5 bb |
| **SB vs BTN** | The small blind raises to 9 bb. The big blind folds, leaving 1 bb. BTN calls 6.5 bb. | 19 bb | 91 bb |

Try **BB vs BTN → Ace high → Open in Study**. This replaces Study and any
unsaved edits. Choose **Practice this decision** to play as the big blind,
or choose **Bet 2.75 bb → Practice this decision** to face the bet as BTN.
Try **Connected** or **Paired** on either line.

The ranges use assumed hand weights. The model removes incompatible cards
without inferring preflop play or folded hands. Each game allows half-pot
bets on the flop and turn and 75% on the river, with no raises. Bets at
95% of the stack or more go all-in. Later play affects EV. The saved decisions
cover only the flop. All six met the 0.1% starting-pot gap target.

### Practice cash decisions

Press **Command-K**, type `cash practice` and open **Practice cash
decisions**. Or choose **Ready cash → Practice a line**. You can practice
the blind’s first move, the button’s reply to a check or either player's
response to a bet. The top row tells you who acts. No solve starts.

1. In the 20 bb raised pot choose **Big blind faces a bet**. You checked
   and the button bet 2.5 bb. There’s 7.5 bb in the pot. A call makes it
   10 bb. The modeled turn and river still affect what the call is worth.
2. Choose **Filter flops → One pair → Apply filters**. Look for `9s 9d 4c`
   and **1,176 board–hand pairs**. Each pair here is a legal holding on a
   particular board. Both players’ cards and their earlier decisions
   affect how often you see each hand.
3. Choose **Start 5 deals**. Press **1** to fold or **2** to call. A
   choice reveals both expected values (EVs) in big blinds and how often
   the solver takes each action with your cards. When you play a free
   decision, **1** checks and **2** bets. **N** advances after an answer.
4. Try **Study hand** or press **S** after answering. Compare the **Whole
   range** with **Your exact hand**. On the paired board the full big
   blind range calls **36.85%** of the time. Your two cards may call much
   more or less often. **Back to answer** keeps your Study intact.
   **Replace Study** discards unsaved changes and opens those exact suits.
   Choose **Library → Ready cash** to return to your answer.
5. Choose **See results** after deal five. The cost of a choice is the
   best measured action EV minus your chosen action EV. The total adds
   the first five costs before rounding. Look for the largest cost.
   Press its number or choose **Retry** to play the same cards again.
   **Esc** returns to results. Changing an answer leaves your first
   score intact. **New set** draws five more hands. **Finish** exits.
   During a set choose **Back to setup** to stop early.

Try **100 bb · Six-handed → SB vs BTN → Practice a line → Small blind
acts first**. There are **249 board–hand pairs** across three saved flops.
You can check or bet 9.5 bb into 19 bb. Only two players remain, and
the starting ranges in this game are assumptions.

#### How often should a flop appear?

**By reach** is the default. A board’s weight depends on its chance
of being dealt and how often the selected action sequence occurs there.
On **Button faces a bet** in the 20 bb raised pot, `Jh Th 8c` accounts
for [88.60% of the bets](cash-reports.md#start-with-four-flops).
Seeing it several times in a row is normal. The four saved flops
cover just **0.01812%** of flop deals in that game.

**Rotate flops** shuffles the eligible flops once per set. It cycles
through that order until you've played five deals. With four flops, the
first appears again on deal five. The cards in your hand are still drawn
from the player's conditional range on each flop. They can repeat. The
feedback shows how many deals in the set use this board and how often
this hand occurs on it. Use rotation for variety. Its scores reflect
the chosen rotation. With only one matching board there’s no rotation
control. With no saved matches, clear or change your filters.

From [Compare cash flops](cash-reports.md), **Practice line** keeps the
chosen decision and filters. It always deals by reach, even when the
report displays equal averages. To change how boards are dealt,
choose **Practice a line** in the gallery. You can switch between that
setup and the report with the current selection. Opening **Ready cash**
directly in Find clears it.

These sets stay in memory and do not add to Practice history. Only the
saved flops take part. The target gap applies to the game as a whole.
Rare decisions can have uncertain values. A small EV difference between
two moves can be difficult to distinguish from solver error.

### Practice facing a bet

1. On **Home** or in **Library**, choose **Ready cash → Raised pot →
   Practice facing a bet**. You raised to 2.5 bb on the button. The big
   blind called and now bets half the pot. Calling adds 2.5 bb to 7.5 bb.
2. Press **1** to fold or **2** to call. The call EV already includes
   the 2.5 bb. Folding earns zero from this decision. **Next flop** deals
   another board. In **Limped pot**, you face 1 bb into 3 bb instead.
3. Choose **See recap → Study this answer** beside any of the four
   hands. Check your first move, its EV loss and what each move earns
   on average. **Back to recap** or **Esc** returns to that row.

**Hand mix** shows how often the saved strategy folds or calls with
your exact cards. Compare it with your starting-hand class (same ranks
and suitedness) and **Full range** (all button hands facing this bet).
Both groups weight hands by how often they get here, accounting for the
big blind’s possible cards and bets. A split mix can still have unequal
EVs. **Close decision** means the two EVs differ by at most 0.01 bb.

Each flop appears once in shuffled order, even if the bet is rare.
On each board the draw uses those same hand weights. The recap averages
the four first losses equally. You can retry hands that cost more than
0.01 bb without changing that average. **Back to Ready cash** ends the
set. Study and Practice history stay intact.

### Compare two river hands

Choose **Ready cash → Limped pot → After the turn → Compare two river hands**.
On `As 7d 2c 4h Qd`, the big blind bets 3 bb. You’re on the button.
Choose **Fold** (1) or **Call 3 bb** (2) for each hand. The comparison
appears after both answers.

Both players checked the flop. You called a 1 bb turn bet, bringing
the 2 bb pot to 4 bb. The river bet makes 7 bb. Calling adds 3 bb, so
you need 3 ÷ 10 = **30%** of the final pot to break even without rake.

Both hands make the same pair of fours. The big blind can’t hold your
nine. Changing its suit changes which bets remain possible. Count each
compatible hand according to how often it reaches the river and bets.
With the nine of hearts you beat a larger share of those bets. Ties
count half.

| Button hand | Showdown share | Call minus Fold | Higher EV |
| --- | ---: | ---: | --- |
| 9♦ 4♠ | 29.14% | −0.086 bb | Fold |
| 9♥ 4♠ | 30.77% | +0.077 bb | Call |

**Call minus Fold** is your share of 10 bb less the 3 bb call. These
estimates use this saved river strategy. Its gap measures the whole
game and can hide larger errors on individual hands. **Try again**
leaves your score and Study alone.

### Study another flop

1. On **Home** or in **Library**, choose **Ready cash → Study another flop**.
   Pick one of five preflop lines and type three cards or use **Pick cards**.
   Try the default `Qc 8h 3s`. The button limps, the big blind raises to
   2.5 bb and the button calls. The big blind acts first with 5 bb in the
   pot and 17.5 bb behind each.
2. **Before the flop** gives the chart’s chance of that betting line
   across all starting deals (9.070175%). **Given this flop** asks how
   often the same actions occur among deals compatible with those three
   cards (9.202764%). The board rules out some hands.
   The chart weights the others by how often they take those actions.
3. Choose **Open draft**. **Keep Study** cancels the replacement.
   **Replace Study** clears unsaved Study edits and opens the new setup.
   The 20 bb chart assumes everyone checks down after preflop. The new
   game allows one half-pot bet on the flop and turn and one 75% bet on
   the river, up to all-in, with no raises. Choose **Solve spot** when ready.

For a stored result, choose **Button raises to 2.5 · BB calls** and type
`As 7d 2c`. Choose **Open ready result → Replace Study** to skip solving.
The preflop actions and flop cards in order must match a built-in example.
The default line also makes a 5 bb pot but leads to different hand weights.

For **100 bb · Six-handed**, choose **BB vs BTN** or **SB vs BTN**,
then **Study another flop**. The button opens to 2.5 bb. Two players
reach the flop. The folded blind’s chips stay in the pot.

| Line | Each player put in | Folded blind | Starting pot | Left each |
| --- | ---: | ---: | ---: | ---: |
| Big blind calls | 2.5 bb | 0.5 bb | 5.5 bb | 97.5 bb |
| Small blind raises to 9 bb and the button calls | 9 bb | 1 bb | 19 bb | 91 bb |

The two players start with [assumed ranges](#six-handed-starts).
WSolver recovers the weights before card removal from the three saved
boards for that line. Your flop removes conflicting hands. There is
no estimate of how often the preflop actions happen. Try `Qc 8h 3s`
on **SB vs BTN**. You should see 85 SB hands, 105 button hands and
7,573 legal hand pairs. The preview estimates 126.3 of 1024 MiB.

If you type `2c 7d As` on a line with a saved `As 7d 2c`, **Use saved order**
switches the preview to that game. **Open draft** keeps the order you
typed if you skip the switch. Changing a suit changes the board.

In a draft, **Ready to solve** shows the cards, starting pot, effective
stack, target gap, method and thread count. **Check memory** opens the
estimate for your current settings. It leaves training off and keeps the
memory limit. **Cancel** returns with your entries intact. Start with
**Solve spot** when ready. To open the answer at a particular decision,
[choose that decision before picking cards](cash-reports.md#deal-a-matching-flop).

## Choose a cash matchup

In **Library → Matchups**, pick a button open, a small-blind three-bet
or a blind-versus-blind limp. These 40 bb cash examples use editable
starting ranges and no rake. The solver starts on the flop. It takes
the preflop actions and ranges as given.

1. Choose **Blind vs blind → Paired → Big blind after a check**.
   The small blind adds 0.5 bb to match the big blind. Each player
   has put in 1 bb, leaving 39 bb behind and 2 bb in the pot.
2. Choose **Solve in Study**. On `9s 9d 4c`, the small blind has checked.
   As the big blind, you can check or bet 1 bb, half the pot.
3. Wait for **Target met**, then try the [Range exercise](#practice-a-whole-range).

## Switch between Table and Grid

Guided lessons open in **Table**. In **Catch a bluff**, **Pot now** shows
20 bb. You have 30 bb behind. Matching the bet costs 10 bb, so **After a
call** shows 30 bb. You break even with 33.3% of that pot, counting your
share of splits. **Line reach** is the share of deals that follow the actions
from the start of the street. **Whole range at this decision** weights
each move by how often the acting player gets here with each hand.

When betting can continue, the price alone won’t tell you whether to call.
Try **Library → Play a draw → Table → Bet 7.92 bb**. Calling makes a
27.84 bb pot, but either player could still bet on the river.

Use **Next** or **Previous** (**Prev** in a narrow window) to see
another live hand. The action values change with your cards.

In a narrow Study window the solved hand gets the full width.
Choose **Show setup** to see the board, ranges and sizes.
**Hide setup** gives the space back without changing your hand or line.

Choose **Grid** to browse the whole range. Switch back to **Table** to
follow the selected hand on the same line without solving again.
Ordinary solves and reopened solutions start in **Grid**.

### Choose a hand and read the gap

After **Replace Study** in the [queens lesson](#take-the-lesson-by-keyboard),
you’re in position facing **OOP Bet 10**.

1. Click **Target met** or Tab to **Solve details** and press **Return**.
   Native shows a gap of **0.029568%** of the starting pot against a
   **0.03%** target. The gap averages what each player could gain by
   switching to a best response against the other’s strategy across the
   game. Even a small gap can hide errors on one hand. **Esc** returns
   focus to the status.
2. In **Table** or **Grid**, open **Choose hand…**. Type `QQ` and press
   **Return** to browse the pairs of queens. Press **↓** once for the queen
   of hearts and queen of clubs, then **Return** to select them. While
   browsing, **←** returns to classes and **Esc** cancels.
3. **Deal share** is **16.67%**. Those suits make up one of six equally
   likely hands here after the bet and card removal. **Call 10** has
   **49.9%** frequency. That’s how often the model calls with those cards.
   The 33.3% break-even price still applies.

For a spot where suits matter, start on **Home → Open example** on a
fresh launch. Open **Choose hand…**, enter `K5s`, press **Return** and
select the king and five of spades. Compare **Check** across the whole
range (60.8%), **Class mix** for all suited king-fives (29.5%) and
**Hand mix** for those two spades (33.5%).

## Walk the betting tree

1. Open **Study** on a fresh launch. The default river is `Qs 9h 4d 2c 7s`
   with 12 bb in the pot. To restore it, choose **Show setup** if needed,
   then **Example**.
2. Choose **Tree → Check → Bet 6 bb**. Read **Reach** on the right.
   About **29.37%** of legal deals follow this line from the river start
   under the solved strategies. The pot now holds 18 bb.
3. **Call 6 bb** shows **49.38%**. That’s how often the first player calls
   *once here*, across hands that reached this point. Use **Open in Study**
   to inspect one hand’s mix. **Close** leaves the current decision alone.

### Copy ranges

In **Tree**, select the same branch and choose **Copy ranges** or press
**R**. Preview both seats. **Copy OOP** puts the out-of-position range on
the system clipboard. Paste it somewhere private before **Copy IP**
replaces it with the in-position range. Escape returns to the branch.

The text preserves exact suits. Each hand’s starting weight is multiplied
by the frequencies of **that player’s** earlier actions with it. In this run,
`2h2d` started at 1 and checked about 2.67% of the time. Its entry was
`2h2d:0.026652861`. IP’s bet frequency affects only IP’s weights.
The board removes conflicting hands. A positive weight stays in the
copy even when all opposing hands block it and its
[deal share](#compare-ranges) is zero.

Paste each list into its matching [setup field](#set-up-a-different-spot)
on the same board. A new solve starts a new game. The copy carries no pot,
action history or locks. Weights round to Study’s `f32` precision. Copying
requires a reached decision and **Target met**. It stops if either list
exceeds 32 KiB or a positive hand or legal pair would round to zero.
Compact may reject very uneven weights.

## Compare hand groups

Under **Library → Guided spots**, **Essentials** includes **Catch a bluff**,
**Play a draw** and **Push or check**. **River pressure** and
**Draws & blockers** add four lessons each.

1. Choose **Draws & blockers → Draw two ways**. On `Th 9h 3c`, queen-jack
   faces a 12 bb shove. Below the cards, the expected value (EV)
   of **Call 12** with `QhJh` is about **+3.164 bb**. A heart can
   complete a flush.
2. Choose **Hand groups → Draws → Both draws**. The hearts make up 50%
   of deals here. Choose **Straight draw** to see both hands (100%).
   Draw groups overlap. Deal shares account for earlier actions and
   cards removed from the deck.
3. Press the right arrow to select `QsJs`, then choose **Show in Study**.
   Calling now has EV near **−2.691 bb**. Both hands can make a straight.
   Only the hearts can make a flush.

Group EV weights each hand’s average payoff by its deal share. The model
almost always folds the spades, so their mix is worth about zero.
The **EV (bb)** column shows each action’s value from the street start.

### Compare hands

Open **Library → Draws & blockers → Draw two ways → Explain hand →
Compare hands**. Both hands need 33.333% of the pot to call the all-in.
`QhJh` has **42.121%** equity and `QsJs` has **25.859%**. Compare those
figures with the **Call 12** row to see how often each hand calls and
what it earns on average. Equity counts half of each tie and assumes
no more betting. When bets remain, use action EV to compare choices.

### Preview a class

Follow [Catch a bluff](../README.md#mac-quick-start) through **Replace Study**.
Stay at **OOP Bet 10**. Choose **What if?**. For bigger controls in this
exercise, choose **Larger text**. **Normal text** restores the original size.
Choose **Class → Fold only → Preview mix**. All six pairs of queens now
fold in the draft. Read **Gain from adapting** in the **Draft** column.

- **Per starting river deal**, the bettor earns +7.5002 bb keeping
  the same strategy. Betting every time earns +10.0000 bb against
  the new folds. The best reply gains **+2.4998 bb**.
- **Show this line** counts only deals that reached the bet and
  fixes earlier play. The bettor can’t change anything after the fold,
  so both strategies earn +10.0000 bb here. The gain is **zero**.

**Show river start** switches back. Choose **Mix details** to compare
the original frequencies with your edits, then **Show result**.
You can preview a **Hand**, **Class** or **Range** on a starting river.
The rest of your play stays fixed. [Solve with lock](#remove-the-bluffs)
trains both sides again under the rule. **Esc** returns to the original Study.

### Reuse river rules

In the [queens lesson](#take-the-lesson-by-keyboard), try **What if? →
Class → Fold only → Pin rule**. In **Pinned rules**, choose **Save rules →
Save A** in an empty slot. A and B each hold up to two rules for the same
seat at different decisions.

On the same unlocked river, choose **Back to pins → Clear all** to
clear the current pins. Your saved set stays on this Mac. In **What if?**,
choose **Pinned rules → Open rules → Open A**. Check the hands and
percentages, then choose **Solve 1 rule** to let unlocked hands adjust.

The local files include the board, pot, stacks, sizes, both ranges,
pinned rules and live hand shares. Drafts and strategies stay out.
A different setup or changed live hands can prevent reopening.

### Try a different move

1. Follow [Catch a bluff](../README.md#mac-quick-start) through **Replace
   Study**. Keep the queen of diamonds and queen of clubs (`QdQc`). Choose
   **Explain hand → Best response**. Look at **Usual EV** and **Best later**.
   Both assume the move in that row. The second lets you change later
   decisions too. They match here because folding and calling end the hand.
2. Choose **Preview a change → Always → Call 10**. Only `QdQc` changes,
   from calling about half the time to calling every time. It’s one of six
   equally likely pairs of queens here. To try a smaller change later,
   choose **Halfway** for about 75% calls.
3. If the opponent keeps betting as before, your **whole range** gains
   about **0.000046 bb** when facing the bet. The bet occurs on about 75%
   of deals, so the gain per starting deal is about **0.000035 bb**.
4. If the opponent can change when to bet, their best expected value
   rises by about **0.406 bb per starting deal**. These are separate
   comparisons. Calling every time earns almost nothing extra against
   fixed bets and gives the bettor a better reply.

A best response changes one player’s strategy at a time, using only
their own cards and public actions. The bottom row singles out the
opposing hand with the largest gain here or the smallest drop if all lose EV.
Values are estimates in net bb since the river began. They depend on
this game, its legal moves and the measured strategy. Small changes
can reflect rounding.

On a starting river, even in a [reopened solution](#reopen-a-saved-solution),
you can try this with any unlocked hand that has a choice.
**Reset** restores the original mix. **Back** or **Esc** returns to Best
response. The preview leaves Study unchanged.

### Read the EV map

1. Open **Library → Draws & blockers → Draw two ways → EV map**.
   Read **Call 12 minus Fold**. A positive difference favors calling.
2. The `QJs` cell shows **+0.24 bb**. Compare the two rows on the right.
   Hearts favor calling by **3.164 bb** and spades favor folding by
   **2.691 bb**. Both hands occur equally often here.
3. Select the spades with the right arrow and choose **Show in Study**.
   Check both values in the **EV (bb)** column.

In **Study → EV map → Try a play**, choose two moves. Use **Edit class**
or **Edit hand** and try **50 / 50**. The grid shows how EV changes.
**Cost** compares your mix with each hand’s best move. Prices and deal
weights stay fixed. The opponent won’t adjust and no new solve runs.
**Back to map** or **Esc** discards your edits. Study and Practice stay
unchanged.

## Play a hand

Open **Library → Catch a bluff**, then **Practice → Play hand**. You get a
fresh deal at the river decision. Choose **Call 10** to see the opponent’s
cards. **EV loss** compares your choice with the highest expected value in
the model. You can lose this pot with zero EV loss. Try **New hand → Fold**.
The opponent’s cards stay hidden on a fold.

On earlier streets, use **Show reply** when the opponent acts. **Deal turn**
or **Deal river** keeps the private cards and solves the new street using
the ranges that reached it. Play requires a solve that met its target.
**Back to Practice** restores your question. These deals stay out of
session totals and History.

## Try a new board

1. Open **Library → Catch a bluff → Practice → Play hand**. Choose
   **New board → Solve new board**. This ends the current hand. The first
   four cards stay in place and you face the same bet on a drawn river.
2. When the hand is ready, choose **Call 10**. Compare your EV loss in
   big blinds (bb) with the result of that one deal.
3. **New hand** deals again on the drawn board. **Use Study board**
   restores the original board. Your Study solution stays intact.

On a flop, WSolver redraws all three cards. On a turn or river it redraws
only the last card. The draw accounts for both starting ranges before
betting and can repeat. WSolver solves the same line with the same sizes,
pot, stacks and [method](#choose-a-study-solver). You can play and get
a grade only if both solves meet their targets and compatible hands
reach the decision. Remove strategy locks before changing boards.

### Try five boards

Choose **Library → Catch a bluff → Practice → Play hand → Five boards**.
**Start drill** ends the current hand and solves one fresh river.
Choose **Call 10** or **Fold**, compare the action values and choose
**Next board**. After the fifth attempt, choose **See recap**.

The recap flags the largest graded EV loss above 0.01 bb. A stopped
attempt, an unreachable decision or a missed target gets no grade.
**Stop drill** waits for the current solve. The drill stays out of History
and session totals.

## Practice a whole range

1. From the [paired flop](#choose-a-cash-matchup), choose **Practice →
   Range exercise**. To try the same play for all four live classes, press
   **2** for **Bet 1**, **F** for **Fill remaining**, then **S** for
   **Score range**. You just bet half the pot with every hand.
2. Compare **All deals** with **A4s only**. In this run the solver bet
   78.5% overall and 70.8% with ace-four suited. Betting every hand
   cost **0.001562 bb** overall. Press **N** or **P** to review classes
   by how much each added to that cost.
3. Press **R** for **Retry range**. With **Check** selected, click
   **+ Mix** beside **Bet 1**. Keep the even split or adjust the slider.
   Click **A4s** to apply it, then press **2**, **F**, **S** again.

**Range cost** compares your play with the best reported action for
each exact hand, holding the opponent’s strategy fixed. **Loss** shows
the cost of always taking that action within the selected class.
Each hand counts in proportion to its share of legal deals after
the small blind checks. Hands that share a card cannot face each other.
A4s accounted for 28.8% of legal deals, so its 0.002662 bb
average loss added about 0.000767 bb to the total.

Range scores stay out of session totals and **History**, even with
**Save details** enabled. **Target missed** blocks scoring. Choose
**Back to Practice → Study → Solve settings**, increase the iteration
or time limit, then choose **Apply → Solve spot**.

## Practice a decision

At a playable decision in Study, choose **Practice this decision** or
open **Practice**. You draw a hand for the player to act on this line.
Hands with a larger **Deal share** come up more often. The draw accounts
for both players’ earlier moves and cards they can’t share. **Study**
returns to your line and selected cards. **History** keeps your attempts.

Before choosing a move, read the price and betting rules on the table.
For example, after [Study this flop](#study-this-flop), **Flop only**
means the turn and river check through. **All streets** allows later bets.
**Calling ends the betting** means there’s no further wager to face.

For a set, choose **Practice → Drill**. **This decision**
keeps the current line. **Whole street** draws from reached decisions
and lets you filter by seat or by whether you face a bet. Hands can
repeat because the draw follows the model’s frequencies and card removal.

Choose **5**, **10** or **20** questions and **Start drill**. Answer with
a button or its number key. Choose **Next question**, then **See results**
after the last answer. EV loss is how much expected value you give up
compared with the best action in that model. The recap counts first
attempts only. **History** includes retries. If the solve missed its
target, answers stay ungraded.

### Five quick hands

From **Home → Browse drills**, choose **Five quick hands**. Or press
**Command-K**, type `five quick` and press **Return**. At launch, this uses
the example river. After opening a solved spot in Study, you practise
decisions from its current street. You might face a bet on one hand and
get the first chance to bet on the next. Read the seat and the pot each
time. The cards can repeat.

After the fifth choice, choose **See results**. Ask two questions.

1. **Which move cost the most chips?** Start in **Big blinds**. Each
   bar shows how far your action fell below the highest expected value
   (EV) for those cards against the model’s strategy. A move can have
   the best EV even when the model plays it rarely. A positive loss
   below 0.01% appears as **<0.01%** in percentage view.
2. **Where did I give up the biggest share of the pot?** Choose
   **% of pot**. WSolver jumps to the largest loss in the new unit.
   The divisor is the pot just before your move, including any bet
   you face. A difference above 100% is possible because EV includes
   later bets. The bars share one scale across all pages in that unit.

Suppose a choice costs 1 bb in a 5 bb pot and another costs 2 bb in a
20 bb pot. The second costs more chips. The first gives up 20% of its
pot, twice the second’s 10%. Over those two choices the average is
**1.5 bb** and **15% of pot**. Each graded decision counts once in each
average. A small gap can change as the solve improves.

Select a row or press **Up** or **Down**. Use **Home** and **End** for
the first and last hands. **Page Up** and **Page Down** move five rows.
When losses tie, the first tied answer opens.

| From the results | What you can do |
| --- | --- |
| **Review answer** or **R** | See the board, prior moves, pot and each action’s EV and frequency. **Back to results** restores your place. Reading a hand adds no answer. |
| **Retry hand** or **T** | Play these exact cards at this decision with the previous answer hidden. Press **Esc** before choosing to cancel. |
| **Retry misses** or **M** | Replay just the first attempts more than 0.01 bb below the best EV, in question order. The button appears only when there’s a match. |
| **Play again** | Draw another set with the same filters. **Free play** leaves the recap. |

**Try a repeatable comparison.** In **Library**, open **Catch a bluff**,
choose **River start**, then **Practice → Drill → This decision → Start
drill**. Leave the count at five. Press **1** to check on questions 1,
3 and 4. Press **2** to bet 10 bb on questions 2 and 5. At the solved
root of this example, the checks cost more than 0.01 bb. The size of
the loss depends on whether you drew kings or threes.

Choose **See results → Retry misses**. You’ll get questions 1, 3 and 4
again. Bet 10 bb each time and use **Next retry** between hands. Choose
**Retry results**. **First attempts** and **This retry** compare total
loss across the same three decisions. All three bets finish within
0.01 bb of the best EV. Try a fresh set to check what you learned.

Only first attempts count in the drill. Live retries add one answer
to the session and History when you choose a move. Clearing History
leaves the current set intact. The recap lasts until you leave the set
or start another one. A [saved drill](#drill-a-saved-decision) can be
paused in this window. If the solve missed its target, you can play
without a grade, cost comparison or list of misses.

### Forecast a mix

In the [queens lesson](#take-the-lesson-by-keyboard), choose
**Practice → Forecast mix** before answering. Enter `50` for Fold,
press **Return**, enter `50` for Call 10 and press **Return** again.
Assign 100% in total, using zero for any move you never play.
Compare **Yours** and **Measured**.
Here you’d move just 0.11 percentage points from Call to Fold to match
the model for these suits.

Use an unlocked solve that met its target and a hand with a choice.
Forecasts stay out of grades and History. **Back to Practice** or **Esc**
keeps the question until you check the mix. After that, it deals a new one.

### Review this answer

Once the [queens lesson](#take-the-lesson-by-keyboard) opens in Study,
choose **Practice this decision → Fold**. The answer explains **Close**
right away. Calling leads by less than 0.001 bb. That can change as the
solve improves. Choose **Review this answer** or press **R** to compare
**Your choice** with **Best EV** in **Answer details**.

- **10 bb to call** means the new chips you’d pay now. A raise shows
  the total you’d have put in on this street.
- **Net EV** is the average return after subtracting what you pay on
  this street, including later play in the model. Folding earns 0 here.
  Calling earns about +0.000555 bb.
- **Estimated loss** is the best EV minus your move’s EV before rounding.
  Folding costs 0.000555 bb here. Both moves earn **Close** because
  they’re within 0.01 bb of the best.

**Back to answer** or **Esc** returns without adding an attempt. To look
again later, choose **History → Details**. **Back to history** leads to
[Progress](#read-practice-progress) and [Costs](#find-costly-decisions).
Use [Retry](#retry-a-practice-mistake) on this decision or
[Retry saved](#retry-saved) for eligible river answers after leaving it.

### Personal drills

1. On your first visit to **Home**, choose **Open example**. In Study, select an
   exact hand and choose **Keep hand**. Check the suits, position, pot
   and price in the draft. You can keep even a hand with tied choices.
2. Name the set. **Back to Study** lets you choose another hand or follow
   a bet and keep the next decision. **Remove** drops one question.
   **Close** leaves the draft in memory until you quit. Reopen it with
   **Find → Personal drills → Edit draft**, or choose **Discard draft**.
3. Check the count and choose **Save on this Mac → Start**. Pick a move
   or press its number. **Saved mix** shows how often the saved strategy
   plays each move with your cards. EV counts average net bb from the
   river start. Loss compares your move with the best EV before rounding.
4. Quit on that feedback screen. Reopen the app and choose **Find →
   Personal drills → Resume**. You should see the same answer. **Next**
   advances to the next question. Leave before answering and **Resume**
   brings back that question with the strategy and EVs hidden.
   No new solve is needed.
5. Choose **Finish** to see the total loss. **Retry misses** repeats only
   choices that cost more than 0.01 bb. Smaller losses still count toward
   the total. **Restart → Start over** replaces the attempt and keeps all
   the original questions. To remove a set and its answers, choose
   **My sets → Delete**, check the name and choose **Delete set**.

Use a solved heads-up river with **Target met**, no locks or rake and
two to five priced actions. The line and your hand must have positive
weight in a legal deal. A draft refuses duplicates and different prices
for the same decision. Give each set a unique name of up to 32 characters.
Save up to 16 sets with up to 20 questions each. Questions stay in the
order you added them.

**Save on this Mac** writes an unencrypted file at
`~/Library/Application Support/WSolver/Personal drills/sets.wps`.
Anyone who can read it can see names, boards, your cards, betting lines,
strategies, values, answers and progress. Use a name you’re comfortable
saving. If another window changed the file, choose **Reload** and check
the saved state before trying again. Personal drills are separate from
[Practice History](#save-practice-history), paused drills and
[live progress](#save-live-progress).

### Drill a saved decision

1. Follow the [queens lesson](../README.md#mac-quick-start) through
   **Replace Study**. On **OOP Bet 10**, choose **Save spot**.
   Name it `Queens river`, tick
   **Include solved results** and choose **Save solution**.
2. In **Library → Saved solutions**, choose **Pin for practice** beside
   `Queens river`. After restarting, choose **Home → Practice 5 questions**.
   You face the saved 10 bb bet in position. Each question draws from the
   six pairs of queens, weighted by how often they reach this decision.
   Hands can repeat. **Practice this Study** uses your current Study.
3. Press **2** for **Call 10**. Once you answer, compare the two action
   values. **Close** means the choices are within 0.01 bb here.
   Use **Next question**, then **See results** after the fifth answer.
   Only first attempts count in the recap. A missed target gives
   provisional answers with no grade or cost added to your score.
4. To keep answers, choose **Free play → History → Save on Mac →
   Enable saving** for summaries or [save details](#save-practice-history).
   Press **Esc** to close History. Leaving Practice ends free play.

Try switching tabs before answering the third question. Choose
**Home → Resume question 3 of 5**. You get the same cards with the
answer still hidden. To pause after answering, choose **Review this answer →
Pause to Home**. Your answer and score stay in this window. **End drill**
or closing the window clears your place. The pin stays on this Mac.

On **Home**, choose **Set goal** on the pin. Enter a goal such as
`River calls`, optionally choose **Tomorrow** or enter a local date
(`YYYY-MM-DD`), then choose **Save goal on Mac**. You can practice anytime.
Completing the drill leaves the date alone. **Edit goal → Clear date →
Save goal on Mac** keeps the label. **Edit goal → Forget goal** restores
the plain pin that older builds can read. Do this before switching back.

**Unpin** removes the shortcut. Use **Replace pin** on another local
solution to switch. Both actions clear the goal. If the file changed or
disappeared, choose a new pin.
**Home → Browse drills → Saved solution drills** also opens the list.
Choose **Drill here** to practice or **Reopen** to load a local solve
into Study.

### Save a drill preset

1. From **Library → Catch a bluff**, open **Practice → Drill**. Choose
   **Whole street**, **In position**, **Facing a bet** and **5** questions.
2. Enter `Call practice` under **Preset name** and choose **Save preset**.
   Look for **Saved on this Mac**.
3. To reuse it, open **Practice → Drill → Saved presets** and choose **Load**.
   Check how many decisions match the current solve, then choose **Start drill**.
   If no hands qualify, try **Either seat** or **Any action**.

The private `drills.json` file on your Mac holds up to 16 presets. Give
each a unique name (1–32 characters, case insensitive, no leading or
trailing spaces or line breaks). Only the name, scope, seat, action filter
and question count are saved. [History](#read-practice-progress) records
answers separately. [Saving answers](#save-practice-history) is optional.

## Review a rare decision

Why can a frequent call cost more than folding? Try this editable river
with the default **Native** solver and **Target gap (%)** of `0.1`.

1. In **Study**, choose **Show setup** if needed. Enter `Kc Td 7h 4s 2c`,
   **Pot (bb) at start** `10` and **Effective stack (bb)** `40`.
   Set **Out of position** to
   `AhAd,KhKs,QcQd,3d3s:0.5,6c6s` and **In position** to `QhQs`.
2. Open **Advanced sizes**. Enter `33,50,100` under **Bets** for both
   players. Set **Raise cap per street** to **1**. Give each player
   **Raises** of `3x` and switch both to **All-in on**. Choose
   **Apply → Solve spot**.
3. Choose **Tree → Check → Bet 5 bb → Raise to 15 bb → Open in Study**.
   The pot holds 30 bb. You already bet 5, so matching 15 costs 10.
4. Choose **Practice → Call 10 → History → Details**. Compare **Line reach
   from street start** with **Hand mix**. The strategy reaches this decision
   about once in 4.83 million deals. Once here, it calls with queens
   66.6% of the time.

Read expected value (EV) from the river start. Folding costs the 5 bb
already committed. Calling is worth −10.153 bb against this strategy,
**5.153 bb worse** than folding. The solve met its target at **0.043%
of the starting pot**. That [gap](README.md#does-cfr-find-an-equilibrium)
averages the two players’ best-response gains across the game. It gives
no error bound for a single hand. Rare lines carry little weight and
their values can shift with the solve settings. A modeled loss also
depends on [how you play later](#price-one-action-two-ways). It cannot
tell you how much you personally would have lost.

For an earlier answer, open **Practice → History → Answers** and choose
**Details** beside the row. It keeps the original line, cards and prices
when you change spots. [Saved summaries](#save-practice-history) omit
these details. [Retry saved](#retry-saved) uses the recorded prices.

## Read Practice progress

After answering in **Practice**, open **History → Progress** to see your
average expected value (EV) loss in big blinds. This measures the cost of
your choices in the model. For cash results, see [Review → Results](#read-recorded-results).

Choose **Done → Next hand** to answer again. With six matching answers
and **Group size** set to **5**, the newest five form one group and the
oldest stands alone. Select a bar or use the arrow keys to see the hands
behind it. Browsing leaves your [history](#retry-a-practice-mistake)
unchanged.

Filters change which answers count. The chart includes **Close** grades
and retries. Only graded answers count toward the average. A dot means
zero loss and a dash means no graded answers. Different pots and hands
can change the average.

### Find costly decisions

In **Library → Catch a bluff**, choose **Practice → Fold → History →
Costs**. Select **Retry → Call 10**, then return to **History → Costs**.
The fold and call count separately. **Action** groups bets and raises
by exact size. Try **Street** or **Position** to regroup the same answers.

Groups with the most total EV loss come first. Select a group and choose
**Largest loss** to review its hands. **Close** grades count. Answers from
a missed target have no cost estimate and stay out of the average.

## Compare training methods

1. Choose **Tools → Solver lab → Compare methods → River bluff**.
   Keep **Stock** first, **DCFR+** second and **Separate suits**.
   Set **Max rounds** to `1500` and **Gap (% pot)** to `0.01`.
2. Choose **Run both**. Each method starts fresh on the same game with
   its own time limit. The gap averages the two players’ possible gains
   if each changed strategy alone. A smaller gap leaves less room to improve.
3. Under **Run in order**, open the **Stock** menu and pick **PCFR+**.
   Change **DCFR+** to **PDCFR+** and choose **Run both** again.
4. Read **OOP opening**. How often does the first player bet 10 bb
   across all legal deals? Here’s one run per method on an Apple Silicon
   Mac with 0.13.0.

| Method | Round | Gap (% pot) | Result | Bet 10 | Wall |
| --- | ---: | ---: | --- | ---: | ---: |
| Stock | 1,500 | 0.023306% | Round limit · missed | 74.99% | 1.44 ms |
| DCFR+ | 1,380 | 0.009857% | Target met | 74.98% | 1.14 ms |
| PCFR+ | 60 | 0.007198% | Target met | 75.00% | 0.12 ms |
| PDCFR+ | 30 | 0.002000% | Target met | 75.00% | 0.08 ms |

The opening frequencies nearly agree. Stock missed the target, so
treat its result as provisional. The predictors used 144 bytes each
for learned arrays, up from 96. Choose **Compare hands** to study each pair.
For Stock alone, choose **Single solve**,
set **Method** to **Stock** and choose **Run solver**. With these limits,
`3s3d` bets 49.98%.

**Wall** includes setup. The methods run one after the other. Timings
vary and a different spot can favor another method. Use
[compare-cfr](compare-cfr.md) to repeat the six standard methods in
rotating order. Append `--predictive` for all nine.
The [CFR research guide](cfr-research.md) explains how to compare results.

### Compare all nine

A quick run can finish early for two very different reasons. Did the
solver meet the target, or did it run out of rounds? Try both in one game.

1. Press **Command-K**, type `CFR`, open **Compare CFR methods** and
   choose **River bluff**. From **Tools → Solver lab**, you can also
   use **Compare methods → All 9 methods**. Opening the table starts
   no calculations.
2. Keep **Separate suits** and set **Max rounds** to `1500`. Keep
   **Gap (% pot)** at `0.01`. Choose **Run all 9**. Each method gets a
   fresh start on the same game, in sequence. The first two run in
   the order shown on the left. **Cancel** discards the batch.
3. Look for **4 of 9 met target**. Stock hits the round cap at a gap
   of 0.023306% of the pot. PDCFR+ reaches 0.002000% at round 30.
   The PDCFR+ result clears the target on this example. A faster
   missed run tells you little about time to the same accuracy.
4. Choose the **PDCFR+** row, then **Stock**. Compare **OOP opening**,
   the first player's decision. Both bet about three times in four.
   [Inspect chart](#inspect-a-gap-checkpoint) shows where the gaps
   diverged. Use **All 9 methods** to pick a different pair. Picking,
   swapping and inspecting reuse your results. Selecting the same row
   twice clears that selection.
5. For keyboard control, press **I** in the table, use Up and Down
   to move and Enter to select each row. Press **I** in the pair view
   to open the chart. **Esc** closes it. Return to **All 9 methods**,
   change **Max rounds** to `20000` and run all nine again. All nine
   met the target here.

The gap measures the average gain available to players responding
perfectly to one another’s strategies, relative to the starting pot.
The wall clock includes setup. Both gap and time depend on the game.
For [repeated timings](compare-cfr.md#set-the-budget), rotate the launch
order. PCFR+, PDCFR+ and Half use an extra prediction table. Half is
experimental. See the [research and CPU measurements](cfr-research.md).

Choose **Copy table** on a finished comparison. Paste into Numbers or
another spreadsheet to get one row per method in the original order.
`gap_pct_of_pot` is already a percentage. The gains for the two seats
are in big blinds, time is in seconds and storage is in bytes.
`unshared_learned_bytes` gives the reference table size without suit
sharing. The total estimate includes work buffers. A blank measurement
means it was unavailable. The table includes the board and numeric
limits. Save the ranges and bet sizes separately to reproduce a game.

**Compare CFR methods** in Find can reopen the same table while the
app is running. A new run, a game change, a suit setting change or a
new limit clears it. If a lab job is running or **Edit lines** is open,
return to **Solver lab** first. Switching from a single solve closes its
report. Your separate Study setup stays in place.

### Compare one hand across methods

**Can two methods agree on how often to check, yet disagree about
which hands to check?** Try this in a fresh window.

1. Press **Command-K**, type `wop` and choose **WOP-CFR long trial**.
   Choose **Paired river**. Keep **Stock** first, **WOP-CFR** second
   and **Separate suits**. Choose **Run both**. You can also start in
   **Tools → Solver lab → Compare methods → Long trial**.
2. On J♦ 7♠ 5♦ 2♣ 2♠, the first player checks **52.05%** with Stock
   and **51.92%** with WOP-CFR, averaged over legal deals. For a hand
   that changes more, choose **Compare hands** or press **H**.
3. Select K♦ Q♦ or type `Qd Kd`. The first row shows how often this
   hand checks. Stock checks **99.70%** and WOP-CFR checks **98.29%**.
   The change is **−1.41 percentage points**, from the first method
   to the second. Most of that difference moves to **Bet 3**. Changes
   use the unrounded numbers.
4. Choose **Show KQs**. All four suited king-queen combinations appear.
   Use Up and Down to compare them. The right side always shows the
   selected two cards. **All hands** brings back the full ranking with
   the same cards selected. **Clear** starts again at the top.
5. Try `K♦` for one card, `QQ` for a pair or `KQo` for offsuit king-queen.
   This example has no KQo. J♦ is also unavailable because the board
   already uses it. A hand also needs a possible opponent.
   Pasted suit symbols appear in the search field as `c`, `d`, `h` or `s`.
   The cards keep your chosen deck colors.
   Press **Esc** to close the list.

Hands are ranked by their largest absolute change on any one opening
action. A positive number means the second method uses it more often.
Use **Swap → Run both** to reverse the order. In [the nine-method
table](#compare-all-nine), pick any two rows and press **H** to compare
the saved runs immediately.

**Why wait 500 rounds?** WOP-CFR trains through all 500 but leaves them
out of its average. Choose **Inspect chart**, press **1** or **2** for WOP-CFR,
then choose **First**. At round 501 only one round contributes. At round 1,000 the
average includes 500. The wall clock counts every round and setup.
If either method missed the target, treat the comparison as provisional.
A deadline before the first measurement can leave no strategy to compare.

Try **Copy Study** for an eligible f32 setup. Check the street start,
ranges and sizes in **Details**. The lab omits locks and rake. If the
cap is too short, **Set 3,000 rounds** changes only that limit. Choose
**Run both** separately. Opening the same long trial from Find keeps
the current results. Changing between regular and long comparisons
clears them. The single-solve menu and Study keep their nine methods.

### Try a tighter target

A gap measures what the players could gain over the whole game.
It puts no direct limit on the difference for a particular move.
You can see the effect in a small example.

1. Open **WOP-CFR long trial** in Find. Keep **Stock** first. Choose
   **Suited flop → Share suits → Set 3,000 rounds**. Keep the initial
   **Gap (% pot)** of `0.2` and choose **Run both**.
2. Choose **Compare hands** and enter `JsTs` or `10♠ J♠`. Read
   **All-in 10** on Q♠ 9♠ 4♠. Stock shoves **53.00%** of the time
   and WOP-CFR **0.00%**. Both met the requested target.
3. Close the sheet. Change **Gap (% pot)** to `0.002` and press Enter.
   Open the hands again and find `JsTs`. On our Mac the numbers now
   round to **0.01%** and **0.00%**.

| Target as % of pot | Stock rounds | WOP-CFR rounds | Difference in shove frequency |
| ---: | ---: | ---: | ---: |
| 0.2% | 120 | 501 | 52.9973 points |
| 0.02% | 290 | 501 | 4.7441 points |
| 0.002% | 1,480 | 570 | 0.0071 points |

These are absolute differences before rounding the two percentages.
At the first target, Stock stopped at a gap of 0.1919% and WOP-CFR
at 0.0072%. The same target can allow quite different stopping points.
A tighter target took longer here. Close frequencies are never
guaranteed, especially when two actions pay almost the same.
See [the repeated comparisons](long-cfr.md) for games where waiting
for WOP-CFR helped and games where it ran out of rounds.

### Inspect a gap checkpoint

After **Run both** or picking two rows, choose **Inspect chart**. Press **2** to select the
second method and **Home** for its first check. Read the gap and both
players’ EVs there. The dashed line marks the target. Use Left and Right
to step through retained checks or **End** for the last one. **Sampled**
means the chart kept only some measurements.

Press **T** to switch between rounds and elapsed time. Each method’s
clock starts at setup. **At check** shows time to that measurement.
**Wall** includes the remaining work until the solver returns. Press **Esc** to close.

## Compare suit storage

1. Open **Tools → Solver lab → Suited flop**. Use **Stock** and
   **Separate suits** with a 200-round limit and a 0.2% pot target.
   Choose **Run solver**. On `Qs 9s 4s`, the pot and effective stack
   are each 10 bb.
2. Note **Measured gap** and **Learned arrays**. Choose **Share suits →
   Run solver → Details**. Our runs both reached the target at round 120.
   The gap went from 0.192428% to 0.191916% of the starting pot. It averages
   the gains each player could make by changing strategy alone.
3. Choose **Close**. Compare `JcTc`, `JdTd` and `JhTh` with `JsTs`.
   In our shared run the first three hands checked 67.10% of the time.
   The spades made a flush and checked 47.00%. The solver can share work
   across the other suits because swapping them preserves the board and
   both weighted ranges.

On this flop, sharing reduced the learned arrays from 4,320,144 to 1,245,488 bytes.
These arrays store regrets and average strategies. The logical estimate also
includes working buffers. Peak app memory can be higher. Some spots save
nothing. Every legal card still counts, but grouping can reorder `f32`
addition and change the strategy or stopping round.

In the experimental lab, **Single solve** shows one hand’s opening mix.
**Copy Study** takes a private copy of an `f32` setup. It starts at the
beginning of the street and ignores the selected line. The lab uses
heads-up Hold’em with no rake or locks. It leaves Study and Practice
unchanged.

## Compare opening sizes

1. Choose **Tools → Solver lab → River bluff → Compare sizes**.
   Keep **OOP · first**, **Stock**, 20,000 rounds and a 0.01% pot target.
   Choose **Run comparison** with `50, 150, 285, 300`.
2. Under **Current**, the first player can check or bet 10 into 10.
   The model’s starting EV is 7.50 bb. With a 50% bet (5 bb) it
   falls to 6.67 bb. At 150% (15 bb) it rises to 8.00 bb.
3. Read **Legal openings** for the actual bets. The 285% request reaches
   28.5 bb, or 95% of the stack, so it becomes **All-in 30**. The 300%
   row reuses that game. Its 8.75 bb leads among the tested menus.
4. Open the **Stock** menu under **Method**. Pick **Half** under
   **Local forecasts** and choose **Run comparison** again. The same method
   runs on the current menu and every distinct alternative. Check
   **Target / gap** for each.
5. Choose **View** on the 300% row, then **Use in single solve → Run solver**
   to inspect hands in the lab.

Each alternative replaces one seat’s opening sizes. The other seat’s
menu, any separate all-in options, raises and later streets stay fixed.
Both players adapt. Choose **IP · after check** to vary the second
player’s sizes. EV still starts before anyone acts. Enter up to eight
percentages of at least 1%. The games share 60 seconds. A step in
progress can run over.

Each horizontal line estimates a range of values. The low end is the
pot minus the opponent’s best response. The high end is your best
response. Overlap or a missed target can leave the result undecided.
Try the [Rust example](#try-the-compact-trainer-and-suit-maps) for the figures.

### Test an extra size

Under **Tools → Solver lab → Compare sizes**, choose **Test an extra size**,
then **Load 6 bb example → Run test**. The second player can already bet
6 bb after a check. A adds a 12 bb bet. B adds a 13 bb bet. Each game
keeps the 6 bb bet. Both players can change how they play from the
start of the river.

At the example’s **0.05%** pot target, B leads A by **0.05881 to 0.08381 bb**.
This is the estimated value of having the extra option in one game
versus the other. It says nothing about which size to take with every hand.
Set the gap target to **0.6%** and run again. The comparison now spans
−0.08297 to +0.19154 bb. Either option could lead at that precision.

Choose **View B → Use in single solve** to inspect the new menu on
its own. **Restore** returns to the comparison. If two requests
produce the same legal bets, they share one solve.

## Simplify sizes

Can you drop a bet and give up at most 0.1 big blinds (bb) on average?

1. Open **Tools → Solver lab → Compare sizes → Simplify sizes**.
   Choose **Turn example**. The pot is 10 bb on `Qs 9h 4d 2c`. You can
   check or bet 3.3 or 6.6 bb. Keep **Stock**, 500 rounds, a 0.15% pot
   gap target and **Max loss (bb)** of `0.1`.
2. With **IP · after check**, choose **Run simplification**. Keep the
   option to check or bet 6.6 bb. Estimated loss is **0 to 0.02620 bb**.
   Keeping only the smaller bet costs about 0.20 to 0.25 bb. Checking
   every hand costs about 0.46 to 0.51 bb.
3. Choose **View choice → Use in single solve → Run solver** to try the
   smaller menu. **Restore** brings back the report. Study stays unchanged.
4. Select **OOP · first** and run again. The first player can drop both
   opening bets. **Check only** costs an estimated **0.03796 to 0.09210 bb**.

Each run tests subsets of one seat’s opening bets (up to four). The other
seat keeps its options. Both players adapt from the start of the turn,
so even the IP loss averages over the whole game.

The lab compares opposite ends of the [value intervals](#compare-opening-sizes)
and adds room for rounding (about 0.0007 bb here). These are estimates.
Every menu must meet the gap target. The high end must fit your loss limit
and each smaller menu’s low end must exceed it. Try `0.05` bb for OOP.
The check-only estimate straddles that limit, so the smallest menu is
unclear. A tighter gap and more rounds can help.

## Edit lines

1. Open **Tools → Solver lab → Edit lines**. Keep **River demo** and
   **Stock**. With 10 bb in the pot, the first player (OOP) holds kings
   or threes equally often against queens. Choose **Remove 30 → Compare lines**.
   This removes the opening shove for every hand at that decision.
   All hands keep their options on other surviving lines.
2. Read **Street-start EV**. Both players train afresh in each game.
   OOP goes from 8.750 bb **Wide** to 7.500 **Edited**. The change is
   −1.250 bb for OOP and +1.250 for IP. In this example the largest
   remaining opening bet `B` gives OOP `5 + 5B/(10+B)` bb.
   With only Check left (`B = 0`), OOP gets 5 bb.
3. Choose **Reset edits → After check → After 5 → Remove 15 → Compare lines**.
   OOP can still raise to 10. Removing the raise to 15 alone costs nothing
   in this example’s exact solution. The measured OOP change bounds
   [−0.004, +0.001] bb span zero, so the solve alone leaves the sign open.

The bounds use best responses within each menu. For the lowest change,
subtract the wide upper bound from the edited lower bound. Reverse
the endpoints for the highest change. The mix covers deals reaching
this line. EV counts from the street start. **Use Study** copies an
f32 setup into Compact. Edits leave Study alone, apply only on the
starting street and never lock a hand.

### Try fewer sizes here

1. In **Tools → Solver lab → Edit lines**, start with **River demo** and
   **Stock** at **River start**. Choose **Try fewer sizes here**. Leave
   **Test 5**, **Test 10** and **Keep shove** selected. Set the maximum
   loss to 0.1 bb and choose **Compare menus**.
2. **Smallest menu** keeps Check and the 30 bb shove. Removing both
   smaller bets costs an estimated **0.00000 to 0.00249 bb** for OOP
   per deal from the river start. **Reach** is the share of starting
   deals that arrive at this decision under each strategy.
3. Choose **Change sizes → Keep 5 → Keep 10 → Test shove → Compare menus**.
   Removing only the shove costs **1.24836 to 1.25349 bb**. That exceeds
   0.1 bb. A limit of 1.25 bb falls inside the interval, so the comparison
   can’t settle that one.

Test one or two bets or raises at one decision, including a reply.
Check, fold and call stay available wherever legal. Each menu retrains
both players across the game. Each gap measures possible gains using
only that menu’s moves. The loss interval compares best-response bounds
for the acting player across the two games, with one allowance for
floating-point error (0.000700 bb here).

A recommendation needs every solve to meet its target. The upper end
must fit your limit, and even the lower end of every smaller tested
menu must exceed it. Otherwise the result can be inconclusive.
**Apply to editor** changes the draft in Edit lines. **Reset edits**
restores all moves. To try your own unlocked, unraked river, start
with **Use Study** and clear manual cuts before comparing.

## Browse flops

1. Choose **Library → Flop reports → Shove example**. Once the list
   loads, choose **Compare → Run comparison**. Four of five boards
   complete. `2c Kh As` blocks every legal pair of hands, so **Selected
   chance** and **Complete chance** both read **0.0150324%** of all deals.
2. From **Flop start**, press **→** twice to pass **OOP Check** and
   reach **OOP All-in 10**. **Next**, **Prev**, **←** and the decision
   menu use the same results. **Reached weight** is **0.0035017%** of
   all deals. Among those shoves, IP calls **0.820%** of the time.
3. Choose **Suits**. The call rate is **1.120%** on rainbow flops
   and **0.212%** on two-tone flops. Choose **View** beside **Two-tone**
   to inspect both boards. **Esc** returns to the groups. Try **Pairing**
   or **High card**, then **Boards** for the full list.

The opponent almost never shoves on `2c 9s Th` and `4c 6s Ts`, where IP
almost always calls. **Weighted mix** uses each complete board’s chance
times the probability of reaching the decision there. Only boards that
met the target contribute. EV counts from the flop start.

The batch has a 60-second budget. Native’s **Stop after board** lets
the active solve finish. Compact’s **Stop comparison** can interrupt it.
Finished boards stay available.

In the board list, **Open** replaces Study and solves that flop.
**Edit picks** discards comparison results. **Copy Study** keeps your picks
and uses your flop setup, including Compact method and suit preference.
Check **Details** for the request and each Compact row for **Shared suits**
or **No sharing**. Sharing requires symmetry on that board.

### Continue a saved flop report

1. In **Library → Flop reports**, keep the **Shove example** and
   choose **Compare → Run comparison**.
   Click **Stop after board** while Native solves the first flop.
   Choose **Next** twice to reach **OOP All-in 10**, then **Save report…**.
   Give it a name and press **Return**. The private copy on this Mac
   includes your ranges, results and current view.
2. After restarting, choose **Library → Flop reports → Saved reports →
   Reopen**. In our run, one board met the target, one was blocked and
   three were pending. **Continue pending** runs only unstarted or
   interrupted boards. Each finished board updates this copy.
   **Pause after board** lets the current solve finish. **Cancel** can
   interrupt Compact and waits for Native to finish the current board.
3. Reopen and continue again. With four boards at target, try
   [Practice line](#practice-a-flop-line). Only boards that met the target
   contribute to the weighted mix and drill. Each drill draws fresh deals.

**Retry misses** tries each missed target or error once per click and
keeps the lower measured gap. Both commands use the time left from
the original 60 seconds. Each attempt trains from scratch.
**Run again** starts a new comparison.

### Compare two saved flop reports

1. Run the [Shove example](#browse-flops) to the end. Choose **Next**
   twice for **OOP All-in 10**, then **Save report…**. Name it `First`
   and press **Return**.
2. Save any Study work you want to keep. Choose **Edit picks → Open**
   beside `2c 3d 4h`. This replaces Study. Choose **Show setup** if needed.
   In **Out of position · first**, change `AsAd,KhKc:0.5` to `AsAd,KhKc` to
   give kings full weight.
3. Choose **Library → Flop reports → Copy Study → Compare → Run comparison**.
   Keep the same picks. Choose **Next** twice and save as `Second`.
4. Choose **Edit picks → Saved reports → Reopen** beside `First` (A).
   Choose **Compare saved report → Compare** beside `Second` (B).
   Read **Call 10**. Check both inputs under **Ranges & rules**.

Compare the same decision with matching pot, stacks and betting rules
through the river.
Only shared flops that reach this decision and meet both gap targets
count. Four qualify here. Select a row to check its reach, gap or exclusion.

- **Reached deals** weights each flop by its chance times the chance of
  seeing the shove there, separately in each report. Calls rise from
  0.820% to 1.149%. The change of **+0.329 percentage points** combines
  +0.503 from changes in play on each flop and −0.174 from a different
  mix of flops facing the shove.
- **Each board once** gives every qualifying flop equal weight. Calls
  average about 50% because two flops see near-certain calls but almost
  no shoves. **B − A** is +0.214 points here.

Changes use unrounded rates. They measure frequency. A small shift can
reflect solver noise, especially on rare lines. The gap covers the whole game.

### Inspect one flop

1. In the [Shove example](#browse-flops) at **OOP All-in 10**, choose
   **Inspect** on `2c 3d 4h`. Or press **I** to focus the first board,
   **Tab** to move and **Return** to inspect. IP has paid 0 bb and
   needs 10 more to call into 20. **Range EV** counts from flop start.
   On a raised line, subtract what you paid on this street. A bet of
   6 followed by a raise to 13.26 leaves 7.26 bb to call.
2. **Chance × reach** is the share of all deals with both this flop and
   this shove. Divide **0.0023415%** by **0.0035017%** across all complete
   flops here. This board supplies about **66.87%** of the weighted mix.
3. Choose **Edit & re-solve…**. Change **Starting stack** to `12` bb and
   choose **Check change**. A 10 bb bet is no longer all-in. **Cancel**
   keeps Study intact. **Solve from flop start** replaces Study with a
   fresh solve of the edited copy. The comparison stays unchanged.

For the original setup, **Open in Study** solves the board again at the
selected line. **Esc** returns from inspection to the report.

### Practice a flop line

1. Choose **Library → Flop reports → Compare → Run comparison** with
   the default **Shove example**. Choose **Next** twice. The first stop
   after **OOP Check** has only one move. At **OOP All-in 10**, choose
   **Practice line**. You’ve paid 0 bb. Calling adds 10 bb to a 20 bb
   pot, making 30 bb.
2. Choose **5 deals**. Press **1** to fold or **2** to call. Check
   **Pay 10 bb now** against the EV cost. With `Ts Td` on `2c 3d 4h`,
   folding is worth 0 bb and calling is worth **−7.3620 bb** from flop
   start. The difference, **7.3620 bb**, is the expected loss for
   calling. Press **N** for the next deal.
3. **See results** totals the costs against each hand’s best measured move
   and shows the average. **Finish** or **Esc** returns to the report.
   The drill uses stored action values and leaves Practice history unchanged.

For **All eligible flops**, four boards met the target, giving six
board–hand pairs. The fifth board is blocked.
**Reached weight** counts the share of all deals that
reach this shove on the qualifying boards, **0.0035017%**. The drill
draws only from that pool. Deals can repeat.

- **Board** is the flop’s share of draws. Divide its chance times its
  line reach by the reached weight. For `2c 3d 4h` that’s **66.87%**.
- **Board + hand** is the chance of drawing that flop with those tens,
  **66.28%**. Both ranges, earlier moves and card removal count.
- **Mix** is how often the model takes each action with those cards.

To focus on flops with three different suits, return to the same shove.
Choose **Suits → View** beside **Rainbow**, then **Practice line**.
The default still includes all eligible flops. Choose **Rainbow only**
before **5 deals**. Two of the three rainbow boards qualify, giving
four board–hand pairs. The draw percentages now use only those pairs.

### Suggest boards

In **Library → Flop reports**, **Shove example** resets the list to five
boards. Press **S** for **Suggest boards**. Preview up to 12 additions,
then press **Enter** for **Add picks**.
The original five stay, including the blocked board. Adding 12 brings
the list to 17 of 32 and covers **0.0844126%** of all deals. Press **U**
for **Undo picks** to remove the last batch. **Esc** cancels a preview.

Try **Rainbow** under **Suit pattern** and suggest again. The filter
limits new suggestions and keeps your picks. Changing filters or editing
the list manually clears undo. Suggestions favor varied ranks and textures.
Chance accounts for exact suits and card removal across all 22,100 flops.
A varied set cannot represent the whole game.
You can also [compare boards in Rust](#count-flops-before-betting).

## Read the equity graph

1. Choose **Library → Catch a bluff → River start → Compare ranges**.
   The in-position player (IP) holds queens with **50%** showdown equity.
2. Choose **Close → Bet 10 bb → Compare ranges**. IP equity falls to about
   **33.34%** because kings bet more often than threes. Equity counts
   half of ties and assumes no more betting.
3. Hover to preview, then click the graph to pin a point. **Home** jumps
   to the weakest hands and **End** to the strongest. The horizontal
   axis, **Cumulative deal share**, gives each hand its share of legal
   deals at this decision. At 25%, you’ve covered the weakest quarter
   of each range by deal probability.
4. Choose the **25 to <50%** interval, then **IP**. Select `QsQh` in
   the list and choose **Show IP QsQh in Study**. You can open a hand
   for the player whose turn it is.

## Compare ranges

What changes when one player holds an ace the other player needs?

1. Choose **Home → Open example** on a fresh launch. If you’ve already
   opened Study, choose **Resume Study** or **Continue draft**, then
   **Show setup** if needed and **Example**. Keep the 12 bb pot, 36 bb
   stack, bets of 50% and 100% of the pot, and 0.1% target gap.
2. Set the board to `Qs 9h 4d 2c 6s`. Under **Out of position** (OOP),
   enter `AsAd,KhKc:0.5`. Under **In position** (IP), enter `AsAh,TsTd:0.5`.
   Choose **Solve spot** and select **AA** at **River start**.
3. Check **Deal share**. The shared ace of spades rules out `AsAd` against
   `AsAh`. That leaves `AsAd` against tens (weight 0.5) and kings against
   either hand (0.5 + 0.25). So `AsAd` accounts for **0.5 / 1.25 = 40%**
   of legal deals.
4. Choose **Bet 12 bb → Compare ranges → Hands & blockers**. Select
   `AsAd` on the OOP side.
   In the **Call 12** row, compare **All deals** (3.9841%) with
   **Given AsAd** (0.0075%). Only the tens can face those aces.
   The mix changes because of which hands remain possible. IP still
   plays each hand without seeing OOP’s cards.

This bet occurs on about 0.23% of deals in the example. Frequencies on
rare lines can vary with the target gap. Study averages and Practice
deals account for card removal and both players’ actions.

## Deal a river in Study

1. Open **Library → Play a draw**. On `Qh 9h 4d 2c`, the first player
   (out of position, OOP) has already checked. Choose **Deal river · 12 bb**
   under **Check** to check back as the second player (in position, IP).
2. Pick the ace of spades (`As`). The preview shows a 12 bb pot, 36 bb
   behind, 53 combinations for OOP and 67 for IP. The ranges reflect how
   often each hand checked. The new card removes hands containing it.
3. Choose **Solve river**. This starts a fresh game with those ranges.
   Its strategy can differ from the river play in the original turn solve.
   Choose **Back to turn** to try another card.

Deal after a check-through or a call on the flop or turn, with chips left
to bet. The solve must meet its target and the card must leave a possible
deal. A fold or a called all-in ends the betting.

### When Compact cannot preserve the hand weights

Try **Ready cash → Raised pot → After the flop → Open in Study**.
On `As 7d 2c 4h`, choose **Check**, then **Deal river · 10 bb** under
the other player’s **Check**. Pick `Qd`. Some hands now have much
smaller weights than others. Compact cannot keep the required precision.

If the Native estimate fits, review the memory limit and choose
**Solve with Native**. This starts a fresh river solve with the reached
ranges, 10 bb in the pot and 15 bb behind. **Back to turn** restores
the original line. Selecting a card alone starts no solve.

### Compare blockers

1. From **Home → Ready cash**, choose **Limped pot → After the turn →
   Open in Study**. Open **Compare ranges → Hands & blockers → Compare blockers**.
2. Keep **Bet 3 bb**. Enter `9d4s` for A and `9h4s` for B. The board and
   every saved strategy stay fixed. Your two cards change which hands
   the other player can hold.
3. With the diamond the other player bets **19.27%** of the time.
   With the heart the frequency rises to **19.50%**. The difference
   is **+0.23 percentage points**. Choose **One pair** to see how often
   those hands remain and how often they bet.

High cards contribute +0.39 points to the change. One pair contributes
−0.12 points. Other groups account for the rest. Choose **Swap** to
reverse the comparison or **Check** to study the other action.
A card already on the board cannot be in either hand.

## Compare cards

1. Open **Library → Play a draw**. Choose **Deal river** under **Check**,
   then **Explore cards → Compare cards**. The turn checked through.
   Each tile shows the change from average showdown equity for the
   player out of position (OOP), in percentage points (pp).
2. Select the ace of spades (`As`) and choose **Pin card**. Select the
   king of spades (`Ks`). In this example OOP equity drops from 67.42%
   to 43.88%. The detail shows **−23.54 pp** against the pin. The grid
   still compares every card with the average, weighted by deal chance.
   **Clear pin** restores the comparison with the average.
3. Equity assumes no more bets. Choose **Solve all** to allow river betting
   and compare expected values (EV) in bb. **Quick pass** uses a smaller
   iteration budget when available. Only cards that meet the target
   contribute EVs. Check the percentage beside **EV on** for the share
   of deals covered.

The strategy report runs fresh **Native** solves using the ranges after
the actions. **Choose Ks → Solve river** solves that card using the
[solver selected in Study](#choose-a-study-solver). To compare turns,
open **Library → Push or check**, check twice and choose
**Explore cards → Compare cards**.

### Compare one decision across cards

1. In **Library → Play a draw**, choose **Deal river** under **Check**,
   then **Decision report → Bet 6**. Both players checked the turn.
   Compare replies to a 6 bb river bet into 12.
2. Choose **Exact hand**, enter `ThJh` and select **Compare all cards**.
   Select **Call 6**, then the ace of spades. In our run all 48 fresh
   Native solves met the 0.1% target. This hand called **2.0%** on `As`
   versus **33.7%** across rivers, weighted by how often this hand
   faces the bet. The jack and ten of hearts are unavailable.
3. Read **Joint chance** from the turn check-through. Multiply the chance
   of `As` (2.119%) by the chance of the bet on that card (35.436%) and
   this hand’s share after the bet (0.0002811%). Only about **0.0000021%**
   of deals reach all three together. The target covers each river game
   as a whole. It gives no accuracy guarantee for such a rare call.
4. Choose **Solve at decision**. Study solves the river afresh with
   both remaining ranges (53 OOP and 67 IP combinations), then follows
   **OOP Bet 6**. Look for **JTs** with both hearts above the action values.
   The exact hand sets the highlight without narrowing either range.
5. Choose **Back to turn** to return to the report. **Choose As → Solve river**
   runs the same setup from **River start**, before the bet.

Only cards at target contribute to the mix. **Solve at decision** needs
a completed card and a turn solve at target. Study uses your selected
solver, so its results can differ from the report.

## Count a draw once

In **Equity → Hold’em**, enter board `7h 8h 2s`, first range `9hTh` and
second range `AcAd`. Choose **Calculate equity → Breakdown**. Select a
made hand and a combination to see its best five cards and draws.

Any six or jack makes a straight (8 cards). Nine hearts make a flush.
The `6h` and `Jh` do both, so **8 + 9 − 2 = 15** distinct next cards.
These completions ignore the opponent’s cards and can still lose.
Equity uses both ranges and all legal runouts, splitting ties. Here the
first hand has 56.26% equity.

## Read recorded results

Choose **Home → Review hands → Results** with the three sample hands.
If you need to restore them, **Examples** replaces the current list.
The running net ends at **−$1.95** but **+16.5 bb**. Why?

| Hand | Big blind | Net in dollars | Net in big blinds |
| --- | ---: | ---: | ---: |
| #101 | $0.10 | +$2.85 | +28.5 |
| #102 | $0.10 | −$0.30 | −3 |
| #103 | $0.50 | −$4.50 | −9 |

Losing nine blinds at the higher stakes costs more dollars than the
first two hands earned. **Results** subtracts what you put in after
returns from what you collected. It counts the hands that match your
filter and converts each net using that hand’s big blind. **Session**
estimates EV loss from your chosen ranges.

**Whole table rake** and **Table jackpot fees** describe charges for the
whole pot. The jackpot amount appears only when a fee is present. Your
net already reflects your payout after these charges.

Select **#103** in the chart or list to replay it. Choose **Reveal result**
to see who collected the pot. Unreported opponent cards stay unknown.

At decision 5 of 5, keep the sample ranges and choose **Grade decision**.
**You folded** identifies the recorded move. **Model EV loss** estimates
9.184 bb because calling had the highest average return in this model.
The hand’s recorded loss was $4.50. **Try this decision** lets you choose
again with the grade hidden. In a small window, follow **Scroll for model
details** if it appears. Scroll over the grade or press **Page Down** with
**Grade decision** focused. **Page Up** returns to the top.

## Grade an Open Hand History

1. In a fresh **Review**, drop [river.ohh](../examples/river.ohh) from
   the examples folder. Or copy the file’s text and choose **Import hands →
   Open Hand History → Paste → Load hands**. In **Preview hands**, check
   for one new hand and choose **Open hands**.
2. Choose **River**. In this fictional hand you hold `As Ad` in position.
   Moss bet $0.25 into $1.00. The pot is now 12.5 bb and calling costs
   2.5 bb. You raised to 7.5 bb. What might calling have earned?
3. Under **River ranges**, enter `KK,JJ` for **OOP · first** and `AA,QQ`
   for **IP · second**. These are assumptions about the hands each player
   could hold at the start of the river. Choose **Grade decision**.
4. Read **You raised to 7.5 bb** (EV −1.039 bb) and **Best · Call 2.5 bb**
   (EV +2.037 bb). **Model EV loss** is the difference, **3.076 bb**.
   These averages count from the start of the river without rake.
   Changing the ranges can change the answer. **Target met** shows a
   gap of 0.094% of the starting pot across the game. Treat a missed
   target as provisional.
5. Choose **Results**. In the recorded hand you collected $2.45 after
   rake and put in $1.25. You won **$1.20** even though calling earned
   more on average in the model. Choose **Close** to return.

Mac Review accepts Open Hand History (OHH) 1.4.9 for USD no-limit
Hold’em cash with 2–10 dealt players, an occupied button, full small
and big blinds, one board and one pot. Use one wrapped `{"ohh": …}`
object per hand and a blank line between hands, up to 1,024 records per
file. A `Raise` amount is the extra payment. Here the button posts $0.05
and adds $0.25 to reach $0.30. Antes, extra drops, cashouts, short
blind posts and side pots are unsupported.

- With two players dealt in, a full blind can use a player’s last chips.
  At a larger table, an all-in needs a street that **began** with just
  two players left, both with chips and equal contributions so far.
  A third player folding on that street comes too late.
- To **Grade decision**, pick a postflop street that **started** with
  just you and one opponent. If the third player folds on the flop,
  try the turn. You need your dealt cards and must supply both ranges
  as of the street’s start. Review never infers them. In hands dealt
  to more than two players, grading stops at a wager that reaches or
  exceeds the smaller starting stack for that street.

For example, six players were dealt in at $0.50/$1 and two reach the
river with $14 in the pot. One bets $10 and the other calls with their
last $3. Choose **River** and use **Step forward** to follow the money.
The pot reaches 27 bb. **Returned +7 bb** leaves $20 before rake.
This finish is replay only. You can still grade an eligible earlier
decision. For a short call that creates a side pot, try
[Train turn](#train-a-three-way-turn).

Hover over a row for the full network, site and game number. Together
they identify a hand. Case and leading zeros count. Drop the file again
to see a repeat. A changed export with the same identity is a conflict,
even if only metadata changed. WSolver ignores formatting whitespace
outside JSON strings. Only the first valid copy can play. A rejected
hand leaves its identity available for a later valid copy.

Choose **Keep current list** to cancel. To return after quitting, choose
**Saved copies**, name the view and choose **Save copy**. Reopen it with
**Review → Saved copies → Open → Open copy** in this version. The
[unencrypted local copy](#save-a-week-in-review) includes the full list
and your notes. Select **Include queue** to
[keep questions and ranges](#resume-a-saved-queue). Grades stay in memory.

**OHH · 2 seats only** copies accept only heads-up hands. **OHH · older
rules** copies allow larger tables but require two dealt players for
all-ins. Editing and saving again keeps those rules so a newly eligible
hand with the same ID can’t take another hand’s notes or bookmark.
You can’t append a new import to either list. Save your edits, import
the original file and choose **Replace… → Replace list** to use today’s
rules, or **Keep current list** to cancel. Older builds may reject newer copies.

## Try an ACR hand

Choose **Review → Import hands → English text → Try an ACR hand** before
you paste anything. The lesson reads [a fictional hand](../examples/acr.txt)
and leaves your own list and results alone. Use **1** to fold and **2** to call.

Five players were dealt in. Two reached the river. Your three kings
beat three eights and lose to three aces. Suppose the bettor has eights
15% of the time. The bet is $3.50 into $3.35. You can call only $0.70,
so $2.80 goes back. You play for **$4.75**, including your call.

| Assumption | Win payout | Wins needed to break even | Average for calling |
| --- | ---: | ---: | ---: |
| No rake | $4.75 | $0.70 ÷ $4.75 = 14.74% | +1.25¢ |
| 5% rake capped at $1 | $4.51 | $0.70 ÷ $4.51 = 15.52% | −2.35¢ |

Choose **Try with rake**, answer again, then **Edit assumptions**.
Change **Opponent hands at this bet** to `8h8d` and choose **Compare prices**.
Now you always win. Calling earns $4.05 before rake or $3.81 with the
fee. These two prices use a made-up range and fee rule. They say
nothing about the room’s fee schedule or the actual winning hand.

### Open an ACR export

In the [ACR desktop client](https://faq.acrpoker.eu/gameplay/tables-features/how-do-i-export-my-hand-histories/),
choose where to save hand histories in Settings. Use an English text
export. [PokerTracker’s WPN guide](https://docs.pokertracker.com/pt4/site-configuration/winning-poker-network-configuration-guide-wpn/)
also describes the language setting. WSolver reads only files you drop
or text you paste.

1. In **Review**, drop a complete file or paste it in **Import hands → English text**
   and choose **Load hands**. Check **Preview hands**. **Keep current list**
   cancels. [Adding and replacing](#combine-hand-histories) have different
   effects on tags and grades.
2. For a practice file, drop [acr.txt](../examples/acr.txt) into a fresh
   Review and choose **Open hands**. This route counts the hand in
   **Results**. Keep it separate from your own play.
3. Choose **River → Step forward → Compare river price**. Enter
   `AsAd:0.85,8h8d:0.15`, `5` and `1` for the lesson’s prices. Press
   **Esc**. Another **Step forward** shows the return.
4. **Reveal result** shows what happened. The $4.75 pot paid $4.52.
   Rake was $0.19 and the jackpot fee was $0.04. Both were already taken
   out. The player with kings paid in $2.20 and collected nothing.

Supported files start with a numeric `Hand #`, `Holdem(No Limit)`,
USD blinds and a UTC timestamp. Use a 2–9 seat table, occupied button,
full blinds, one board and one pot. A seat marked as sitting out or
waiting for the big blind can be skipped. A raise reports the amount paid
now and the new total. At showdown every remaining player must show.
Side pots, cashouts and tournaments are unsupported. A failed hand
stays out of results. If the entire import fails, check the file and
line shown in the preview.

For an all-in at a larger table, two players must start the street with
chips left and equal contributions. A [final river price](#compare-a-river-call-after-rake)
is available even if more players were dealt in. All-in solver grades
still require two dealt players. Replay can include an earlier eligible
decision. Supply your own ranges to analyze it.

`wsolver replay examples/acr.txt` reads the same file. The summary’s
total is net. For this hand the output in cents is `total_pot` 475,
`rake` 19, `jackpot_fee` 4 and `hero_net` −220. A zero jackpot fee is
omitted. Running rake figures can include both fees. They never count
as additional payments.

## Combine hand histories

1. In a fresh **Review**, drop [replay.txt](../examples/replay.txt) from
   the examples folder. This opens three hands as your own list.
2. Drop the same file and [pokercraft.txt](../examples/pokercraft.txt)
   together. **Preview hands** shows **1 new**, **3 repeats**, **0 conflicts**
   and **0 rejected**. Choose **Add new hands**. The fourth hand is
   `#HD9000000103`. Your notes, grades and queue stay in place.
3. To [keep an unencrypted copy](#keep-review-notes-and-tags) on this Mac,
   choose **Saved copies**, name it `Two rooms` and choose **Save copy**.
   After restarting, use **Review → Saved copies → Open → Open copy**.

For pasted English histories, choose **Import hands → English text**,
paste [complete hands](#replay-a-history-and-review-a-choice) and choose
**Load hands**. Keep English and OHH in separate lists. Use the `.ohh`
extension for OHH drops. Drop up to six regular UTF-8 files together.
Each paste, drop and combined list must fit in 1 MiB. All input bytes
count toward the import limit, including rejected hands and repeats.

When you add hands, the first playable hand per ID wins, starting with
your list. In English histories, numeric IDs ignore leading zeros.
PokerCraft prefixes count. ACR uses its own prefix. For example,
`#ACR101` and `#101` can coexist. Search by the full ID including the prefix.
A matching ID with the same text is a repeat. Different text is a conflict.

**Replace… → Replace list** clears the old list, unsaved marks, grades and
queue. For multiple files it keeps the first playable hand per incoming ID
in file order. Opening a single file keeps its errors and duplicates for
inspection. Bundled examples stay separate.

## Keep Review notes and tags

1. In **Review**, select sample **#103**. Open **Notes & tags**, type
   `Check the price` in **Private note**, select **Revisit** and choose
   **Apply to hand**. You can combine tags or name your own.
2. Choose **Filter → Any hand → Marked → Apply**. Only #103 appears.
   Replacing the list or quitting clears unsaved marks.

### Save a week in Review

1. [Mark and filter](#keep-review-notes-and-tags) sample **#103**. Choose
   **Review → Dates**. Keep `2026-01-01` in **From**, leave **Through**
   blank and choose **Apply dates** for January 1–7.
2. Choose **River → Next** to reach decision 5 of 5. Open **Saved copies**,
   enter `January week` and choose **Save copy**.
3. After restarting, choose **Review → Saved copies**. Choose **Open**
   beside `January week`, then **Open copy**. You return to the same step
   with your filters, note and tag. **Clear** shows all three hands.

Review uses the first date printed in an English header or the UTC date
in OHH. A blank end covers seven calendar days. An explicit end includes
that day. A date range hides undated hands. **All dates** includes them.

Each copy keeps the entire original text of the list, including
filtered-out hands, hidden cards and rejected rows. Hands skipped during
Add stay out. The eight slots hold up to 4 MiB each, unencrypted in
`~/Library/Application Support/WSolver/Review`. Save a new copy for later
edits. You can [include the queue](#resume-a-saved-queue) with its
ranges and time limit. Opening a copy replaces the list and clears
unsaved marks, the previous queue and grades. **Remove → Remove copy**
deletes the file and leaves the open list intact.

### Recover an older Review copy

If **Saved copies → Open → Open copy** asks **Recover this saved copy?**,
a payout conflicts with the cards shown. Use **Previous** and **Next**
when available. Read the reason, tags and note for each rejected hand.
Select and copy any note you need before continuing. **Cancel** keeps
your current list.

**Open saved view** keeps the usable filter and replay step. If the
filter matches different hands or the bookmark points into a rejected
hand, **Open all hands** opens the full list. Rejected hands stay out
of results and grades.

Keep the original copy to read those notes again. A new copy keeps
the full hand text but saves notes and tags only on playable hands.

## Review a PokerCraft hand

1. Drop [pokercraft.txt](../examples/pokercraft.txt) onto **Review**.
   Search for `#HD9000000103` and select the hand. You can also search
   by a full `#RC` ID or by digits.
2. Choose **River → Next**. Hero called 3 bb with three queens. The pot
   held 9 bb before the call.
   Try `QQ` for OOP and `AA,AJ` for IP under **River starting ranges**.
   Choose **Grade decision** to compare the call with a fold or raise
   under those assumptions, without rake.
3. Choose **Reveal result**. Hero’s recorded net was **+$0.54** after
   $0.06 rake. Imports stay in memory unless you
   [save a copy](#keep-review-notes-and-tags).

### Price a preflop decision

1. Drop [pokercraft.txt](../examples/pokercraft.txt) onto **Review**.
   Choose **Preflop** and press **Step forward** three times to reach
   your call with `Qc Qd`. **Next** skips to postflop. You’ve posted
   $0.10. Mint raised to $0.30. **Call 2 bb** and **Paid now $0.20**
   describe the same payment into a $0.40 pot.
2. Open **Preflop model**. Keep `*` for both starting ranges (all hands)
   and choose **Price decision**. In this run, **Call · Recorded**
   had an estimated net EV of **+1.561 ± 0.220 bb** from before the blinds.
   Folding leaves you down 1 bb. **vs recorded** compares each move
   with your call on the same fresh deals.

Use a [supported cash history](#replay-a-history-and-review-a-choice)
with a unique hand ID, two starting players, the button posting the
small blind, two full blinds and no ante. Pick your own action and
include your exact cards in your range. The model allows limps, legal
shoves and up to three raises within 256 betting nodes. It keeps raise
totals through your move. Missing first and second sizes default to
three times the previous price where legal. Here you can raise to $0.90 or shove for $10.

Earlier actions determine how much each deal counts. The model samples
unseen cards and checks down after preflop, ignoring rake and later
history. It gives no grade or ranking. One standard error (**SE**) covers sampling only.
Range assumptions and training errors can have a larger effect.

With 524,288 attempts each for training and fresh deals, 373 fresh deals
held these queens, giving 135.6 effective deals after weighting. A price
requires the line to occur in training, at least 30 training samples
with opponent reach, 30 effective fresh deals and no reliance on
untrained play. **Back to Review** leaves Study unchanged.

### Study this flop

Start with a hand dealt heads-up. After
[pricing the queens call](#price-a-preflop-decision), choose
**Study this flop**. On `Qs 7h 3s` the pot is $0.60 (6 bb) with 97 bb
effective. With `*` on each side, 1,176 hands per player remain after
card removal. You act first as the big blind. The model estimates that
the raise and call occur on about **6.482%** of deals given this flop.
**How we weight the hands** shows which pairs can reach the flop.
WSolver multiplies each starting weight by that player’s estimated
action frequencies, scales each side’s largest weight to 1 and pairs
hands without reusing cards.

**Standard budget** starts with one worker, 128 MiB and 10 seconds.
**Larger budget** allows up to eight workers, 2,048 MiB and 60 seconds.
Choose **8 GiB local** for up to 8,192 MiB with the same eight-worker
and 60-second limits. This sets a ceiling. A 40 MiB study still needs
about 40 MiB of solver storage.
The preview proposes the broadest betting menu that fits until you
choose one yourself. Your menu then stays selected even if it exceeds
the new budget. Estimates include reports. Leave room for the app and
system.

On Apple silicon, keep **Flop and turn** under **Standard budget** and
choose **Use 8 workers** if offered. The estimate rises from 36.8 to
39.2 MiB here. The memory and time limits stay the same. **Restore 1
worker** undoes the choice. Switching menus or budgets also resets it.

The offer requires eight available workers and at least 1,000
reached hands per side. The solver must be able to split the
turn work and fit both the report and live estimates within Standard.
The table shows the original budget choices.

| Betting menu | Standard budget | Larger budget |
| --- | ---: | ---: |
| **All streets** | 1,556.3 MiB · over limit | 1,560.2 MiB |
| **Flop and turn** | 36.8 MiB | 39.2 MiB |
| **Flop only** | 26.2 MiB | 27.1 MiB |

1. Try **All streets**. It exceeds Standard and blocks replacement.
   Choose **Larger budget** to keep it or pick **Flop and turn** to
   stay within Standard. All menus deal every legal turn and river.
   Streets without bets check through, which can change the best flop move.
2. **Back to price** leaves Study untouched. If the menu fits,
   **Replace Study** ends live analysis, clears unsaved Study work and
   opens an editable draft. Review keeps your price.
3. Check **Advanced sizes** and **Solve settings**. This Compact Stock
   setup uses half-pot bets, no raises and no rake. Bets reaching 95%
   of the stack go all-in. Choose **Solve spot** when ready.
   All three budgets aim for a 0.1% gap in up to 500 rounds. More workers
   can use more memory and still miss the goal. Treat misses as provisional.

For a smaller exercise, repeat **Preflop model → Price decision** with
`AA,AJ` for the opponent and `QQ` for you. **All streets** now fits the
standard budget. Changing ranges changes the model. The sampled preflop
price still assumes both players check down.

Solutions with a budget above 1,536 MiB stay local. To [share a solution](#export-a-saved-solution-on-mac),
use a setup that fits at 1,536 MiB or less and solve again.

The recorded line must fit the preflop menu and reach the flop without
a fold or all-in. If a size is missing, try pricing a later decision.
The model needs training support and a compatible pair with positive
weight. Rare lines can be uncertain even when the draft fits.

#### Supply ranges from a multi-seat hand

In **Review**, open a hand where two players reached the flop after
another player folded. Choose **Study flop ranges**. Enter your
estimates for the two live players. **128 MiB** suits a first preview.
Choose **8 GiB local → Preview Study** if you plan to add more bets
in Study. Check the pot, remaining stack and compatible hands.
**Replace Study** transfers the draft and its budget. Only **Solve
spot** starts training.

This exercise pairs your two ranges after removing the flop. It does
not model which cards the other seats folded. The pot includes their
contributions.

## Compare a river call after rake

In **Review → Import hands**, paste this fictional PokerStars hand and choose
**Load hands → River → Compare river price**.

<details>
<summary>Copy the queens hand</summary>

```text
PokerStars Hand #7001: Hold'em No Limit ($0.50/$1 USD) - 2026/01/01 13:00:00 ET
Table 'River' 2-max Seat #2 is the button
Seat 1: Ash ($15 in chips)
Seat 2: Hero ($15 in chips)
Hero: posts small blind $0.50
Ash: posts big blind $1
*** HOLE CARDS ***
Dealt to Hero [Qc Qd]
Hero: raises $4 to $5
Ash: calls $4
*** FLOP *** [Ah Kd 7c]
Ash: checks
Hero: checks
*** TURN *** [Ah Kd 7c] [2s]
Ash: checks
Hero: checks
*** RIVER *** [Ah Kd 7c 2s] [3h]
Ash: bets $10 and is all-in
Hero: calls $10 and is all-in
*** SHOW DOWN ***
Ash: shows [Tc Td] (a pair of Tens)
Hero: shows [Qc Qd] (a pair of Queens)
Hero collected $29 from pot
*** SUMMARY ***
Total pot $30 | Rake $1
Board [Ah Kd 7c 2s 3h]
```

</details>

1. With `Qc Qd` on `Ah Kd 7c 2s 3h`, you face a $10 all-in into $20.
   Enter `KcKs:0.66,TcTd:0.34` for the opponent, `5` for **Rake rate (%)**
   and `1.00` for **Cap (USD)**. Choose **Compare prices**.
2. You beat only the tens, worth 34% of this range. Folding is worth $0
   from here. Without rake the call earns 34% × $30 − $10 = **+$0.20**.
   The $1 cap leaves $29 to win, so the call earns **−$0.14**.
3. Press **Esc**, then **Reveal result** to see the recorded $29 collection
   and $1 rake. The comparison uses your range and fee rule. It ignores
   the showdown and actual settlement and leaves your grades unchanged.

Use a USD cash hand with known blinds and your hole cards. Two players
must start the river with chips left and equal total payments. Chips
from players who folded earlier stay in the pot. Select your own final
river call or fold when you can’t raise. Weight the opponent’s hands at
this bet. Your cards and the board rule out conflicts. The calculation
ignores the recorded result, rake and jackpot fee.

Enter a rate from 0 to 100% with up to two decimal places. WSolver
refunds unmatched chips first, takes the percentage of the contested pot
including the call, rounds to the nearest cent (half to even) and caps
the fee once. No flop means no rake. Ties split the net pot with any odd
cent going to the first remaining seat clockwise after the button. In a
hand dealt heads-up, that seat is the big blind. The hand’s actual
payout can follow a different odd-cent rule.

## Practice a Review decision

1. Open **Review** on the bundled hand **#103**, decision **5 of 5**.
   Keep the example ranges and choose **Practice decision**. With
   **8♥ 8♦**, try **Call 9 bb** into 27 bb. In this model the call earns
   about 0.092 bb less on average than **Raise to 27 bb**.
2. Choose **Reveal recorded action**. The recorded fold costs 8.857 bb
   against the best move here. A different bet size gets no estimated
   loss in this menu unless the model offers it.
3. Choose **Grade & compare** to grade the recording in Review. With a
   grade already open, choose **Compare models**. On this hand the
   grade favors the call. Practice favors the raise by a small amount.
4. Choose **Check at 0.001%**. Both estimates now favor calling by less
   than 0.005 bb. [See why the leader can change](session-speed.md#check-a-close-choice).
   **Show 0.1%** restores the starter view. The extra check leaves your
   original grade and Session unchanged.

Practice runs a fresh Native solve without rake using your street-start
ranges and only the play before your choice. You can bet half the pot or
raise by half the pot after calling, up to the stack. Earlier wagers
can add sizes. Practice allows up to two raises on this street.
**Grade decision** includes the recorded move when setting sizes and
the raise limit. Here it allows just one raise. **Try this decision**
and Session retries reuse the original grade’s menu and values.

While practice is starting, **Cancel** or **Esc** discards the
pending result. A grade you request after reveal stays in Review even
if you leave the comparison. **Stop check** discards a tighter check.
The current solve finishes in the background before another can start.

## Compare a recorded decision across methods

After **Grade decision**, open **Compare later play**. Start with
**Compare methods → HS-15** for two columns. For a wider comparison
choose **Back to prices → Choose method → All methods**. Select the
move to inspect, then run the missing methods. **Average play** follows
each row’s measured strategy. **Best later play** improves your future
replies against the same opponent. Try **Check all at 0.001%** on
[the pocket eights example](hand-methods.md). The grade stays unchanged.

## Open a graded hand in Study

1. Open **Review**. Start on sample **#103**, decision **5 of 5**.
   If needed, **Examples** restores the samples, replacing your hand list
   and clearing the queue. Keep the ranges `88,77,66,55` and `Q8s,KJs,AJs`.
   Choose **Grade decision**. The estimated EV loss for folding is **9.184 bb**.
2. Choose **Open in Study → Replace Study**. This discards unsaved Study
   edits and solves again with those ranges and no rake. After your check
   and the opponent’s 9 bb bet, Study selects **8♥ 8♦** (`8h8d`).
3. Choose **Explain hand**. Calling 9 bb into 27 bb makes a 36 bb pot.
   You need **25%** equity to break even. Against this betting range you have
   **50.510%** showdown equity. The model calls **88.789%** of the time.
   **Call vs fold** estimates **+9.18376 bb** on average in this spot.

**Solve spot** starts a new solve without the selection from Review.
Check the suits above the actions before comparing values. Review keeps
the grade and [session queue](#review-a-session) in memory. Names and the
hand record stay in Review. **Study unavailable** explains any mismatch
in the betting line or prices.

## Retry a Practice mistake

1. After [explaining the eights](#open-a-graded-hand-in-study), choose
   **Close → Practice**. Practice draws a random hand at the same
   decision, so you may get different cards. Try **Fold**. If the grade
   isn’t **Lower EV**, choose **Next hand** and try again.
2. In **History**, set **All streets** to **River**, **All positions** to
   **Out of position** and **All grades** to **Lower EV**. Choose
   **Largest loss**. Totals and averages follow the filters. If the list
   is empty, **Reset filters** shows answers of every grade.
3. At the same decision in the original solve, choose **Retry** to play
   the same cards with the answer hidden. After answering, use **History →
   Reset filters** to see both attempts.

### Retry saved

After changing spots or reopening the app, choose **Practice → History →
Answers**. Look for **Retry saved** beside a **Lower EV** river answer.
Play the original hand blind, compare your choice with the recorded
prices, then choose **Try again** or **Back to history**. This uses no
new solve and leaves your saved answer and session totals alone.

You need details for a reached river decision with two to five priced
moves, no rake or locks, a solve that met its target and a loss over
0.01 bb. Other past answers are **Review only**. To retry after quitting,
[save details](#save-practice-history) first. Summaries lack action prices.

## Save Practice history

On a fresh install, **Practice → History** keeps answers in memory until
you quit. It keeps the latest 200, counting retries separately. Filters
hide rows without excluding them from saves or deletion. **Reset session**
leaves History intact.

- **Save on Mac → Enable saving** keeps summaries of current and future
  answers. Each includes the board, your cards, position, choice and
  grade with any recorded loss.
- **Save details → Enable details** also keeps the betting line and its
  reach, starting pot and stack, each action’s frequency, EV and loss,
  your selection, solve method, lock status, gap and target. You can
  choose this directly or upgrade summaries. Earlier answers that only
  have a **Summary** stay that way.

Both options write an unencrypted file at
`~/Library/Application Support/WSolver/practice.json`. Saving continues
in the chosen mode when you reopen. No names, ranges, range scores or
full solves are included. Anyone who can read the file can see your
cards and choices. Reopen **Details** to review the original prices or
use [Retry saved](#retry-saved) on eligible river mistakes.

Older releases that support only summaries can’t read a details file.
Before going back, choose **Summaries only → Keep summaries**. This removes
details from the file. They stay in the current window until you close it
or clear History.

**Stop saving → Stop and delete** deletes the file and keeps the list in
this window. **Clear history → Clear answers** also clears the list and
stops saving. Session totals stay the same.

## Review a whole hand

1. In a fresh **Review**, select **#103** in **Examples**. With an empty
   queue, choose **Session → Whole hand → Use example**. The preflop
   raise stays ungraded. Five decisions are ready.
2. Read the ranges from left to right, out of position then in position.
   The flop and turn each start with `88` against `KJs`. The river starts
   with `88,77,66,55` against `Q8s,KJs,AJs`. Each street has its own
   assumptions. Editing the flop leaves the turn and river alone.
3. Choose **Add to queue → Grade session**. Look for **5 of 5 graded**.
   Of **11.774 bb** in model EV loss, **2.590 bb** comes from checking
   the turn and **9.184 bb** from folding to the 9 bb river bet.

Each grade uses recorded sizes and half pot, includes later play in
that street’s model and excludes rake.
Rare lines can give unreliable estimates even when the solve meets its
target. For the [recorded result](#read-recorded-results), choose
**Close → Reveal result**. You lost $4.50 (9 bb). The hand history lists
$0.45 in rake for the pot.

## Review a session

In **Review**, use **Examples** if you have replaced the sample hands.
Choose **Session → Load sample queue → Grade session**. With the
[sample ranges](../examples/session.json), three of five requests receive
grades for a total EV loss of **9.229 bb**. One choice is unsupported and one
is a duplicate.

1. Choose **Breakdown → Street**. Two river decisions account for
   9.203 bb (mean 4.601 bb). The turn check accounts for 0.026 bb.
   Only graded choices count, including zero loss. Totals use unrounded
   values. Three choices tell you little about long-term habits.
   Switch to **Position**. The out-of-position grade cost 9.184 bb and
   the two in-position grades cost 0.045 bb together. Under **Rank by**,
   try **Mean per grade** and **Largest loss**. In position, the mean is
   0.022 bb and the largest loss is 0.026 bb. Return to **Total loss**.
2. Choose **Street + action → View** beside **River Fold**. The group
   contains just hand #103. Choose **Retry group** to play it, or
   **Inspect** to see the decision and its saved ranges.
3. With eights facing a 9 bb bet, choose **Call 9 bb**. The model shows
   **9.184 bb less EV loss** than the recorded fold. The [cash result](#read-recorded-results)
   stays at −9 bb. **Try again** lets you experiment. Only the first
   answer counts toward the retry total.
4. Choose **Back to session → All decisions**. **Retry graded** plays
   all three. Both retry modes reuse the original values without rake
   or another solve. **Reset queue → Clear queue** clears requests and grades
   while keeping the hands and any saved copies. **Keep queue** or
   **Escape** returns to the same session.

To find the same decision by action, open **Filter** in Review. Choose
**River → Bet → Fold → Apply**. Only hand #103 matches in the sample.

To [add your own hands](#combine-hand-histories), paste or drop
[supported histories](#replay-a-history-and-review-a-choice) in Review.

Find a heads-up postflop decision, enter both players’ ranges at the
start of that street and choose **Queue decision**. Add up to 32 choices.
**Grade session** starts the solves. To try a larger queue, choose
**1 at a time → Up to 4** before grading. Jobs share a time budget
and reserve up to eight workers and 1,024 MiB of estimated tree memory
in total. Running jobs can finish after you cancel. Editing the queue
clears the breakdown. Grade again after a change. With no grades there
is no total. See [when extra jobs help](session-speed.md).

### Resume a saved queue

Try it once with the three example hands.

1. Choose **Review → Session → Load sample queue**. Set the time
   budget to **5 s**. Choose **Save queue**, name the copy `River practice`
   and press **Enter**. **Back to session** leaves your current work open.
2. Restart WSolver. Choose **Review → Saved copies → Open → Open copy**.
   All five questions return with the five-second budget. Items 3 and 5
   are the same river fold with different assumptions. **Inspect** either
   one to review its ranges. Changing a range affects the selected item
   when you choose **Update queue**.
3. Choose **Grade session** when ready. Opening a copy never starts a
   solve. Saving after grading keeps the questions and omits the answers.
   The sample still has a preflop-only hand and a duplicate. Check the
   coverage before comparing scores.

**Save queue** opens the [local copy](#save-a-week-in-review) dialog
with the queue option checked. Opening **Saved copies** directly leaves
the option off. Both save the entire hand list, including hidden text,
notes, tags, filters and replay step. Including the queue adds the selected
time limit, speed, up to 32 requests and both players’ range text for
each request. Everything in the copy is unencrypted. Save under another
name to keep later edits. Speed settings above one require 0.69 or later.
Older queue copies reopen at one job. Choose **1 at a time** before
saving to keep the queue readable by 0.68.

#### Keep the current hand list

After importing the same hands in a different order, choose **Saved
copies → Queue only**. Read how many questions match and how many moved
in the list. **Use queue** replaces the session and its grades. Your hands,
current filter, replay step and notes stay in place. **Cancel** keeps the
current session. Wait for any running grade to finish before using this
option.

WSolver replays the saved copy and checks each question against the
current list. It checks the hand identity, repeated occurrence, player
cards, stacks and betting line through the choice. A missing hand or a
changed price blocks the whole transfer. Later results do not decide a
match. To work with the original hands instead, **Open** the saved copy
after saving any work you want to keep.

### Decision patterns

Choose **Review → Board report** for [a guided example with pocket
eights](board-report.md). With a fresh queue you can also reach the
report through **Session → Decision patterns**. **By line** follows
the action sequence. **By board** groups public cards by repeated ranks
and suit counts. **By high card** follows the highest rank on each street.

The toolbar shortcut starts with any active Review filter. **Loss filter**
narrows the choices within those hands. Select **All decisions** to clear
it. **Retry report** uses all matching grades across pages. **Details →
Retry graded** uses just that group. To grade an unpriced group, choose
**Details → Add group** and enter or pick a pair of ranges for that street.

1. Choose **Review → Session → Load sample queue → Grade session**, then
   **Breakdown → Decision patterns**. We saw eight opportunities and
   three graded decisions from two hands. **All hands** starts with
   known postflop choices across the loaded hands, including choices
   outside your queue. A pattern matches the betting line since the flop,
   position, big blind and call price in dollars.
2. Choose **Total loss → Details** for **River · OOP · $4.50 to call**.
   The fold in #103 cost **9.184 bb** in this model. Use **Inspect**
   to see the ranges or **Retry graded** to play the choice again.

**Total loss**, **Mean per grade** and **Largest loss** use only grades
that met the target. A dash means no grade. Check coverage before
drawing conclusions. The losses depend on your ranges and modeled
later play. [Results](#read-recorded-results) shows actual cash results.

Choose **Current filter** to follow the Review list. With the sample
hands, try **Review → Filter → River → Apply**, then **Session →
Decision patterns → Current filter**. You’ll see three choices in two
hands. Hand #103 counts twice because you checked and later folded.

**Details** shows why a known choice may be ungraded, such as too many
raises. **Excluded** counts replay errors, repeat hands, unknown heroes
and missing prices separately. **All hands** broadens the view again.

### Reuse Review ranges

1. Start with a fresh **Review** on sample #103, decision 5. Choose
   **Saved ranges**. Check `88,77,66,55` for the player acting first
   (OOP) and `Q8s,KJs,AJs` for the second (IP). Name the pair
   `River eights` and choose **Save pair**.
2. Choose **Apply pair → Grade decision**. Folding costs **9.184 bb** in
   this model. These are your assumptions at the start of the river.
   Applying a pair updates both fields and leaves queued decisions alone.
3. With an empty queue, choose **Filter → River → Bet → Fold → Apply**,
   then **Session → Add matches → Saved ranges**. River is already set.
   Select **River eights → Preview matches**. Check for **1 eligible**
   and **1 selected**. The match is decision 5, the fold in #103.
4. Choose **Add selected → Grade session**. Expect the same 9.184 bb
   loss. Preview alone changes neither the queue nor the saved pair.

Reuse pairs on the same street. Check your seat, exact cards and board
before grading. The unencrypted `Review/ranges.json` file under
`~/Library/Application Support/WSolver` holds up to 16 names with their
streets and both ranges, separate from saved hands.

### Add matching decisions

1. With the sample hands and an empty queue, choose **Review → Filter →
   River → Apply**. Open **Session → Decision patterns → Current filter →
   Add matches**. **Session → Add matches** also uses **River only**.
   Without a street filter you can choose **Flop**, **Turn** or **River**.
2. Enter `88,77,66,55` for **OOP** and `Q8s,KJs,AJs` for **IP**.
   These street-start ranges apply to every selection. WSolver skips
   hand #101 because its cards fall outside the IP range.
3. Keep both decisions from #103 selected. Choose **Add selected**, then
   **Grade session**. The check shows 0.000 bb of modeled EV loss and
   the fold shows 9.184 bb. Recorded winnings stay separate.

With an action filter, replay opens at the first match. **Current filter**
and **Add matches** include every matching choice by your seat on the
selected street. For example, two raises by you on the river can both
match **River → Raise**. Check each row for skipped moves and reasons.
Click an eligible row to change its selection. Already queued decisions
are skipped. Adding clears prior grades, so grade the queue again.
Use **Queue decision** for a hand needing different ranges.

## Compare cash fees

1. Choose **Tools → Cash games → From Study → Turn → Compare**.
   Keep **Stock**, 5% rake and the 1 bb cap. On `Qs 9h 4d 2c`, the pot
   holds 10 bb and each player has 30 bb behind. WSolver trains both
   players from scratch in each column.
2. Read **Range avg** for the whole spot. The out-of-position player
   (OOP) acts first. The in-position player (IP) acts second.

   | Turn example | No rake | Fee rule |
   | --- | ---: | ---: |
   | OOP EV | 6.09758 bb | 5.69567 bb |
   | IP EV | 3.90242 bb | 3.57383 bb |
   | Expected rake | 0 bb | 0.7305 bb |
   | Target met at round | 110 | 120 |

   **Expected rake** averages the fee over all deals and actions.
   Add it to both players’ EVs to get the starting pot. Each player
   can change strategy when the fee changes.
3. Click **Next** three times. OOP checked, IP bet 5 bb and OOP raised
   to 15 bb. IP has already paid 5 bb, so **Call 10** adds 10 bb.
   Type `8c7c` under **Find**. With the fee, folding is worth −5 bb
   and calling is worth about −5.017 bb from the start of the turn.
   **Shift** shows the frequency change in percentage points.

**Next** browses decisions on the starting street. EV includes later
cards and bets. The example offers a half-pot river bet, capped at
the remaining stack.

At a fold or showdown, return any uncalled excess first. Take the fee
once on the starting pot plus matched bets, then split ties. If IP folds
to the raise, the matched pot is 10 + 5 + 5 = 20 bb. The fee is 1 bb.
Calling makes 40 bb, but the cap keeps the fee at 1 bb.

### Try your Study setup

Choose **Copy Study** to take a local copy of the current `f32` draft.
It keeps the board, ranges, sizes and time limit. Play starts at the
street’s first decision without earlier actions or locks. A Compact copy
keeps its method. Native starts on Compact Stock. The comparison stays
in memory and leaves Study unchanged.

Pick the example or copy **before** editing the fee. **Flop**, **Turn**
and **River** restore Stock, 5% and a 1 bb cap. Copying also resets the
fee. Enter 0–100% and a nonnegative cap in bb. A blank cap means
uncapped. Zero in either field disables the fee.

Each run allows 1–100,000 rounds and uses the displayed time limit
(15 seconds in this example). **Limit** accepts 1–8,192 MiB.
**Estimated bytes** covers one solver and both reports. Process memory
can be higher. **Learned bytes** counts the training arrays for one run.

**Gain** measures how much a player could improve by changing strategy
alone. The target uses the mean of both gains as a percentage of the
starting pot. Check each column. **Round limit** or **Time limit**
means the result is provisional. Even **Target met** gives no equilibrium
guarantee with variable rake.

## Compare river fees

Choose **Tools → Cash games → Quick river → Example → Compare**.
In this example only the first player can bet, for the full 10 bb pot.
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
Quick river uses a separate trainer with no raises. Enter up to two
opening bets per player as percentages of the pot, such as `50,100`.
Leave a field blank to check only. Study itself and the `solve` and
`solve-compact` commands omit rake.

## Save a decision facing a raise

1. Open **Library → Catch a bluff**. Choose **Show setup** if needed.
   Change **Pot (bb) at start** to `27` and choose **Advanced sizes**.
   Enter `9bb` in **OOP → Bets** and `40%` in **IP → Raises**. Leave
   the raise cap at 1 and both all-ins off.
2. Choose **Apply → Solve spot → Bet 9 bb → Raise to 27 bb**. Matching
   the bet would make the pot 45 bb. The raise adds 40% of 45, or 18 bb,
   to the 9 bb match. OOP now faces **Call 18 bb** into a 63 bb pot.
3. Before calling, choose **Save spot** and enter a unique name. Leave
   **Include solved results** unchecked and choose **Save**. In **Library**,
   find the name under **Saved spots** and choose **Open**. WSolver runs
   a fresh solve and returns to the same decision.

**River start** returns to the first decision. Editing the setup clears the
line. If the saved line is unavailable, **Solve from start** keeps the setup.

Older simple setups still open. For a setup over the 1 MiB Study limit,
use **Edit copy** to shorten it. An older app may reject the whole archive
after you save a custom sizing menu, a line of actions or a predictor. Back up
`~/Library/Application Support/WSolver/spots.json` before switching versions.
If the file is unreadable, WSolver leaves it unchanged. Restore a valid copy
and choose **Refresh**. Guided lessons remain available. **Delete** asks
for confirmation.

## Reopen a saved solution

1. [Solve the queens lesson](#choose-a-study-solver) with **Compact solver**
   and **Stock**. In Study choose **Save spot**, name it `Queens`, check
   **Include solved results** and choose **Save solution**.
2. In **Library → Saved solutions**, type `Queens` or `Kc Td` in
   **Name or board**. Choose **All streets → River** and **All solvers →
   Compact**. Change **File order** to **Largest pot**. **Reset** clears
   the filters and restores file order.
3. Look for **Compact Stock** and **Bet 10 bb**. The preview shows the
   requested target. Choose **Reopen** for the measured gap and look for
   **Reopened**. Queens still call about half the time. You can try
   **Practice** without solving again.

Native uses v1 snapshots. Compact uses v2 for all nine methods.
Versions before 0.13.0 cannot reopen PCFR+, PDCFR+ or Half results.
Each file stores a street report with the setup. A missed target stays
provisional, including in Practice. **Solve spot** starts fresh because
the report contains no training state.

Since 0.11.0, fresh Native river solves in Study and **What if?** have
priced actions using the reported strategy and double-precision weights.
This corrects missing or inaccurate values when your cards block nearly
every opposing hand. Older saved reports keep their original values.
Choose **Solve spot** to recalculate them. Training and the raw
`solve` command are unchanged.

WSolver keeps up to 16 unencrypted `.wsol` files private to your Mac
account in `~/Library/Application Support/WSolver/Solutions`. Each report
can be up to 8 MiB, plus the setup. Choose **Delete → Delete solution**
to free a slot.

### Export a saved solution on Mac

1. In **Library → Saved solutions**, choose **Export…** beside `Queens`.
   Keep **Poker study** as the study name inside the copy.
2. Click **Choose location…**, pick a local folder and use a new name
   such as `Poker study.wsol`. Click **Export**. WSolver leaves the
   original alone and refuses to replace an existing file.

For a Compact study above the 1,536 MiB sharing limit, export stops
before the location chooser. Lower the budget in **Solve settings**,
check **Estimate**, then solve and save a new solution that fits.

WSolver sets the copy’s save timestamp to zero. Finder can still show
when you made the file. The original name, history, notes and scores
stay behind. Anyone with the unencrypted copy can read the board, both
ranges, sizes, solve settings, saved line and strategy. Check those
details and the folder’s sync settings before sharing.

### Keep a shared decision

To preview a copy, choose **Library → Saved solutions → Review file…**,
select one local `.wsol` export and click **Review**. Use plain ASCII names
and setup text. Review accepts up to 64 KiB of setup, 8 MiB of results
and 8 Native threads. File links and large trees can be refused.
Check the saved decision and any action frequencies. WSolver checks the
file’s structure only. It can’t verify the results or sender. **Back** or
**Esc** returns without adding a solution to Library.

To keep the reviewed result, edit **Library name** and choose **Add to
Library**. If the setup, decision and report already match a saved copy,
WSolver points you to it. Pick a new name if another study uses yours.

The copy keeps its **From file** label after restart. Choose **Review**
to inspect it or **Drill here** for five questions using the supplied
strategy. This private drill leaves Study, scores and Practice history
unchanged. Only local solves can be pinned to Home.

## Set up a different spot

In Study, choose **Show setup** if needed. Click the board or **Pick cards**.
Choose **Clear**, then pick `Ah 7h 2s` in order for a flop. Add `4d` for
the turn or let WSolver draw from the unused cards. Click a card on the
board to remove it. You can also type the board directly into the setup
panel.

For a long range, choose **Edit weights** for that seat. The setup counts
distinct hands with positive weight. The editor shows how many remain
after removing hands that share a board card. Separate hands with commas.
For example, `AsKs:0.5` gives that hand half weight.

Choose **Apply** to use the edit. **Cancel** or **Esc** keeps the original.
Above 32 KiB, **Copy** and **Clear** replace the text field. Copy the
full range before clearing the draft, then paste the revised text and
choose **Apply**. Study inputs together must fit within 1 MiB.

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

Study and Practice cover heads-up no-limit Hold’em from the flop, turn
or river. **Simple** offers one or two bet sizes, half-pot bets on later
streets and no raises. **Advanced sizes** lets each seat use different
bets and up to two raises per street. For bets, `50` or `50%` means half
pot and `9bb` is fixed. Use `geo` on each remaining street to spread an
all-in over equal pot fractions. For raises, `3` or `3x` triples the
opponent’s total, `27bb` sets your total and `40%` uses the pot after calling.
Sizes reaching the threshold (95% of chips behind by default) become all-ins.
Study and Practice allow **up to five actions per decision**. For example,
enter `25,50,75,100` under **Bets** with **Add shove off** for four bets
plus a check. Facing a bet, fold and call leave room for three raise
sizes. An extra all-in uses one of the available choices.

### Save a betting plan

Try a raise before you solve. In **Study**, choose **Show setup** if
needed. Enter `Qs 9h 4d`, a 12 bb pot, 36 bb behind,
`AsAd` out of position (OOP) and `KcKd` in
position (IP). Open **Advanced sizes**. Set the raise cap to 1, conversion
to 95% and **Add shove off** for both seats on every street.

| Street | OOP bets | IP bets | IP raises |
| --- | --- | --- | --- |
| Flop | 50% | 4bb | 50% |
| Turn | blank | 12.5% | blank |
| River | 10% | blank | blank |

1. Clear the fields marked blank and all OOP raises. Choose **Betting plans**,
   name it `Flop pressure` and choose **Save plan → Back to sizes**.
2. Choose **Preview line → Bet to 6 → Raise to 18**. The raise adds
   half the 24 bb pot after matching. **Call to 18** costs just 12 more
   because you already paid 6. Follow the call and **Check**. IP can bet
   6 into 48. These are legal amounts. A solve tells you how often play
   reaches the line. Press **Esc** and **Cancel** to leave the setup alone.
3. Add `2c` to the board. Open **Advanced sizes → Betting plans**, select
   `Flop pressure` and check the highlighted streets, cap and conversion.
   **Use plan** fills the draft. Preview **Check** again. IP can now bet
   1.5 into the starting pot of 12. Only **Apply** changes Study. Changed
   rules reset the line, clear the current result and end live training.

The saved plan keeps its original flop rules. A river-only plan can’t
fill a missing turn. Leaving both bet lists blank with shoves off
sets a street to check through. Save up to 16 plans on this Mac.
Use a new name for a variation. **Delete…** asks you to confirm the name.

**Betting plans** keeps just the rules. To reuse cards, pot, stacks,
ranges and solver settings too, [save the setup](#save-a-decision-facing-a-raise).
Opening a saved setup as a template starts a fresh solve and replaces Study.

**Preview line** uses Standard · f32. Reduced · i16 shows opening amounts
only. **Add shove** adds a choice. Conversion can turn an existing bet
into a shove even with that option off. For example, start the flop
above with 24.25 bb behind. After the same raise and call, 6.25 remains.
The turn bet of 6 becomes 6.25 at 95% and stays 6 at 100%.

## Choose a Study solver

Open **Library → Catch a bluff → Solve settings**. Both solvers use
the current ranges and sizes. The default limits are 1,536 MiB, 2,000
iterations and 15 seconds. For a local solve, **Memory** accepts
**1–8,192 MiB** with either Native or Compact on this Mac. 8 GiB
equals 8,192 MiB. The limit covers the solver. Leave extra room for
the app, your other work and macOS.

Choose **Estimate**. If the study exceeds your budget and fits within
8 GiB, you may see **Use** followed by the smallest whole MiB limit.
This changes the draft and checks it again. Verify the estimate, then
choose **Apply → Solve spot**. Cancel keeps the previous limit.
If you changed the worker count, refresh the estimate before accepting
a figure. The memory allowance does not change the node limit. For a
longer Stock run, [review a wide flop](#review-a-wide-flop).

Sharing and reopening files have separate limits. For a large Compact
result, use **Save spot** to keep the setup. A Compact result above
2,048 MiB of estimated storage stays in this session.

- **Native** is the default. It offers **Estimate** before training.
  **Reduced · i16** saves memory at the cost of precision.
- Try **Compact solver → Stock → Share equivalent → Apply → Solve spot**.
  Look for **Compact · Stock** and a call frequency near 50%. Compact
  uses `f32` and checks memory when you solve. Click the gap for the
  estimate and actual suit sharing. **Save spot** keeps the setup,
  schedule and suit settings so you can solve again.

Under **Compact solver → Training schedule**, choose one method per solve.
**Apply** keeps your line and clears the old result. Choose **Solve spot**
for regular checks. **Run guarded** applies the settings and starts one
solve with the same [memory budget](#estimate-compact-memory). Both
seats train every round. Some checks end early if one seat’s gain alone
rules out the target. Only full checks appear, so a time limit can leave
you with an older complete report.

In either run, **Last full check** shows the measured round and gap.
The gap is a share of the starting pot. Time includes setup.
**Cancel solve** or **Esc** discards the run. Wait for it to stop before
starting another. To pause and continue, choose **Start live**.

- **Stock** is the Compact default. It uses DCFR with the current round
  number for compatibility with Chop (α = 1.5, β = 0, γ = 3).
- **DCFR** is the reference version. It counts rounds completed before
  this update (α = 1.5, β = 0, γ = 2).
- **HS-15** and **HS-30** change the weights over the planned run.
  Changing the round limit affects even the first rounds.
- **CFR+** and **DCFR+** reset negative accumulated regrets to zero.
  DCFR+ also discounts past regrets and favors recent play more heavily.

Why start with Stock? In the [SAP study](sap-study.md), a one-third
prediction took fewer rounds than PCFR+ on 23 of 24 new spots. It tied
Stock once and took more rounds on the rest. The trial is research only.
[Download the study data and replay guide](https://github.com/wth-lg/WSolver/releases/download/v0.20.0/WSolver-SAP-study.zip).

In **Solve settings → Compact solver**, find **Local predictors**.
Choose **Half → Apply → Solve spot**.
Click the gap. In **Catch a bluff** with the default limits, **Training tables**
rose from 256 B with Stock to 384 B with Half. A third table adds 50% to
learned storage for the same layout. The **Solver estimate** also includes
reports. [Save the solution](#reopen-a-saved-solution) to reopen it with Half.

The predictors use regret, the difference between a move’s payoff and
the strategy’s average payoff that round. **PCFR+** predicts the latest
regret will repeat. The experimental **Half** uses half that forecast.
Both weight rounds by their square. **PDCFR+** uses the full forecast,
discounts past positive regrets and weights rounds by their fifth power.
[Compare methods in Solver lab](#compare-training-methods) on your spot.

**Share equivalent** can reuse work when swapping suits preserves the
board and both weighted ranges. Native shares eligible rivers. Compact
can share turns and rivers. **Keep separate** computes them individually.
A larger target gap can stop training sooner.
For a closer estimate, lower the target and allow more time and rounds.

The gap measures exploitability as a percentage of the starting pot.
A time or iteration stop means the target was missed. Native checks time
after each iteration. Compact counts setup time and needs a fully measured
strategy to show a result. The app can use more memory than the estimate.

Compact can check the strategy and best response together for each
player in chip games without rake. Reusing the same pass can speed up
gap checks when the board tables have enough spare memory.

### Estimate Compact memory

1. In a fresh **Study**, enter board `8s 8h 3c Jd`, first range
   `AA,KK,AKs`, second range `QQ,JJ,QJs` and **Threads** `8`. Keep the
   12 bb pot, 36 bb stack and bet sizes `50, 100`.
2. Choose **Solve settings → Compact solver → Stock → Estimate**.
   Compare **Solve spot** and **Run guarded** (training and reports)
   with **Start live** (room for one more result while the trainer
   stays open). **Fits** checks the solver limit. The app can use more
   memory.
3. With eight threads, Compact checks one next card at a time.
   Choose **Use 4 threads** to split that work across threads on all
   five lines. Both estimates rise. More splits don’t guarantee a faster
   solve.

On some **Stock** turns with **Share equivalent** and 8 or 16 threads,
you may also see an optional trial with fewer threads even when the
same number of lines split. Some M3 Max runs were slower. The defaults
stay the same.

Choose **Restore 8 threads** or **Back to settings → Undo threads** to
undo the change. **Esc** discards the whole draft. To use four threads,
choose **Apply → Solve spot** or **Start live**.

On a Mac with at least 16 available workers, some large **Keep separate**
Stock flops offer **Use 16 threads** from 8. Both thread counts must
fit the current budget for solving and live training. Compare the
estimates before applying. More threads use more CPU and memory.

### Review a wide flop

To check a large flop without starting it, open **Study** and show the
setup. Try `2c 7d 9h`, pot `5`, stack `97.5`, 16 threads and a 0.1% target.
For both seats use **Paint range → All hands → Apply**. In **Advanced sizes**,
set **Bets** to `33,75` for both players on all three streets. Clear raises,
set the cap to 0, leave **Add shove off** and conversion at 95%, then **Apply**.

Choose **Solve settings → Compact solver → Stock → Keep separate →
Estimate**. The example needs 7,452 MiB for training and **7,454 MiB**
including reports. To run an ordinary solve, choose **Use 7454 MiB**
if offered, then **Apply → Solve spot**. You can also type `8192` in
**Memory**. Check the time and round limits as well. A larger memory
allowance alone does not bring the answer closer to equilibrium.

For a longer one-time run, leave the draft below the estimate.
**Review wide solve** is available for an unlocked physical `f32` cash
flop with up to 16 threads when the estimate with reports exceeds both
your selected limit and 2,048 MiB, and fits **8,192 MiB**. Above that,
try one fewer bet size. Removing an action changes the game.

1. Check your ranges in Study. Choose **Review wide solve** and verify
   the board, stacks, sizes, target and iteration limit.
   **Back to estimate** leaves the result alone.
2. **Run wide once** grants the rounded-up MiB estimate for up to
   240 seconds. Starting replaces the result and ends its drill even
   if you cancel. Ordinary limits stay unchanged. Leave room for the
   app beyond the solver estimate.
3. Watch **Last full check**. Both players train every round. The solver
   checks after round 1, every 10 rounds and at the iteration limit.
   A guarded check can stop early when the first player’s gain already
   rules out the target. Round 1, every 40th round and the limit require
   full checks. At timeout you can get the last complete report, or
   none if no check finished. Treat a missed target as provisional.
   **Cancel solve** discards the run.

For this one-time run, the Mac checks memory before starting and again
before allocation.
Pressure must be normal. The allowance plus 2,048 MiB must fit both
half the installed memory and the available estimate (free memory
plus half the file-backed pages). Rising pressure can cancel the run.

Choose **Save spot**, name the setup and choose **Save setup**. This
keeps the inputs at ordinary limits. The strategy stays in this session
even if it meets the target. Wide runs have no live mode or saved
progress. In **Library → Saved spots**, choose **Open**. If the ordinary
memory check refuses the setup, choose **Open solve settings → Estimate**.
Each wide run needs fresh approval.

### Refine a live solve

Save an answer you want to keep before starting or continuing. Both
actions replace the previous answer and end its current drill.

1. Choose **Library → Catch a bluff → Solve settings → Compact solver**.
   Keep **Stock**, set **Iterations** to `1` and choose **Start live**.
   The single round deliberately misses the target. Study opens with
   queens facing a 10 bb bet and a gap of 18.75% of the pot.
2. Choose **Refine live**. Leave **New target (%)** at `0.03`, set
   **Total rounds** to `2000` and choose **Continue**. The same trainer
   reached the target at round 1,060 in our run. Study keeps your betting
   line, but it may highlight a different hand.
3. Open **Refine live** again. You can aim for a smaller gap or choose
   **End live** to release training memory and keep this result.
   Use **Save spot → Include solved results → Save solution** to keep
   the measured answer. [Reopen](#reopen-a-saved-solution) lets you study
   it again. To keep training after quitting, [save live progress](#save-live-progress)
   before choosing **End live**.

The total includes completed rounds. Keep or raise the limit, leaving
room for another round. Use a positive target below the measured gap
and no higher than the previous target. **HS-15** and **HS-30** use the
planned limit from round one. Extending either requires a fresh solve.

**To try Pause**, start on a fresh launch in **Study**. Shorten the board
to `Qs 9h 4d 2c`, set **Target gap (%)** to `0.0000001` and choose
**Solve settings → Compact solver → PDCFR+**. Set **Iterations** to
`1000`, choose **Start live** and press **Pause** promptly. Pause takes
effect at a complete strategy check. The target or a limit can stop
the run first. **Resume** uses the remaining time. **Discard** while
paused or **Cancel solve** while running returns to the setup.

Setup and training count against one time budget. The clock stops
while paused or reading a result. If time runs out, training ends.
Study can show a result only if a full measurement is available.
Live mode needs room for the trainer and a separate result. The app
can use more than **Est. peak**. Editing the setup, solving a new
street in Study, replacing Study or quitting releases the trainer.

### Save live progress

Make room for up to **eight live studies** on this Mac. **Saved progress**
keeps the learned strategy so you can train longer. **Saved solutions**
opens finished reports you can study or practice.

**Before updating**, keep the app that made your save. To
resume 0.74 progress or an earlier run, use the exact build that saved
it. Keep that app in its own Finder folder and unpack 0.86 elsewhere.
Those older builds share one slot. WSolver 0.86 leaves it alone.
Versions 0.75 through 0.86 share eight newer slots. Stock works in all
twelve versions. The other eight methods require 0.76 through 0.86.

#### Save your first round

1. Open **Home → Saved progress**. You can also press **Command-K**,
   type `saved progress` and press Return. If you have no saves, choose
   **Try one round** to preview the river. **Start example** discards
   unsaved Study edits and runs one round. You can also follow step 1 of
   [Refine a live solve](#refine-a-live-solve) at any time.
2. Open **Refine live**. The gap is **18.75%** of the pot, far above the
   0.03% target. Use this answer to learn the controls. Choose **Save
   progress**. If you already have a save, choose **Save as new**.
   Type `Round one` or leave the name blank to use the board. Choose
   **Save on this Mac** and wait for **Progress saved**.
3. Quit and reopen the app, or choose **Back → End live**. Go to
   **Home → Saved progress**. Select your study if you see several.
   Check the board, ranges, round and time. **Back** leaves Study
   untouched. **Replace Study** discards unsaved edits and closes the
   current result before loading, even if you cancel the load.
4. Choose **Refine live → Continue**. The suggestion takes you to
   round 10. Open **Refine live** and choose **Continue** once more.
   In our example the gap was **5.617418%** at round 10 and
   **1.326143%** at round 20. It can rise along the way. To try the
   target, type `2000` under **Total rounds** before continuing.

#### Keep two versions

At round 20, choose **Refine live → Save progress → Save as new**.
Name this one `Round twenty` and choose **Save on this Mac**. After
**End live** you can revisit either round. While a live study is open,
the **Live study** shortcut on Home takes you back to Study.

- To replace an earlier save, choose it instead of **Save as new**.
  Check both methods and rounds, then choose **Replace save**. This
  permanently replaces the previous file. Later rounds are saved only
  when you ask. **Cancel save** keeps training open.
- To remove a file, choose **Saved progress**, review that study and
  choose **Delete progress… → Delete permanently**. This leaves the
  current Study and any saved solutions alone.
- On a paused run choose **Resume**. Loading uses some of the remaining
  time. If a file is busy or unreadable, try the app that saved it.
  Another study can still be available.

#### Keep the method with the study

Start with **Stock**. When you want to compare how quickly another
method learns, keep two saves. The name, board and method help you
pick the right one. Each study resumes with its original method.

1. After **End live**, choose **Library → Catch a bluff → Solve settings
   → Compact solver → PDCFR+**. Leave the 0.03% target and 2,000 round
   limit in place. Choose **Start live**.
2. Choose **Refine live**. On this small river we measured a gap of
   **0.001999%** at round 30. Choose **Save progress** and, if you
   see other studies, **Save as new**. Name it `Predict the next move`.
   Confirm **Save on this Mac**.
3. Quit and open the app again. Choose **Home → Saved progress**.
   Select that study if you see several. Check for **PDCFR+** and
   **Round 30** before choosing **Replace Study**.
4. Choose **Refine live → Continue** to try a smaller gap. Open
   **Refine live** again. We measured **0.000263%** at round 40.
   Your original save stays at 30 until you explicitly replace it.

The gap measures the average amount each player could gain by changing
to their best reply, as a share of the starting pot. A smaller gap gives
you a closer approximation on this particular tree. [Compare a turn
where a different method did better](cfr-research.md#can-i-switch-methods-when-i-reopen-a-study).

#### When can I save?

Choose **Study → Solve settings → Compact solver**. Pick any of the
nine methods, then choose **Start live** from a full street setup
without locks or rake. **Save progress** appears while paused or in
**Refine live** at round 1 or a multiple of 10 with time left.
A regular **Solve spot** has no live trainer.

Two methods, **HS-15** and **HS-30**, use the round limit to decide
how to learn from the very first round. At the original limit, your
study is marked **Inspect only**. You can save and inspect the strategy.
To train longer, start a fresh run with a higher limit. The same label
appears at 100,000 rounds or when the measured gap is zero.

**File** shows disk usage. **Live estimate** shows solver memory for
reopening. Our `Round one` save used 733 bytes on disk and estimated
0.025 MiB of memory. A large flop can take over 1 GiB on disk. Look at
**Learned tables** under **Estimate** and allow extra space for the
setup and both files during replacement.

The app keeps the studies locally in
`~/Library/Application Support/WSolver/Live Studies`. Compatible app
updates can reopen them after checking the format, solver, settings
and measured strategy. Keep your original app until you can reopen
your studies. These files are unencrypted and intended for this Mac.
To share a report, [export a saved solution](#export-a-saved-solution-on-mac).
The `.wsol` includes the setup. Training from it starts fresh.

### Inspect a live strategy

1. Choose **Home → New solve → Turn → Edit in Study**. Keep the defaults.
   In **Study → Solve settings → Compact solver**, choose **Start live**.
   After the result appears, choose **Refine live → Inspect live strategy**.
   You start on the current Study line. Inspection keeps the same strategy
   and leaves your Study and training clock alone.
2. On `Ks 8s 5d 2c`, the first player holds `Kh Qd`. Choose **Show turn EV**.
   Under **Follow measured play**, our Stock run at round 20 gave
   **8.766 bb** for **Check** and **11.727 bb** for **All-in to 6**.
   Checking costs **2.961 bb** in expected value. Switch to
   **Improve my later moves** or compare both plans side by side in
   a wider window. Checking now earns **10.029 bb**, a loss of **1.699 bb**.
3. Choose **Check → Check**. Under **Deal river**, pick `Kc`, the king of
   clubs. **Show river EV** now gives checking **12.012 bb** under
   **Follow measured play**.
   Try **Undo move** or **Backspace** to compare another card. **Esc**
   returns to Study.

**This hand’s mix** shows how often the model plays each move with these cards.
Selecting a hand leaves both ranges in play. The card grid uses both
ranges after the actions so far and skips impossible deals. In this
example `Kc` has a 2.27% chance and `9h` only 1.12% because the opponent
can hold it.

- **Follow measured play** uses the live average after the move in
  that row. **Improve my later moves** picks your best later unlocked
  actions against the same opponent strategy. Turn values include every
  compatible river. You can adapt once the river appears.
- **Add now (bb)** is the extra cost. Both EVs are net big blinds since the
  solve began, including **Paid total** and the new payment. For a raise,
  subtract what you’ve paid **This street** from the raise total.
- **Loss** compares each move with the highest EV in its own column.
  WSolver uses unrounded values, so the last digit can differ.
  Even a move played 0% can have a price. Locked choices are comparisons
  only. **Off path** assumes your hand reached this decision. Without
  a compatible opponent there’s no EV. A star marks an EV that used an
  untrained equal mix.

The gap covers the whole game. Treat a missed target as provisional.
Inspection requires a live Compact chip game without rake. On the flop,
follow the moves and deal a turn to see prices. **Cancel EV** stops a
read. Large requests can hit a [query limit](#price-a-live-river-hand).
A saved solution has no live trainer. [Solve river](#deal-a-river-in-study)
in Study starts a fresh game.

### Line report

In the [live turn example](#inspect-a-live-strategy), stay on `Kc` after
both checks. Choose **Line report → 9h → Show report**. Switch from
**Range** to **This hand** for `Kh Qd`. **Change cards** keeps the
current card and lets you pick up to three others. **Back to line**
restores the hand and prices.

For the whole grid, choose **All 49 turns** or **All 48 rivers**, or
press **A**. A river grid keeps the turn fixed. Press **H** to switch
between **Range** and **This hand**, and **M** to cycle moves. **High**
and **Low** pick the highest and lowest measured rates for that move.
Select a dash to see why a rate is missing.

Use an unlocked live Compact cash game without rake. Deal a turn or
river and stop at a decision. Only the last card changes. The report
keeps the same measured strategy, moves, acting player and prices.

- **Chance** asks how often that card comes given both ranges and
  the moves before the deal. Selecting a hand leaves this figure alone.
- **Reach** asks what share of all starting deals gets here with that
  card. It includes the moves up to this decision and the hand filter.
- **Pooled** combines just these cards. Each measured hand counts in
  proportion to its reach, which already includes card chance. In the
  round 20 example `Kh Qd` checks 89.08% on `Kc` and 1.28% on `9h`.
  It gets here on `Kc` about twice as often, so the pooled rate is 60.15%.

Earlier moves use the live mix, including any untrained equal mix.
Action percentages exclude untrained hands at the displayed decision.
Check **Measured** for coverage. Blocked hands add no weight. A missing
hand or mismatched decision can leave the pooled result unavailable.

### Compare two live rivers

After **Show river EV** on `Kc` in the [live turn example](#inspect-a-live-strategy),
choose **Compare two rivers → 9h**. With `Kh Qd` after two checks, the
most frequent move changes from Check (89.08%, +12.012 bb) on `Kc` to
All-in to 6 (98.72%, +12.001 bb) on `9h` in the same round 20 strategy.

**EV change** compares the same move on both cards. Checking earns
1.512 bb less on `9h`. The app subtracts the first EV from the second
before rounding, following measured play from the turn. **Deal share**
counts starting deals with this exact hand, line and river. The mix
describes how you play once there. **Back to line** or **Esc** restores
the first river. Comparing cards adds no training rounds.

### Choose an overall rate

In a solved Hold’em Study press **⌘K**, type `bet half` and press Return.
Pick an opening move and enter a percentage. Choose **Solve overall rate**
to see the result. The rate applies across the whole range. Each hand
can play a different mix. A **Range** rule in **Draft** gives every
selected hand the same mix.

For a first try, open **Library → Player reads → Remove a bluff**.
Choose **What if? → Overall rate**. Keep **Bet 10 overall** at **50%**,
solve, then choose **Which hands?**. Select the kings to see their prices.
**See replies** shows how queens respond. [Follow the numbers](opening-rate.md)
and [compare learning methods](compare-cfr.md#compare-methods-at-one-rate).

The experiment starts at the first decision even when you open it from
a reply. Start without hand locks. Existing pins stay in the editor and
sit out this experiment. A Native Study uses Compact Stock for this run.
The result stays in the comparison and leaves the original Study in place.

### Compare two opening solves

Choose **Solve Mirror** after a Standard result or **Solve Standard**
after Mirror. Both players learn again. The update changes only at
the opening. **Compare runs** uses both players’ best replies to
estimate a range for the opening player’s value. Choose
**Inspect Standard** or **Inspect Mirror** to study that result.
Changing the requested move or percentage starts a new comparison.

To price one change against the replies already measured, choose
**Which hands? → Why mix?**. Start with one bet per 100 deals. Trading
that bet from threes to kings on the river barely moves the total value.
Use **Choose hands** for a different pair or size. Each search supports
ranks, classes and exact cards. Click the holding or press Return for
the first match, then **Use these hands**. Escape cancels your selection.

[Follow the worked example](opening-mirror.md) and
[compare time to the same target](opening-mirror.md#when-is-mirror-worth-trying).

### Remove the bluffs

1. In **Library → Catch a bluff**, keep Native or
   [choose Compact](#choose-a-study-solver). Choose **River start → What if?**.
   Check that the draft says **3s3d only**. This is the only hand that
   can bluff in this example.
2. Choose **Check only → Solve with lock**. The threes must now check.
   Under **Compare decisions**, change **Street start** to **OOP Bet 10**.
3. Compare **Call 10** for queens. Against the original bets the call
   earns about zero. Only three kings bet now, so calling loses **10 bb**
   and queens almost always fold. **Back to Study** leaves the original
   result intact.

Each rule can cover a **Hand**, **Class** or **Range**. Both solvers
use the open study’s settings, including on
[reopened solutions](#reopen-a-saved-solution). The constrained gap
counts only changes the rules allow. With sharing enabled in Compact, two suits can
share storage only when swapping them preserves the board, both weighted
ranges and every rule. A rule for one specific hand can increase memory. The experiment leaves saved files unchanged.

### See how the next player responds

Open **Library → Player reads** or press **Command-K** and search for
`holdem locks`. Choose **Bluff with ace-high → What if?**. Select
**Bet 5 only → Check memory**. On Compact flops and turns the estimate
includes results. **Back to hands** lets you edit before training.
If your rules need more than the current limit, **Solve once** can
offer the smallest whole MiB that fits, up to the desktop limit.
The next solve uses your original settings again.

Choose **Solve with lock → See replies**. This opens the next player’s
decisions on the same street. Choose **After Bet 5**. Compare **All hands**
with **Holding AcKc** to count only deals where the bettor holds those
cards. The opponent still responds without knowing them. **Call 5**
shows each hand’s contribution to the overall change. Select a row to
see its mix and EV, then use **Back to changes** to resume the list.

Under **Compare decisions**, open the hand name. Search by card, class
or exact hand. `AKs`, `Kd Ad` and `A♦ K♦` work. Use the arrow keys and
Return to select a match, then **Use as draft** to edit it. Pin the
first rule before editing the next one. When there are pins, **Check
memory** and the solve use the pins without the draft. See the
[two-rule example](locked-suits.md#why-the-memory-changed).

### Play against these rules

1. Follow [Remove the bluffs](#remove-the-bluffs) through **Solve with lock**.
   In the comparison choose **Play against these rules**. Play starts
   at the beginning of the river. You hold queens in position.
2. If the opponent bets, decide whether to call 10 bb. Remember which
   hands can bet under your rule. If the opponent checks, you can
   check back or bet. Press **1** or **2** for the move shown.
3. Read **Decision cost** first. **Your EV** estimates average net bb
   from the river start if both players follow the strategy after your
   move. **EV loss** subtracts it from **Best EV** before rounding. Read
   each decision separately. Adding the losses can count later play twice.
4. **This deal** shows the net result of one fold or showdown. For
   example, if you bet 10 bb after a check and the opponent folds,
   you win 10 bb. In this model the bet still costs about 4 bb on
   average compared with checking back.

Start with an unlocked, unraked river in Native or Compact. Set rules
for one seat only. You play the other seat. Each player needs one bet
size and no raises. The constrained solve must meet its target and have
a supported hand for each decision you locked.

If play reaches a hand or line the strategy cannot price, **Hand stopped**
explains why. Only earlier priced choices keep their grades. There’s no
deal result. Choose **Deal again** for a fresh draw or **Esc** to return
to the comparison. These hands stay out of Practice history.

## Follow three players

Press **Command-K**, type `accuracy lesson` and press **Return**. Predict
the difference in [how two methods play pocket queens](three-methods.md).
After the first result, choose **Tighten goal** to try a different target.
Choose **Edit this study** to review and keep the setup.

From **Explore hand**, choose **Compare methods** to compare any two of
the nine methods on this board and line. Look at both gains, then choose
**Compare actions → Compare hands**. Press **Command-F** and enter a hand
like `QsQh`, a class like `AKs` or a rank like `Q`. Press **Return** to
inspect the top match and use the arrow keys to step through the list.

Press **Command-K**, type `sizing lesson` and press **Return** to
[choose one bet](three-sizes.md). Checking stays available. Change
the raise rule or choose **Force 3 bb** after guessing. For your own
hand, choose **Explore hand → Compare sizes**. **Affected hands**
shows which combinations give up value if later play stays fixed.
**Re-solve** lets everyone adapt. Small river games can
[run together](three-sizes.md) within the worker and memory limits.
Inspect a choice, then choose **Review setup** to keep it on this
exact decision.

Press **Command-K**, type `river lesson` and press **Return** to
[guess a hidden suit](river-lesson.md). Solve after making a prediction.
**Explore suits** reuses the result. Choose a suit and then a card to see
how often the next player calls. **Show values** includes the rest of
the betting. **Lesson** on the hand screen goes back to your answer.

In an ordinary three-way flop or turn study, choose **Explore hand** and
follow the bets until it’s time for another card. Use **Compare turns**
or **Compare rivers** before the deal, or try it again after making bets
on the new street. **Explain odds** shows how the bets affect the chance
of seeing the selected card. **Filter hands** keeps only deals matching
a seat’s cards. **Sort cards** opens a list by value or move frequency.
Choose **Most likely** to order by card probability instead.

For a short [all-in exercise](all-ins.md), press **Command-K**, type
`all-in lesson` and press **Return**. Choose **Solve both** to compare
king high with a straight. **See changes** sorts every shared hand by
its shove frequency or the change between boards. **Explore turn**
opens the selected hand with the prices already calculated. These
are independent decisions. Each player starts with all available
hands on each board.

Choose **If both call** to [see every possible next card](runouts.md)
after your shove and two calls. Select **View line** for the betting,
main pot and side pot. Choose **Compare** to find the best and worst
cards for each player. Use **Both boards** to return to the lesson.

Press **Command-K**, type `three-way study` and press **Return** for a
[custom flop, turn or river](three-way.md). Edit all three ranges and
bet sizes, price individual moves and try a decision with the answer hidden.
Choose **Saved setups** to keep your settings or exchange them with the CLI.

Choose **All hands** for [a full river](three-way.md#try-every-hand-on-the-river).
Make a prediction or skip straight to **Solve study**. The setup shows
how much memory the solve expects to use and how many workers fit.
After solving, choose **Explore hand → Range map** from the seat comparison.
Use the arrow keys to browse hands and select a combination to see
the price of each move.

After solving **All hands**, choose **Try a lock → Solve & compare**.
Seat 2 must now fold each hand 75% of the time against the 3 bb bet.
Choose **Moves** to compare the action rates. Choose **Summary** to
see how much more each player could gain by dropping their own locks.
[Repeat the experiment](three-way.md#what-if-seat-2-folds-too-often).
Open **Explore hand → See hands → Lock moves** to set your own rates,
or use **Lock range** at a decision. Save a copy to keep the rules.

Choose **Edit setup → Pick cards**. Use the arrow keys or the pointer
to preview a card’s effect on each seat. To replace a turn without
moving the river, select the turn first.
[Try the blocker exercise](three-way.md#preview-a-blocker).

Use **Paint range** beside a player to select a hand class. **Edit suits**
opens the exact hands. Choose **Groups** to weight a whole category.
Use **Full text** to paste, inspect or copy a long range.
[Change one player’s starting hands](three-way.md#paint-a-range-and-solve-again)
and solve again to see the effect on a single bet.

For the smaller exercise, choose **Home → More tools → Three-way** and
select **Quick solve**. To reload the
[river example](../examples/three.json), choose **Example → Solve three-way**.
The pot holds 20 bb. The three players have 60, 25 and 90 bb behind.

1. Seat 1 checks `KhKc` about 65.34% of the time. Choose **Check** to
   see Seat 2’s decision with `AcQc`.
2. Choose **Check** again to reach Seat 3 with `JdJc`. A third check
   ends the betting. Choose **Bet 10** to see Seat 1 respond instead.

Each **Gain** measures how much that seat alone could improve against
the other two strategies, as a percentage of the starting pot. The
target applies to the mean. Inspect each gain because a small mean
can hide a larger one. Meeting the target does not prove equilibrium.

All three players contest the starting pot. There are no prior side pots,
raises or rake. On a four-card board, the action buttons follow the turn.
The values include future rivers.

For a separate preset, choose **Tools → Three-way → Side-pot lesson**.
Keep **Stock** at **1 round** (uniform play). On `Qs`, Seat 3 has
`Kc Kd` and can win only the side pot. Try **Call 10**. From the turn
start, calling averages −3 bb and folding −6 bb. Choose **Change river**
and pick `Qh`. That card rules out Seat 1’s `Qh Qd`, so calling now
earns 10 bb. **Back to solver** returns to your editable game. The
[Rust API](#price-and-train-three-seat-turns) supports other strategies.

### Train a three-way turn

1. Open **Tools → Three-way**. Once the result appears, choose
   **Train turn → Load turn example**.
   Keep **Stock** and **32 rounds**, then **Start training**. On
   `Qs 8s 4d 2c`, the pot holds 10 bb. Seats 1, 2 and 3 have 11, 2 and
   11 bb left. The example allows bets and calls without raises or rake.
2. Choose **Bet 5 → Call 2 → Call 5**. Seat 2 is all-in. All three
   players can win the main pot of 16 bb. Only seats 1 and 3 can win
   the extra 6 bb in the side pot.
3. Pick the jack of spades, then **Bet 6 → Hand detail**. Seat 3 has
   `AdAc`. Folding costs the 5 bb already paid. Calling wins the 18 bb
   side pot after paying 11 bb in total. The two net values are **−5 bb**
   and **+7 bb**. Seat 2 wins the main pot with a set or a flush.
4. Choose **Fold**. Of the 28 bb shown in **Gross pot**, seat 1 gets
   6 bb back uncalled. The matched pots stay at 16 and 6. Choose
   **Back → Call 6** to see the side pot grow to 18.
5. Try **Turn start → Bet 5 → Fold → Call 5**. Pick the same jack and
   choose **Bet 6 → Hand detail**. Seat 2 folded, so the aces can win
   all 32 bb. Calling now earns **+21 bb** after payments.

**Hand detail** compares moves for one hand with later play held fixed.
Net EV counts payments and uncalled refunds from the turn start.
Choosing a move follows the whole range. Check **Line from turn start**
to see how rarely the strategy takes this path.

**Gain (bb)** asks how much a seat could improve by changing its entire
strategy against the other two fixed strategies. Check all three gains.
This fixed-round exercise gives no guarantee of equilibrium. For a
single-pot refund in a recorded hand, see [Review](#grade-an-open-hand-history).

To try your own ranges, choose **Edit turn**. Use one or two bet sizes
per street. All three seats must start eligible for the whole pot.
**Back to solver** keeps your original report.

For a larger comparison, choose **Load wider example** in the turn editor.
Each seat now has four hands, with half-pot bets on both streets. Check the
worker count, memory estimate and work before **Start training**. They
include the final measurement. **Auto workers** uses one worker for the
short-call example. When every seat has at least four hands, it can use
up to four available workers. Choose **1 worker** to run the same example
serially. This setting applies only to **Train turn**. **Back to result**
leaves your previous result intact.

## Face an Omaha shove

1. Open **Tools → Omaha → Preflop**. You hold `Ac 7d 9h Js` on the
   button. You raised to 6 chips and the big blind shoved to 16.
   Calling adds 10 to the 22 already in the pot. You need **10 ÷ 32 =
   31.25%** equity to break even without rake.
2. Keep **Mix A**. Press **2** to call. With equal starting weights,
   `As Ah Ks Kh` shoves 100% of the time and `Kd Kc Qd Jc` shoves 12.5%.
   So you face the first hand eight times as often. Your ace of clubs
   rules out the third hand. Your equity is **25.726739%**. Calling
   costs **1.767443 chips** on average compared with folding.
3. Choose **Try mix B** and press **2** again. Reversing the assumed
   shove rates raises your equity to **32.719239%**. Calling now earns
   **0.470157 chips** more than folding.

**Call vs. fold** is your expected share of 32 chips minus the 10 you pay now.
WSolver counts all 1,086,008 boards for each possible matchup and splits
ties equally. The shove rates are assumptions you can switch.

## Try Omaha

In **Tools → Omaha**, choose **Try Omaha** to build a hand,
[Quick river](#price-an-omaha-bluff) to try a bet without raises or
[Explore streets](#explore-omaha-streets) to edit a game and train.

In **Try Omaha**, select `Js` and the four board spades, then
**Check my five**. Only three board cards
can play. You must use exactly two of your cards, and only one is a spade.

Choose **Clear cards**. Pick `Ah Ac` and `As Ks Qs`, then **Check my five**.
Choose **They win**. Your three aces lose to the flush made with `9s 8s`
and `As Ks Qs`. Choose **Next hand** to try a new board.

## Price an Omaha bluff

Choose **Tools → Omaha → Quick river → Pot bluff**. Only the player
in position can bet. After the forced check, `QcJs9s8c` plays `Qc Js`
with `Kc Td 7h` for high card. Omaha high requires exactly two of your
four cards and three from the board.

- A 100-chip bluff risks 100 to win 100. It breaks even if queens fold
  half the time. This hand bluffs about half the time.
- Choose **Bet 100**. Queens beat the bluff and lose to three kings.
  The call costs 100 for a final pot of 300. Queens need one win in
  three to break even and call about half the time in this solve.

Try **Capped bets**. The 60-chip stack turns the 75% and 100% bets into
one all-in. The board blocks a hand containing `Kc`. Two more pairings
share a card, leaving seven legal pairs. Both examples are heads-up
river games without raises or rake.

Choose **All hands** to [solve a river with every legal hand](omaha-river.md).
Compare seven methods or give each a time limit. For a decision against
a betting range you already know, [price a call](omaha-calls.md).

## Call for chips or prizes

In **Tools → Omaha → Explore streets → Prize example**, keep **40%**.
Two players started with 40 chips each and paid 10. A third sits out
with 20. The prizes are 60, 40 and 0. The independent chip model (ICM)
values the final stacks after each outcome, assuming equal skill and
no bounties.

1. Read **Why prizes?** Your three aces beat the eights but lose to a
   flush. If both hands always bet, 40% of bets are bluffs. Calling
   gains 4 chips over folding but costs about 2.36 prize units.
   Choose **Got it → Check → Bet 20** to compare the trained strategies.
2. With **Prizes**, eights still make up 40.00% of bets. Calling is worth
   −8.02 prize units versus −5.67 for folding, measured from before the
   players paid in. This strategy almost always folds. It met the mean
   gain target of 0.000001 prize units at round 192.
3. Switch to **Chips**. The bettor checks some eights, leaving 33.34%
   bluffs among bets. Three aces now call about half the time. The chip
   solve stopped at 8,192 rounds with a 0.0026% pot gap, above its
   0.0001% target. Treat that result as provisional.

Both solves use Stock with alternating updates. Each has its own
betting frequencies. The regular Omaha editor uses chips.

### Practice an Omaha decision

1. In **Tools → Omaha → Explore streets → Prize example**, keep **40%**. Choose
   **Check → Bet 20 → Practice this decision**. Press **2** for **Call 20**.
   The prize change is −8.02222 against −5.66667 for Fold, a loss of
   2.35556 prize units using unrounded values.
2. Press **Esc**, switch to **Chips** and practice the same decision.
   Calling now leads by just 0.00138 chips. This solve hit its round
   limit. Treat the ordering as provisional.
3. Return to the explorer. Choose **River → Check → Bet 10 → Raise to 50 · all-in**
   and **Practice this decision**. You have only 22 left. A call returns
   18 unmatched chips to the raiser, leaving 84 to contest.

Hands are drawn by their share of deals reaching the decision. After
answering, check which two private cards and three board cards play.
Press **N** to draw again or **Esc** to return. This drill stays out of
Hold’em History.

### Play an Omaha hand

In **Tools → Omaha → Explore streets**, choose the **Turn** demo.
Once the chip strategy is ready, choose **Play from here**. You act
for the seat whose turn it is. WSolver draws a deal that reached this
line, so your cards can differ from the hand selected in the explorer.

Press **1** to check. The opponent follows the original strategy.
If you face a bet, choose Fold or Call by number. The same hands
continue to the river if play lasts that long. Opposing cards appear
only at showdown.

The hand review opens automatically. **This deal** shows what you won
or lost. Use **←** and **→** to revisit your decisions.
**Net chips** shows the average return for each move, including earlier
bets and later play. **EV loss** compares your move with the best
measured return for your cards. Check the solve status before trusting
a small difference. Press **N** to redeal from the starting line or
**Esc** to return to the explorer.

## Explore Omaha streets

Open **Tools → Omaha → Explore streets** for heads-up pot-limit Omaha
high without rake. **Net EV** counts chips from the start of the example.
After a custom solve the preset buttons say **Flop demo**, **Turn demo**
and **River demo**.

- On **Turn**, choose **Check → Bet 100 → Call 100**. The 44 possible
  rivers reflect both ranges after that line. Pick `2c`, then **Back**
  and `Qc`. You make three queens. The river also rules out the bluff
  containing `Qc`, leaving the opponent with three kings.
- On **River**, choose **Check → Bet 10**. Press **3** to raise all-in
  to 50, then **2** to call all-in for 22.
  The shorter stack runs out. The raiser gets 18 unmatched chips back,
  leaving 84 in the pot.
- On **Flop**, click the hand with aces on `2c 3d 4h`. Checking earns
  about 7 chips on average, compared with 14 for the hand with six-five.
  This preset hits the round limit above target. Both values are provisional.

To try a smaller bet, choose **Turn → Edit game**. In the **Turn** row
change **IP bet** to `50`. Choose **Solve game → Check**. The second
player can now bet 50 chips into 100.

To face a pot-sized raise, choose **Explore streets → Edit game →
Turn & river → One pot raise**. Raise the work cap to **500M** and
choose **Solve game**. Either player can bet the pot up to all-in.
This preset allows one raise on the turn and none on the river.
Choose **Bet 100 → Raise to 400**. Calling adds 300 chips, making a
900-chip pot with 50 behind per player. Our run ended at 160 rounds
with a **1.1423%** gap, above the 0.1% goal. Treat the mix as provisional.

### Lock an Omaha hand

Press **Command-K**, type `omaha locks` and press **Return** to start
a [pot-sized river call](omaha-locks.md). Choose **Solve the call**.
Change how often the draw bluffs. At 25% the call loses 40 chips.
At 75% the call gains about 28.57.

To try your own hand, stop at a choice in **Explore streets**.
Press **L** and choose **Set percentages → Split evenly → Solve mix**.
Open **Hands** with **H** to lock another hand at that decision.
Select a bet in **After…** and choose **Follow move** to compare the
reply when the line occurs. **Back to totals** shows the effect across
all starting hands. [Read the cost range](omaha-locks.md#how-reliable-is-the-difference)
and **Unlock** individual hands or leave to clear all changes.

### Study an Omaha group

**Do pairs with a flush draw bet more often?** Press **Command-K** from a
fresh start, type `omaha groups` and press **Return**. The app solves a
100-chip turn on A♥ 7♥ 2♣ 3♦. The first player must check, so you start in
position (IP) with the choice to check or bet 100. Both players have 64
possible four-card hands before considering which deals are compatible.

If you have an Omaha game open, Find uses your latest reached decision.
It preserves an editor, setup browser, size comparison or running solve.
You can also choose **Range mix** or press **G** at a reached decision in
**Tools → Omaha → Explore streets**. A single legal move has a breakdown
but no move comparison or practice question.

1. Leave **Bet 100** selected. In **Made hands**, choose **One pair**.
   The 32 pairs in this example bet 33.33% of the time.
2. Choose **Keep group** (**K**), then **Draw filters → Any flush**.
   This leaves ten hands. They bet 51.59% of the time. Press **I** or
   choose **Guide**. It counts roughly 157 appearances in 1,000 visits
   to this decision. About 81 of those 157 bet. Across the entire
   range there are about 473 bets, so these hands supply 17.13% of bets.
   Rates use unrounded values.
3. Choose **Back to mix → Move EV** (**V**). The comparison uses the
   same ten hands. Select a move or use the arrow keys.

| Move | When played | Always | Change |
| --- | ---: | ---: | ---: |
| Check | 72.471 | 64.369 | −4.954 |
| Bet 100 | 66.369 | 67.804 | −1.518 |

The current mix earns **69.323 net chips** on average. **When played**
counts hands in proportion to how often they actually take that move.
A dash means the group never makes the move. **Always** gives every
hand in the group the same move, keeping its original weight. **Change**
subtracts the current average before rounding. Only the current choice
changes. The opponent and both players' later decisions stay fixed. In
the tournament example these values are changes in prize units.

**Practice this group.** Choose **Back to mix → Practice group** (**T**).
Draws use the relative weights of the selected hands, with replacement.
Choose a move or press its number. Read the hand mix, value and loss, then
press **N** to draw again. A group of one offers **Repeat hand**.
Equally valuable actions can have different frequencies. A tiny loss
can show up even if two values look equal to five decimal places.
Only a tie before rounding earns a tie label. **Esc** or
**Back to group** restores the table. These questions stay out of History.

**Change the selection.** Choosing a row inspects it. Keeping it restricts
other tabs too. **Undo** or **Backspace** removes the last filter.
**Clear filters** returns to all reached hands. In **Select cards** (**C**),
choose up to four cards in any order. Each percentage is the share of
the currently matching hands containing that card. Every holding has four
cards, so these shares overlap. **Apply cards** requires all of your
choices. **Clear cards** leaves group filters in place. **Esc** cancels
a preview. Neither filtering nor practice changes the game.

**See the cards.** Open **Show hands** (**H**) and move with **N** and **P**.
The highlighted two cards combine with three on the board. **Open hand**
returns to that holding in the explorer. **Blockers** counts two-card
ways to make the highest possible hand on this board. An opponent cannot
use any of your four cards, so sometimes no opponent can beat you even if
a higher rank is possible on the bare board. Ties can still occur.

Before the river, **Draws** splits the range into four separate groups.
**Draw filters** can overlap. For a hand with a new straight or flush
one card away, choose **Next cards** (**D**). Select a card to compare
both hands. The strongest reply can use any live private pair, even one
outside the configured range. This is a deck count. Win rates also depend
on the opponent and any remaining river. Backdoor draws and higher versions
of an already made straight or flush are outside these counts.

Try 8♥ 7♥ 3♠ with T♥ 9♥ 6♠ 5♦. Of 25 different turn cards, 20 make a
straight and nine make a flush. Four do both. The 4♥ makes a straight
using 6♠ 5♦ and a flush using T♥ 9♥. The opponent could have 6♥ 5♥
for a straight flush. On the 6♥ your T♥ 9♥ makes the top straight flush.

**Check the solve above the table.** The shortcut uses Stock with alternating
updates, two workers and a 160-round limit. The measured gap reached 0.0324%
of the pot after 32 rounds against a 0.1% goal. This score describes the
whole game. Individual hands can vary. The separate **Wider turn** editor
preset uses 64 rounds with simultaneous updates and may stop above goal.
Check the actual method and status before comparing their frequencies.

### Try two Omaha bets together

Does a second size earn more across your hands? From a fresh start, press
**Command-K**, type `omaha menu` and press **Return**. On a Mac with the
editor, practice or a comparison open, Find preserves that work. Finish
it first to start the example.

#### Find the value hands

The board is K♣ T♦ 7♥ 4♠ 2♣. The pot holds 100 chips and both players
have 500 left. The first player (OOP) can check or bet 50 or 100. The
second player (IP) checks behind or faces a choice of fold or call.
There is no fee. All 16 pairs of hands are possible and equally likely.

1. Choose **Solve game**. Under **OOP to act**, select A♦ A♣ 9♦ 8♠. Compare
   **This hand** with **Range**. The aces bet 50 about 99.99% of the time.
   The whole range bets 50 about 33.33% of the time.
2. Select K♠ K♥ 9♥ 8♦. Three kings bet 100 over 99.99% of the time.
   Which weaker hand also uses the big bet?
3. Open **Range mix → High card → Practice group**. Choose your move first.
   The missed draw checks about 16.67%, bets 50 about 33.33% and bets 100
   about 50.00%. A slight lead in your feedback can disappear as the gap
   shrinks. In one exact equilibrium all three choices tie for
   this hand. After **Check**, look for **Your move appears about 17
   times in 100**. This count comes from the current strategy. More
   rounds can shift the reported lead.

On the explorer, Mac accessibility tools can read the selected
cards, their share of the range and the individual move values.
Use **Tab** to focus a hand, then **Return** to select it.
Each action includes a shortcut, two frequencies and its expected
return. A raise reports the total and how many more chips to add.

#### Price the extra choice

Press **Esc** twice to return to the explorer. Open **Edit game →
Compare bets → Run comparison**. Every game includes
checking. **Full menu** offers both sizes together. Its bet rate of
**70.83%** counts either bet. Each single-size row lets both players
adjust to having just that one opening bet.

| First player's options | Expected chips from the start |
| --- | ---: |
| Check only | 50.000 |
| Check or bet 25 | 56.875 |
| Check or bet 50 | 60.417 |
| Check or bet 75 | 62.054 |
| Check or bet 100 | 62.500 |
| Check, bet 50 or bet 100 | **64.583** |

Select **Bet 100**. Its estimated change from the full menu lies between
**−2.09 and −2.08 chips**. **Use in editor** replaces the opening list
with the selected row. **Back to editor** keeps both bets. **Solve &
explore** trains the selected game again and opens the result.

These figures use Stock with alternating updates, two workers, at most
8,192 rounds and a goal of 0.001% of the pot. The full menu met that goal
after 1,504 rounds. The best reply bounds apply to this tree and these
ranges. The result does not identify the best pair of all possible sizes.

#### Check the result by hand

Read the four opposing hands in order of strength, from a pair of sevens
through queens and kings to three tens. In the following strategy each
row shows play with one equally likely holding.

| OOP hand | Check | Bet 50 | Bet 100 |
| --- | ---: | ---: | ---: |
| K♥ K♠ 9♥ 8♦ | 0 | 0 | 1 |
| A♦ A♣ 9♦ 8♠ | 0 | 1 | 0 |
| J♥ J♣ 9♠ 8♣ | 1 | 0 | 0 |
| 6♦ 5♦ Q♥ 3♠ | 1/6 | 1/3 | 1/2 |

One matching defense calls 50 with three tens and kings, calls with queens
two times in three and folds sevens. It calls 100 with three tens and
kings. Against this defense the four hands earn 150, 83⅓, 25 and 0 chips
respectively. For example, the missed draw wins 100 when a bluff gets
through. At 50 it succeeds one time in three. At 100 it succeeds half
the time. Both bets break even. Checking earns zero too.

Against the opening strategy, one in four half-pot bets is a bluff and
one in three pot bets is a bluff. Those fractions give a break-even
call to any hand that beats only the bluff. Three tens also beat aces
and always call 50. Neither player can improve by switching a decision.
The four payoffs average **64 7/12 chips**. With just the pot bet, the
first player can bet three kings and half the missed draws, checking
the rest. The same defense against 100 gives **62½ chips**. The extra
size adds **2 1/12 chips** here.

### Compare Omaha training methods

Why would one solver call more often if both reached the goal?

1. Press **Command-K**, type `omaha menu`, press **Return** and choose
   **Solve game**. In [the two-bet example](#try-two-omaha-bets-together),
   press **3** to bet 100. Under **IP to act**, select A♠ Q♦ Q♣ 6♣.
2. Below the starting hands, click **Stock · Alternating ›**. Its
   accessibility label is **Change method**. Keep **Alternating** and
   choose **Compare all 9**. Each method learns the same game from
   scratch. The current result stays available. **Stop comparison** or
   **Escape** returns to it.
3. Click **PDCFR+** or press **↑** twice from Stock. Compare **Call 100**
   in the two columns. **Original** is the result you came from.
   **Alt** means alternating seat updates and **Sim** means simultaneous.
   A dash marks missing support. A hand that never takes the line can
   still have an action value when the opponent reaches the decision.
4. Choose **Use method** to solve again with the selected rule and seat
   order, then return to the same hand. **Back to hand** keeps the original
   result. To try a single method, choose it and press **Re-solve**
   directly in **Training method**.

| Method | Rounds | Gap as % of pot | Call 100 | Net chip EV of calling |
| --- | ---: | ---: | ---: | ---: |
| Stock | 1,504 | 0.000749% | 40.14% | −0.0003 |
| PDCFR+ | 96 | 0.000210% | 42.75% | +0.0007 |

Folding is worth zero chips here. Both methods put calling within 0.001
chip of folding. Even a visible change in frequency can have little effect
on return. The app points this out for two actions whose frequencies move
at least one percentage point when both runs put the actions within 0.001%
of the starting pot. This is a reading aid. The goal applies to the whole
game and cannot certify an individual hand.

Compare the **Result** column first. A time or round limit leaves a
provisional result. The time column covers training and accuracy checks
after preparing the deals. It can vary. Under **Possible gains**, OOP and
IP show how much each player could gain by switching to a best response
to the other strategy. The pot gap expresses the mean gain as a percentage
of the starting pot. In the [prize example](#call-for-chips-or-prizes),
choose **Prizes** to compare mean gains in payout units. Prize changes
start before the hand. Chip values start at the selected game.

Try **Simultaneous** with the same 8,192-round limit. Only PCFR+ and
PDCFR+ reached the goal here. With **Alternating**, all nine did.
[Ten games on this Mac](omaha-methods.md) show how that result changes
with the game. The command-line study uses a shorter 4,096-round limit
for this example. That also changes how HS-15 and HS-30 learn.

### How many Omaha bet sizes do you need?

Press **Command-K** and type `omaha menu`. In a fresh window, choose
**Omaha bet menu → Compare bets → All menus**. The bet sizes are 25, 50,
75 and 100 chips. Blue outlines show which bets you started with. The
other player can call or fold against each size.

**Run comparison** plays sixteen games. One allows only a check.
Four add one bet each. Six offer two bet sizes, four offer three and
one offers all four. Checking remains available every time. A slash
separates choices in the same game, so **50/100** lets you bet either
50 or 100. Each hand can use the two sizes at different rates.

#### Read the cost and gain

1. Leave **Max cost** at **0.1%** of the pot. With 100 chips in the
   middle, you allow up to 0.1 chips per hand. The app suggests two
   sizes. The pair **50/100** gives up at most an estimated **0.002**
   chips compared with all four prices.
2. Select the row for three bets or press **↓**. The app shows one
   example, and reports **2 menus too close to separate**. The extra
   price might add as little as zero. The exact values below explain
   why.
3. Choose **3%**. You now allow 3 chips per hand. **Bet 100** alone
   costs at most an estimated **2.087** chips, so one size fits. This
   change only reads the finished results.
4. Choose **All games** to see each menu. **How many?** brings back the
   summary. Open **How to read this** on either page to check what the
   numbers mean.

**Gain over one fewer** compares the best value at this count with the
best at the previous count. The two menus can have different prices.
Here the second size adds **2.082 to 2.086 chips** across the range.
**Max cost** belongs to the actual menu shown. It compares that example
with the game offering every price. A smaller menu is easier to practice
and may keep almost all the value.

The cost limit and the **gap goal** answer different questions. The
first is how much you are willing to give up. The second controls how
closely the solver must train each game. The summary appears only when
every game finishes at its goal or has no choice to train. Otherwise,
read the individual results and the reason each stopped.

#### Compare the exact values

| Sizes you keep | Best choices in this game | Exact expected chips | Gain over one fewer |
| ---: | --- | ---: | ---: |
| 0 | Check only | 50 | — |
| 1 | 100 | 62 1/2 | 12 1/2 |
| 2 | 50/100 | 64 7/12 | 2 1/12 |
| 3 | 25/50/100 or 50/75/100 | 64 7/12 | 0 |
| 4 | 25/50/75/100 | 64 7/12 | 0 |

Keep 50 and 100 if you want the smallest menu that gets all the value
in this example. To try a close alternative, open **All games** and pick **25/100**, which earns
64 3/8. Choose **Solve & explore**, select the aces, and compare their
play. The four-size game is a reference. You can open any of the other
completed games in the editor or solve it again for study.

#### Choose your own sizes

- Use **Test sizes**. Enter whole percentages of the pot. The comparison
  always includes the original bets in the pool. If you have more than
  four distinct prices, **Use suggested list** keeps the first requests
  that fit. **Test sizes → Use defaults** tries full pot, half, a quarter
  and three quarters, keeping a size when it still fits.
  Or switch back to **Single bets** to compare up to eight requested
  percentages with the original game.
- A bet rounded down to zero or below the minimum is skipped unless
  it puts the bettor all-in. Two percentages can reach the same stack.
  The comparison counts that as a single price. Reopening your current
  game keeps the original percentages.
- **IP after a check** changes the second player's first bet. The
  first player gets to respond by changing how often they check.
  The value includes hands where they bet first. The bet rate counts
  only hands that reach the decision.
- Keep the number of games in mind for large ranges. The games in a run
  share one 60-second soft limit. The app trains one game at a time
  using the same exact deals. Each begins with fresh strategies.
  Changing the player or the comparison mode clears these results.

The pool covers one player's opening on the starting street. All
later choices stay in the tree. [GTO Wizard's description of dynamic
sizing](https://blog.gtowizard.com/introducing_dynamic_sizing_2/)
uses short trees to consider options at different decisions.
WSolver follows the configured game through the river. No conclusion
applies to prices outside your pool or to another board or range.

#### How the estimates work

For each menu the solver [uses both best replies](#what-to-keep-from-the-comparison)
to bound the opening player's expected chips. Giving that same player
one more bet cannot reduce their optimal value. They can ignore the new
action. So each smaller menu can raise a larger menu's lower estimate,
and each larger menu can lower a smaller menu's upper estimate.

For a given count, take the largest lower estimate and the largest
upper estimate among the menus. They bound the best value attainable
at that count. The app shows an example with the highest lower estimate.
It counts as possible leaders all menus whose upper estimate still reaches
that lower estimate.

Subtract the example's lower estimate from the full game's upper estimate
to bound the cost. For gain, subtract the previous count's upper estimate
from the new lower one, and the previous lower from the new upper one.
Clip the lower estimate at zero. The display rounds the bounds outwards.
The comparison uses unrounded values and floating-point arithmetic.
These estimates concern the whole range. A particular hand can change
how it plays even when the total value is unchanged.

#### Why two prices are enough here

The [strategy for 50 and 100](#check-the-result-by-hand) still works
if 25 and 75 are available. Keep betting 50 and 100 exactly as before.
That gives OOP at least 64 7/12 chips. To check whether an added price
could earn more, give IP a defense against the two new bets too.

| Bet | Pair of sevens calls | Queens call | Kings call | Three tens call |
| ---: | ---: | ---: | ---: | ---: |
| 25 | 1/5 | Always | Always | Always |
| 75 | Never | 2/7 | Always | Always |

With the missed draw, a bet of 25 wins 100 one time in five and loses
25 the other four times. A bet of 75 wins 100 three times in seven and
loses 75 the other four times. Both average zero.

| OOP holding | Existing payoff | If it bets 25 | If it bets 75 |
| --- | ---: | ---: | ---: |
| Three kings | 150 | 120 | 142 6/7 |
| Aces | 83 1/3 | 82 1/2 | 80 5/14 |
| Jacks | 25 | 7 1/2 | 0 |
| Missed draw | 0 | 0 | 0 |

No hand improves by choosing either new bet. The defense keeps OOP
at or below 64 7/12 chips, so the two-size and four-size games have
exactly the same value. The same reasoning covers both triples that
contain 50 and 100. This proof uses the four hands on each side, their
equal weights, no raises and this particular river.

### Compare Omaha opening bets

How much can you earn by offering a bigger bet to your whole range?
Press **Command-K**, type `omaha sizes`, then press **Return** to open **Compare Omaha sizes**. On a fresh
start this opens the example below. If you already have an editor open,
the shortcut keeps that game. To try your own game, choose **Tools →
Omaha → Explore streets → Edit game → Compare bets**.

#### Try the river with three kings

The pot is 100 chips, both players have 150 left and the board is
K♣ T♦ 7♥ 4♠ 2♣. The first player (OOP) holds K♥ K♠ 9♥ 8♦ or
Q♣ J♠ 9♠ 8♣ equally often. The other player (IP) has Q♥ Q♦ J♥ 3♠
and checks behind. Neither player can raise.

1. Leave **OOP acts first** selected. Choose **Run comparison**. Every row
   allows checking. Each bet gets a separate game with only that opening
   size. The current game offers half the pot.
2. Read **EV** in chips across all hands from the start of the game.
   Select a row to see how far ahead or behind it could be. On this
   example **Bet 100** leads. Its gain over **Bet 50** lies between
   **+8.33 and +8.36 chips** at the displayed precision.
3. Choose **How to read this → Why bluff?** Switch between **Bet 50**
   and **Bet 100** to see the price the queens get. This lesson always
   uses the example river, even if you edited the game.
4. Choose **Back to bets**. Select **Bet 100 → Solve & explore** to train
   that game again. Choose **Practice this decision**. With three kings,
   press **2** to bet 100. Look at the return for these exact cards.
   Try the missed draw too. It can earn the same on average either way.

| Choice | OOP chips across both hands | Why |
| --- | ---: | --- |
| Check only | 50.000 | The kings win 100 and the missed draw earns zero. |
| Bet 25 | 60.000 | Queens can call often at this price. |
| Bet 50 | 66.667 | Queens call about two times in three. |
| Bet 75 | 71.429 | The kings earn more each time queens call. |
| Bet 100 | 75.000 | Queens call half the time. The kings earn 150 on average. |

The missed draw risks 100 to win 100 on a pot bet. It breaks even if
queens fold half the time. Queens pay 100 for a final pot of 300, so
they need one win in three. Bet all the kings and half the missed draws.
That makes one in three bets a bluff and **75%** of all hands a bet.
For half pot, queens pay 50 for a final pot of 200. One win in four is
enough. Bet all the kings and only a third of the draws. The kings earn
about 133.33 and the missed draw earns zero. Give each hand half the
weight to get 66.67 chips.

#### What to keep from the comparison

- Choose **Test sizes** to try up to eight whole percentages from 1 to
  100. Separate them with spaces or commas. Choose **Use defaults**
  to go back to 25, 50, 75 and 100. **Apply sizes** previews the
  choices. Your original opening and the check-only game stay in the list.
  If the current opening has several prices, each also gets its own row.
  Fractional chips round down. Bets that reach the same chip amount,
  including bets capped by the stack, share a row. A bet below the legal
  minimum may disappear. Read the chip labels before starting.
- **IP after a check** changes what the second player can do when checked
  to. The bet rate counts only hands that get that chance. EV includes
  lines where the first player bets too. In the example the estimates
  overlap for IP. This can happen even when all rows meet the goal.
- Use **↑** and **↓** or select a row. **Home** and **End** jump to the
  first or last choice. On a short screen use **Next** and **Previous**
  or **Page Down** and **Page Up**. **Use in editor** changes the opening
  menu for one player on the starting street. Both players can adapt
  their strategies. Later sizes, raises and other settings stay put.
  **Back to editor** leaves the comparison without applying a row.

For each game, the tested player's best reply gives the high estimate.
Subtract the opponent's best reply from the starting pot for the low
estimate. This works because the two chip returns sum to the pot. To
estimate a gain, subtract the current high from the new low and the
current low from the new high. The app allows for rounding. These limits
measure uncertainty from the remaining gap in these games. They say
nothing about hands or bets outside the model.

A lead requires every game to finish as fixed or meet its goal, and one
low estimate to exceed every competing high. Look at **Gap / pot** before comparing close values.
A missed goal or missing
game prevents a recommendation. The example uses Stock with alternating
updates, two workers, 4,096 rounds at most and a 0.01% pot goal. The
comparison shares one deal plan, trains one game at a time and has a
60-second soft limit for the series after preparing deals. The usual
per-game limits still apply. This tool covers heads-up four-card Omaha
high without fees. It changes one seat’s opening on the starting street.
It keeps later menus fixed.

### Save an Omaha setup

Press **Command K**, type `Omaha setups` and press **Return** to open
your local library. You can also choose **My setups** in **Explore
streets → Edit game** or **From blinds**.
The shortcut skips the first sample solve. If a solve is running, wait
for the result or choose **Back to solve** to leave the library closed.

1. From the library, choose **Back to editor → Wide river**. Check the
   30-chip pot, 70 and 46 behind, and eight hands against six. Choose
   **Training method → DCFR+ → Alternating → Apply**.
2. Choose **My setups**. Name the game `Short stack`, press **Tab** and
   add the tag `Cash`. Choose **Save setup**. This saves the settings
   without running a solve. Use a new name to keep another version.
3. After restarting, press **Command K**, type `Omaha setups` and press
   **Return**. Type `cash river Ah` in the search field below the save
   form. Search combines words from the name, tag and starting
   street with exact board cards in any order. Use `Ah` for the ace of
   hearts. Pasted suit symbols change to letters. **Clear** brings back
   every game. **Previous** and **Next** move three rows at a time.
4. Choose **Open** beside your game. The river bets should be 50% and
   40% of the pot, with a 75% raise after calling. **Open setup**
   replaces unsaved edits. Review the weighted hands, then choose
   **Solve game**. On our Mac this example reached a 0.0778% pot gap
   in 128 rounds with the default 0.1% goal.
5. Note the bet frequency under **This hand** and **Range**. In **Edit
   game**, change only the river **OOP bet** to `100`. This is the
   percentage of the pot for the first player to act. Save this copy
   under another name, return to the editor and solve again. Compare the
   same hand and check the gap before interpreting a difference.

In our run, the bet changed from 15 to 30 chips. The first hand bet
over 99.99% of the time at either size. The **Range** bet less often,
from **19.59%** to **14.84%**. The second gap was **0.0506%** of the
pot. The two games have different betting options, so the smaller gap
alone does not tell you which size makes more money.

The preview counts entered hands. Card removal leaves 33 legal pairs
out of 48 in this example. The editor keeps the last result until a
fresh solve finishes. **Cancel** returns to it. The library stores
heads-up four-card **cash** setups, including the two blind lines,
weights, sizing, worker count, work limit and training choices. It omits
results and solver progress. From a prize result, Find offers a cash
example in chips and keeps the prize result available.

Each setup uses the earliest format that preserves all your choices.
The library uses the highest version among the setups it contains.

| Saved settings | Format | Compatibility |
| --- | --- | --- |
| Standard method with a single size per cell | 1 | Original setup format |
| Standard method with a list, even on an earlier street | 2 | Requires WSolver 0.51 or later |
| PCFR+, PDCFR+ or Half with any sizes | 3 | Requires WSolver 0.54 or later |

Before saving a predictor, copy any setups you need in an earlier app.
A version 3 library can still export an individual standard setup in
version 1 or 2. Choosing a method for a solve leaves saved copies alone.

WSolver saves up to **32 setups in plain text** on this Mac
in `~/Library/Application Support/WSolver/Omaha setups/setups.json`.
Use **Manage** to rename a game or change its tag. **Remove…** asks
before deleting one saved copy permanently. If another app instance
changes the library, **Reload** before trying again.

To move one setup, choose **Open → Copy setup**. The clipboard includes
the name, tag, both ranges and settings. Other apps and synced devices
may see them. In the other profile choose **Paste setup**, press
**Command V** and choose **Check setup**. WSolver accepts a single
validated setup up to 32 KiB. Check the preview and choose an unused
name, then **Add setup**. This adds a copy to the library and leaves
the game in your editor untouched.

### Compare Omaha river calls

For a fixed bet against a range you supply, open the
[river call chart](omaha-calls.md). To compare two decisions from
a trained game, follow the steps below.

Open **Tools → Omaha → Explore streets**. When the demo finishes, choose
**Ace blockers**. On `Ks 8s 4s 2d 7c`, you checked and your opponent bet
50 chips. Calling makes a 200-chip pot, so you need a 25% share.

Both hands make a pair of kings using exactly two hole cards. With
`As Qh Kd 9c` you block the opponent’s most likely flush. Calling gains
**50.00 chips** over folding. With `Ah Qh Kd 9c` that flush is possible
and calling loses **33.33 chips** on average. Each opposing hand counts according to
how often it reaches this decision.

Choose **Back to hand** to explore the line. **Compare calls** works on
a reached river in a chip game facing a bet or raise. Select a hand with
positive weight and action values. At least one other hand must qualify.
The comparison keeps the line fixed. If you can raise, check that move
separately in **Back to hand**.

### Play Omaha from the blinds

Choose **Tools → Omaha → Explore streets → From blinds**. This heads-up
cash game uses chips and takes no rake. The big blind (BB) starts with
66 and posts 2. The button (BTN) starts with 60 and posts 1.

- **Raise to 6 · Call** starts with 3 in the pot. BTN adds 5 to make it
  8. BB calls 4. The pot is 12, with 60 behind for BB and 54 for BTN.
- **Limp · Check** costs BTN 1 and BB nothing more. The pot is 4,
  with 64 and 58 behind. The minimum opening bet stays 2 chips on
  either line unless the bettor has less left.

Keep the raise and `Kc Td 7h`. You supply both ranges as they reach
the flop. A hand ending in `:0.5` gets half weight. Changing the opening
doesn’t estimate a preflop strategy or adjust those weights. All four
pairs of hands fit here, each with 41 possible turns and 40 rivers.

Choose **Solve game**. The default menu lets BB check or bet the pot
on each street, up to all-in. BTN checks back or chooses between folding and calling.
There are no raises. Our run met the 0.1% goal in 64 rounds with a
gap of 0.0815% of the starting pot.

Choose **Play from here**. Press **1** to check on each street, then use
**←** and **→** to review your choices. Payments and net values start
at the flop. If you check through and lose, your net here is zero.
You already paid 6 chips preflop.

### Refine a wider Omaha turn

1. In **Tools → Omaha → Explore streets**, choose **Edit game →
   Wider turn → Solve game**.
   Each seat has 64 weighted hands. Card removal leaves 2,856 of 4,096 pairs.
   Each pair has 40 legal rivers. OOP must check. IP can check or bet
   all 100 chips. Neither street allows raises in this example.
2. With **Stock** and **Simultaneous**, 64 rounds gave a provisional
   gap of **0.4460%**. Choose **Fresh 160-round solve… → Solve game**.
   Training starts over. Cancel to keep the old line or let the new
   result replace it. Our run met the 0.1% goal at round 128 with
   **0.0883%**. The gap averages both players’ gains
   from best responses across the whole game as a share of the starting
   pot. A particular hand can lose more.
3. Press **1** to check and **2** to bet 100. Choose **Practice this
   decision** to face the bet with a hand drawn from this line.

### Try a wider Omaha range

1. In **Explore streets → Edit game**, choose **Wide river**. Eight
   hands face six. Only 33 of the 48 pairs can share the board without
   repeating a card.
2. Choose **Training method**. Omaha offers the [six standard methods](#choose-a-study-solver)
   plus [PCFR+, PDCFR+ and Half](#compare-omaha-training-methods).
   You can use either seat order with all nine.
   With the default **Stock** and **Simultaneous**,
   both players update from the same strategies. With **Alternating**,
   OOP updates first and IP responds to that change in the same round.
   This takes extra work.
3. Try **DCFR+ → Alternating → Apply → Solve game**. Check the method,
   seat order and gap below the inputs. Choose **Next hands**, pick a
   hand and compare **This hand** with **Range**. The shares reflect
   card removal and play on the current line.

Use three to five board cards, 1–9,999 whole chips for the pot and each
stack, and 1–64 distinct four-card hands per seat. Separate hands with
commas, as in `QhQdJh3s:0.5, AsAh8c7c`. Weights must be above 0 and
at most 1. An omitted weight means 1.

On each street enter up to **three opening bets per seat** and **two
possible raise sizes** shared by both players. Enter whole percentages
from 1 to 100 separated by commas, or `0` alone to switch a field off.
Try `25,50,100` under **OOP bet %** and `50,100` under **Raise %**.
Either player may raise once when facing the opening bet. No re-raises.
A raise adds a percentage of the pot after calling. Amounts round down
and cap at the player's stack. Identical chip amounts give one button.
Each size in a list must be legal on at least one reachable line.
**Solve game** offers the listed actions in one game. In the explorer,
practice or play, use keys **1–4** for the displayed moves.

Choose one or two
workers and 1–100,000 rounds. Allow up to 128 betting nodes, 32 MiB
for deals, 48 MiB for training and 200 million training work units.
On turns, **Work cap → 500M** raises the work limit and sets a soft
15-second training limit. If a request exceeds the budget, reduce the
rounds, hands or sizes.
See the [Rust examples](#test-an-omaha-strategy) for training options.

## Sample wide ranges

Choose **Equity → Multiway → Sample → Broad preflop**. With the default
seed of 42, the first seat gets an estimated **27.73%** of one shared
pot. The sample accepted 100,000 deals from 152,632 attempts, skipping
hands that share cards. There are no side pots, bets or fees.

**Run sample** repeats the same draws. Change the seed in **Sample settings**
and choose **Apply and run** for another estimate. With independent draws,
the 95% sampling bound of **±0.43 percentage points** applies to one
seat’s equity at a time. If the attempt limit stops a run early, check
the accepted count and the wider bound. For narrow ranges, choose
**Exact → AA vs KK vs QQ** to count every legal board.

## Read a heads-up chart

1. Choose **Tools → Preflop → Heads-up charts → 12 bb**. Both players
   start with 12 big blinds. The button posts 0.5 bb and acts first.
   The big blind posts 1 bb. There’s no ante or rake.
2. Select **AA**. Read the **Limp** row. The button adds 0.5 bb to
   match the blind. The chart limps over 99.99% of the time with aces
   and 40.56% across all starting hands. Folding adds nothing. Its
   **Net EV** is −0.5000 bb because the small blind is already in.
3. Follow **Limp**. Now **Big blind to act** means the grid shows the
   other player’s hands. Pick **AKs**. **Raise to 2.5** adds 1.5 bb
   and has a net EV of +1.0033 bb here. The chart uses that raise
   7.83% of the time across the range and less than 0.01% with AKs.
   Choose **Check** to see the 2 bb pot with 11 bb left per player.
   **Back** undoes a move. **Start** returns to the blinds.

Click a square or use the arrow keys. Pairs run down the diagonal.
The **s** in AKs means suited and **o** means offsuit. Wider bands mean
more frequent moves. Match the colors to the key under the grid.

- **Line** counts the share of all deals reaching this point. After the
  limp, **AKs · 0.31% of range** means suited ace-king makes up 0.31% of
  the big blind’s hands here. Selecting a square leaves both ranges
  intact when you follow an action.
- **Range** shows how often the whole range reaching this decision
  takes each action. The column named for your class gives its own mix.
- **Pay** is the extra amount now. **Net EV** is the selected class’s
  average gain or loss from before posting blinds if it takes that move
  and both players follow the chart afterward.

Changing stacks starts a new line. Try these two button decisions.

| Stack and class | Follow these actions | Compare Pay and Net EV in bb |
| --- | --- | --- |
| **8 bb**, **AKs** | **Raise to 2.5 → Raise to 7.5** | Call adds 5 for +2.2429. All-in adds 5.5 for +2.3924. Fewer than 0.01% of deals reach this line. |
| **20 bb**, **72o** | **Limp → Raise to 2.5** | Call adds 1.5 for −1.1208. Raising to 7.5 adds 6.5 for −1.9325. |

All starting card combinations have equal weight. Betting ends preflop,
even with chips left. Every possible board counts at showdown. The chart
uses **256 fixed rounds** of Stock training. The runouts are exact.
The strategy is an estimate. **Gap** averages how much
each player could gain per deal by playing the best response to the
other player’s fixed strategy. At 12 bb it reads **0.00006 bb** for the
whole game. Individual actions on rare lines can be less reliable.

At the end of a line, the last player’s grid stays visible and read-only.
**Before** shows the price they faced. **Paid** shows what they added.
The mix and EV describe that decision. **Back** and **Start** stay in
place. Try **Start → All-in 12 → Fold**. The button wins 1 bb net after
the unmatched chips come back. Choose **Back → Call** for a 24 bb pot
with nothing left to bet. Both lines end here.

### Practice a preflop decision

On the **12 bb** chart, choose **All-in 12**, then **Practice this decision**
or press **P**. You draw from the big blind’s range facing the shove.
Each hand’s chance follows its share of that range. To practice the
button, start at the blinds.

Click a move or press its number to reveal each move’s frequency and
**Net EV (bb)**. The answer compares your choice with **Highest EV**.
EV starts before the blinds. Both players follow the chart after your
move, with no betting after preflop.

**Next hand** or **N** draws again at the same decision. **Back to chart**
or **Esc** restores your line and selected class. To check a specific
hand, select **AKs** on the chart facing that shove. Fold is worth
−1.0000 bb and Call +4.3054 bb. Folding gives up 5.3054 bb on average.

### Study a flop from a chart

1. At **12 bb**, choose **Limp → Check → Study a flop**. This option
   needs a line the model reaches with both players still in and chips
   behind. Keep `2c 7d 9h` or enter three different cards.
2. Before seeing the flop, the model takes this line on **21.9840%**
   of deals. Given these three cards it takes it on **22.1415%**.
   Both ranges use the full chart, weighted by each player’s moves
   and filtered for the board. Here each has 1,176 hands. There are
   1,271,256 pairs that share no cards. BB acts first.
3. **Cancel** returns to the chart. If the estimate fits and Study is
   idle, **Replace Study** clears unsaved Study work and ends live
   analysis. It opens an editable Compact Stock draft. Use **Edit weights**
   to inspect each range. **Solve spot** starts a separate calculation.

Either player can open for half the pot on the flop (1 bb here), capped
at the remaining stack. No raises are allowed. Turn and river check
through. The chart keeps its original prices assuming no bets after preflop.

### Blinds to flop

Choose **Tools → Table → Blinds to flop**. You can also choose **Blinds
to flop** from a calculated [heads-up chart](#read-a-heads-up-chart).
That shortcut starts a separate lesson at the blinds. **Back to chart**
restores your chart stack, line and hand.

Each player starts with 8 chips (4 bb). The button posts 1 and the big
blind posts 2. One strategy covers preflop and flop betting. Either
player can bet 2 chips on the flop. There are no raises or rake, and
the turn and river check through.

1. Choose **Call 1 → Check → Ac4h6s**. The big blind acts first.
   **Practice hand** draws a hand that reached this choice. Try a move
   to see its value in chips from before the blinds. Press **Esc** to
   return to the same line.
2. Choose **Bet 2 → Call 2**. On this flop the chance of `2d` on the
   turn rises from **75.00%** before play to **78.53%** after the actions.
   The actions make pocket nines more likely for the big blind.
   That hand contains `9d`, the only other possible turn.
3. Choose **2d → Jh**. The button ends with **9.813 chips** on average
   across compatible hands on that line. Use **Back** to change a move
   or **Start over** to return to the blinds.

**How it works** lists the two hands per seat and five weighted runouts
across two flops. Only those boards can appear. One runout has double
weight. Cards in a player’s hand rule out paths that use them. These
odds apply only to this lesson.

### Rare flop challenge

1. Choose **Tools → Table → Blinds to flop → Rare flop challenge**.
   This separate 4 bb game deals from the full deck. Only `2c 7d 9h`
   and `As 7d 6s` allow one 1 bb bet. All other flops check through.
2. You hold pocket nines in the big blind. The button limped and you
   checked. On `2c 7d 9h` you check and face a 1 bb bet into 2 bb.
   Press **2** to call. After 640 rounds, calling with your set is
   worth about +1.657 bb from before the blinds. Folding gives −1 bb.
3. Choose **Compare As 7d 6s**. The ace rules out `As Ad`, leaving
   only `Kc Kd`. Calling now earns about −1.366 bb. Folding is worth −1 bb.

Why can one move matter when the whole game looks settled? On the
first board the big blind almost always bets first. The exact hand,
board and actions in the question occur about once in 6.9 trillion
deals under this strategy. Always calling here gains about 0.011 bb
over the current mix each time you face this choice. **Whole game mean
gain** averages both players’ possible improvements across all deals.
It can be tiny while an individual decision still matters.

## Button and blinds

Open **Tools → Table → Button & blinds** or use **Command K**. Choose
one of the last three seats and **Train all three seats**. Every seat
starts with 100 bb and the first three players always fold. The trainer
shares strategies across similar flops and checks down the turn and river.

- **All 14 spots** lists every preflop decision. Move rows with arrows
  continue to the next player. **Step back** returns to the previous choice.
- A **Flop** row opens the table. Follow the players by clicking a move
  or pressing **1** or **2**. Use [Change cards](button-and-blinds.md#try-your-own-cards)
  to choose a seat, two private cards and the flop. **Back to chart**
  brings back the same preflop decision.
- **Compare runs** prices the same hand on two sets of deals. Choose
  **Compare moves** for a [breakdown of the lead](button-and-blinds.md#why-does-one-hand-qualify-and-another-miss).
- **All 14 spots → Practice map** opens [one decision at a time](button-and-blinds.md#practice-one-decision).
  After choosing a move, use **Compare answer** to see how much it mattered.
- **Try 6 hands** deals a short practice round after fitting a second
  strategy. Review the chart behind any answer or retry missed hands.
- **Check strategy** measures one player's change on new deals against
  the other two players' original strategies.

[Walk through ace-king in the big blind](button-and-blinds.md) for
the numbers, training limits and Rust recipe. A small gain in this
three-player game cannot certify an equilibrium.

## Play a preflop table

In **Tools → Table**, choose **Shove or fold**. Both players start with
10 chips. The blinds are 1 and 2 chips. The small blind holds `AcAh`
or `7c2d` with equal weight and can only fold or go all-in. Select
**7c2d** to see it shove about **46%** of the time. Choose **Shove to 10**.
The big blind calls about **31%** with kings against the whole shoving
range. The big blind sees the bet, never your selected cards.

Try **Unequal stacks → Shove to 5 → Call 4 → Shove to 15 → Call 5 all-in**.
The main pot holds 15 chips, the side pot holds 10 and seat 3 gets 5 back.
Live hands go straight to showdown after preflop, even with chips left.
There is no rake. In **Chips**, **Net EV** measures change from the starting stack.
**Gain** measures how much one seat could improve against the others’
average strategies. Check every seat even when the mean meets its target.

**Edit setup** supports 2–9 seats. Start with one distinct hand per seat.
The model uses exact deal weights and board counts to train an approximate
strategy for the allowed actions. With three or more seats, gains are
diagnostics without a general convergence guarantee. See the
[table limits](#settle-a-preflop-table) before widening ranges.

### Folded cards

At the start of **Tools → Table**, choose **Folded cards**. From a
later decision, choose **Edit setup** first. You have `Qc Qd` on
`As 9h 7h`. The button bets 3 bb into 5.5 bb. Choose **Call** or
**Fold** twice to see both answers.

The first player folded before the flop. When they fold `Kc Jc` more
often, the missing king of clubs makes the button’s top pair less likely.
Calling beats folding by **4.287 bb**. When they fold `Kd Jd` more often,
the jack of diamonds blocks a draw instead. Calling costs **0.375 bb**
relative to folding. The example fixes the ranges and actions and checks
down after a call. **Back to Table** restores your setup.

## Compare several flops

Choose **Tools → Table → Several flops**. Only the listed flops shape
play from the blinds. In the opening example, betting ends on the flop.
Showdown values average every legal turn and river.

1. In the two-player chip game choose **Raise to 4 → Call 2**. The three
   flops are still equally likely. Choose **7c6d2h → Check → Check**.
   Seat 1 ends down **0.096 chips** on average on this line.
2. Choose **Edit game → Three · Prize ICM → Solve game**. Each seat
   starts with 14 chips. Only these three players compete for prizes
   of 60, 40 and 0. Choose **Call 2** and inspect **KsKc** in the small
   blind. Compare how often kings and `7c2d` fold.
3. Choose **Fold → Check**. For `KcTh8h`, compare **Before play**
   (20.00%) with **After actions** (33.33%). Inspecting kings leaves
   the odds alone. Following the fold changes which hands are likely.
4. Choose **KcTh8h → Bet 2 → Call 2**. Seat 1 gains **4.066 chips**
   and **6.072 expected prize units** from before the blinds. The
   independent chip model (ICM) prices each outcome before averaging.
   **Try chips → Solve game** trains for chips and reopens this line.

Why 20%? The small blind starts with two equally weighted hands. Both
fit `2c3d4h` at weight 1, but only `7c2d` fits `KcTh8h` at weight 0.5.
That gives the king-high flop 0.5 ÷ (2 + 0.5). Folded cards still block
flops, but kings almost never fold here. With mostly `7c2d` left, the
chance approaches 0.5 ÷ (1 + 0.5).

All three solves showed **Round limit** above the 0.001 mean gain target.
The first reached 4,096 rounds (0.00129 chips). The three-seat runs
reached 256 rounds (0.03659 prize units and 0.01535 chips). Gain measures
what one player could add against fixed opponents. Check each seat.
A low mean cannot establish a three-player equilibrium.

**Edit game** allows 2–3 seats, one preflop raise, one bet per street
and 1–4,096 rounds. With 1–3 weighted flops, the 32,768-deal limit counts
turns and rivers before removing card conflicts. With 1–3 five-card paths,
the limit is 4,096 deals before blockers.

### Follow selected paths

1. Choose **Tools → Table → Several flops → Edit game → Selected paths →
   Solve game**. The button holds aces, the small blind jacks and the big
   blind kings. Choose **Call 2 → Call 1 all-in → Check → 2c6d8h**.
2. The two paths with `7s` on the turn have weights 1 and 3. The path
   with `Jd` has weight 2. That gives `7s` (1 + 3) ÷ 6 = **66.67%**.
   Both columns use the board so far. **After actions** also accounts
   for betting. It matches **Before play** here because each seat has
   just one possible hand.
3. Choose **7s → Bet 2 → Call 2**. Of the remaining weight, `Jd` gets
   1 of 4 (**25%**) and `9h` gets 3 of 4 (**75%**). Choose **Jd → Bet 2 →
   Call 2**. The jacks win the main pot and the aces win the side pot.
   Final stacks are **14, 6, 6** chips.
4. Choose **Change river → 9h → Bet 2 → Call 2**. Aces take both pots
   for **20, 0, 6**. The model counts legal deals exactly within the
   listed paths. Leaving out other boards can change play from the blinds.

## Play all streets

In **Tools → Table → All streets**, choose 2–6 seats for **Chips** or
**Prize ICM**. From the blinds onward, the model uses only the boards
and weights you enter.

1. Start with the default three seats. With aces on the button,
   choose **Raise to 4**. Switch between kings and queens in the small
   blind to inspect each strategy. The next seat sees the public action
   and responds to the whole range. Choose **Call 3**, then **Call 2**.
2. Choose **Check** six times, once per player on the flop and turn.
   The pot is 12 chips. Pick `8s` and check twice to return to the
   button. Checking now gives **+8 chips**. Choose **Check** to finish.
3. Choose **Change river → 9d** and check twice. The button now sees
   **−4 chips** for checking and **−6 chips** for betting. **Back**
   undoes one step. **Start over** returns to the blinds.

The three players start with 10, 16 and 22 chips. There is no rake.
This example fixes the flop and turn and offers five weighted rivers.
Those boards shape the strategy from the blinds. River percentages account for prior
actions and card removal across all three ranges. The flop, turn and river
each allow one bet of 2 chips.

**Net EV** counts chips from before the blinds. Here one big blind is two
chips. Action EV assumes average play after your choice. **Gain** is
how much a seat could add by changing its strategy alone. This run hit
the 256-round limit with a mean gain of 0.0425 chips, above the target
of 0.001 chips. These gains give no multiplayer equilibrium guarantee.
See the [Rust example](#follow-betting-through-the-river).

### Compare prize decisions

Start with the original **Tools → Table → All streets** game. For chips,
the button raises aces to 4 about **90.43%** of the time.
Choose **Try Prize ICM → Solve game** with prizes of 60, 40 and 0.
Now the button chooses **Call 2** more than **99.99%** of the time.

Both runs stop at 256 rounds above target. **Try chips → Solve game**
returns to the same hand and line if you keep the seats, stacks, ranges,
boards and bet sizes unchanged.

The independent chip model (ICM) assumes equal skill. It values each
final stack distribution before averaging. **Net EV** measures the
change from expected prize before the blinds. See the
[six-seat showdown](#follow-a-side-pot).

### Play for tickets

In **Tools → Table → All streets → Edit game**, choose **Satellite**.
You hold queens with 3 chips left. Four players compete for two tickets.
Try **Call 3**. You gain **0.375 chips** on average over folding, yet
your chance of qualifying falls from **29.33% to 26.13%**. This fixed
question assumes the big blind bets half the time with each of eight
equally likely hands. You win twice, tie once and bust five times.

To train your own example, start from the original **All streets** game.

1. Choose **Try Prize ICM → Tournament field**. Enter `7` under **Outside
   stacks**, select **Equal tickets** and keep two qualifying places.
2. Choose **Apply field → Solve game** to train from the blinds. Press
   **1** twice to fold the button and small blind. The outside player
   still has 7 chips and now has a **29.48%** chance to qualify.

Use 2–6 dealt seats and up to 10 players total. Outside stacks stay
fixed at 1–100 chips each. The model excludes play at other tables.
Under **Prize ladder**, enter whole amounts from 0 to 9,999, highest
first. Unlisted places pay zero. When players bust together, larger
starting stacks finish higher. Equal stacks split tied prizes or draw
fairly for tickets. A gain of 0.01 tickets means one percentage point
of qualification chance.

### Edit the three-seat game

1. In **All streets**, choose **Edit game**. Replace **Rivers** with
   `8s, Kd:2` and choose **Solve game**. The new game starts at the blinds.
2. Repeat the raise, calls and six checks above. In this run, **Choose the
   river** shows 33.33% for `8s` and 66.67% for `Kd`. The king starts with
   twice the weight. Earlier actions and card conflicts can change those
   odds, even when the player holding a blocking card folded.

Use one flop, one turn and one to five distinct rivers with weights from
0.01 to 99. Multiply the hand counts for all seats together, then multiply
by the river count. The limit is 64 combinations before card removal.
This edit uses 1 × 2 × 1 × 2 = 4.

Stacks include blinds and range from 1 to 100 chips (at least 2 for the
big blind). Set one preflop raise total and one bet per later street.
Sizes above the stack are skipped. Allow 1–512 rounds and up to 5,000
nodes. Planning and solving each allow 32 MiB and 500 million work
units. If the game is too large, set a size to `0` to remove that raise
or bet.

### Call your last chip

1. Choose **Tools → Table → All streets → Six-seat lesson**. The small
   blind holds `As Ad` and has paid 2 chips including the blind. The
   flop bet is 2, but you have just 1 left. Press **2** to call all-in
   or **1** to fold.
2. Compare **+7.200 chips** for calling with **−2.000** for folding.
   That’s a **9.2-chip** difference. Both values count from before the
   blinds and already include what you paid. Calling contests the
   17-chip main pot. Only other players can win the 4-chip side pot.
3. Press **Esc**, then choose **How it works** to see the selected
   hands, boards and moves. Even the folded hand can block a river card.

This lesson starts on a deliberately rare line. The values average only
deals reaching it in this setup. Percentages show how often the model
plays each move. A small average gain across the game gives little
assurance about one rare decision.

### Follow a side pot

1. Choose **Tools → Table → All streets → Edit game → Six seats → Solve game**.
   Seat 4 acts first. Press `2 2 1 2 2 1` in order. Seats 4 and 5 call
   all-in, Seat 6 folds and the remaining players see the flop.
2. Choose **Check** three times on the flop and three times on the turn.
   Five seats have each put in 2 chips. The main pot holds 10.
3. Pick `Jd`, then press `2 2 2` to bet 2 and call twice.
   Seat 4 makes three jacks and wins the main pot. Only Seats 1–3
   paid into the 6-chip side pot. Seat 1 wins it with aces and finishes
   with 8 chips, including 2 left behind.
4. At showdown, choose **Try Prize ICM**. Keep payouts of
   `60 / 40 / 0 / 0 / 0 / 0` and choose **Solve game**. On the same
   `Jd` line, Seat 4’s **Prize EV** is 38.182 prize units, up 29.131
   from before the blinds. This forecast uses the remaining stacks.
   **Try chips → Solve game** brings back the chip view.

Check the stop reason below the seats. The chip run met its mean gain
target in 32 rounds. The prize run stopped at its 64-round limit with
mean gain of 0.00157 prize units, above the 0.001 target.

## Defend the big blind

You have already posted 1 big blind (bb). Three players fold. The button
opens to **2.5 bb** and the small blind folds. You have 99 bb behind.
Should you pay another **1.5 bb** to see the board?

1. Choose **Tools → Table → Defend BB**. Or press **Command K**, type
   `defend bb` and choose **Defend the big blind**. Check the price first.
   The pot holds **4 bb**. A call makes it **5.5 bb**. You need to get back
   1.5 ÷ 5.5, or **27.3%** of the final pot on average, including your
   share of any ties. Folding gives up your posted blind.
2. Leave **Shared suits** on and choose **Try a hand**. With this
   setting all four suited versions of ace-king learn one strategy.
   Your Mac trains all six seats.
   Only your two cards appear. Press **1** for **Fold** or **2** for
   **Call 1.5 bb**. The estimates appear after you choose.
3. Read **Net bb** from before the blinds. Fold is −1.000. For example, if calling is
   −0.700, both actions lose chips but calling saves 0.300 bb on average.
   A positive **Call minus fold** favors the call in this sample.
   **Trained mix** shows how often the player took each action in the
   averaged strategy. This is different from the chance to win the pot.
4. Check **Paired SE**. The solver tried both moves on the same fresh
   deals. The standard error estimates how much the difference can move
   from sampling those deals. It leaves out training error. **Too close
   to call** means that the difference is within two standard errors of
   zero. This rule is a reminder about noise. There is no score.
5. Press **G** to see the whole group or **E** for **My cards**.
   The group combines the original deals with their line weights.
   The exact cards use a smaller sample. If the estimates point in
   different directions, start with the group. No suit has a built-in
   edge in this lesson.
6. Choose **Compare suits** or press **S**. Use **Up** and **Down**.
   **Dealt** marks your hand. A pair has six combinations, a suited
   hand has four and an offsuit hand has twelve. **Esc** brings you
   back to your answer. Press **N** for **Next hand** when available.

### Try the same hand two ways

Choose **Back to lesson → Return to chart**, or **Measure hands** from
the opening screen. Select **AA**. Read the extra amount a call earns
over folding across all six ace pairs. Choose **Next** to see A♦ A♣.
The first column below is what you should see with the initial
**Fresh tries** setting of `1048576`. Parentheses give **Paired SE**.

| Call minus fold | Shared suits | Separate suits |
| --- | ---: | ---: |
| All six ace pairs | +3.151 bb (0.093 bb) | +3.104 bb (0.087 bb) |
| A♦ A♣ | +3.192 bb (0.206 bb) | +3.191 bb (0.199 bb) |

For the second column, choose **Back to lesson → Separate suits →
Measure hands**. Now each pair of cards learns from its own deals.
The trained mix can vary by suit. A practice answer uses only the exact
cards. Switching methods preserves each chart for this session.

Choose **Try a hand** from either chart for a question drawn across
eligible hands. **Back to chart** restores your selection. **Back to Table**
returns to your other game, even if you left edits in **Wide ranges**.

### Check a six-seat strategy

After measuring a chart, choose **Back to lesson → Check strategy**.
Each row compares two plans for **one player** over all deals, from
before posting the blinds. The other five seats keep their original
strategies. The challenger learns one move per starting hand at each
decision using 131,072 deals. Both plans then play the same 262,144 new
deals. None of these deals trained the original strategy or priced the
practice chart.

* Select **BB** or use **Up** and **Down**. In the shared model the
  change is **−0.0077 bb** per deal
  (paired SE **0.0019 bb**). In the separate model it gains **+0.1214 bb**
  (paired SE **0.0021 bb**). The challenger can make a worse decision.
  Its failure to improve cannot prove the strategy is optimal.
* With **Shared suits** and **BB** selected, choose **Compare hands**.
  The largest change on the button line is **95o**, nine-five offsuit.
  The trained plan calls **99.58%** of the time. The new plan folds.
  The change of **−99.58 percentage points** describes how often this
  hand calls. Only the seat as a whole has an earnings comparison.
* Select **AA** or use the arrow keys. Choose **Next** to inspect
  A♦ A♣. **96** of the group's **592** fit deals had these exact
  cards. **Prev**, **Next** and **All** switch between combinations and
  the group. The grid gives each combination equal weight. The practice
  chart weights by how likely the players are to reach the decision.
* Click **UTG** to let the first player raise. The button now calls.
  Compare the same two cards against two opponents. Click either player
  to remove them. When all five players fold you win the small blind,
  **+0.5 bb**, without acting. Choose **Back to results** and select
  another seat to explore the rest of the 62 decisions. **Back to lesson**
  keeps the completed check.

### Which hands can I practice?

A hand gets more weight if the other five players are more likely to
take this line when you hold those cards. Holding an ace leaves
one fewer ace for the player on the button. Each draw uses the same measured chart, so a
hand can repeat.

The default run trains on **491,520** deals and measures **1,048,576**
other deals. With **Shared suits**, **1,321** of the **1,326** exact hands
qualify, covering **99.6549%** of the measured line. Change **Fresh tries**
to `262144` and choose **Measure**. Just **1 hand** qualifies, covering
**0.1578%**. With **Separate suits** the same budgets give 1,326 hands
and 18 hands respectively. Restore `1048576` and measure again for the
original chart. The seed stays fixed.

A practice hand needs positive training reach, at least 30 training
deals where the opponents could reach this point and at least 30
effective fresh deals on this line. If a few deals carry most of the
weight, the effective count falls. An untrained fallback anywhere in
the comparison also excludes the hand. **Needs more samples** hides
unsupported estimates in the suit comparison. When no hands qualify,
the chart remains available and practice closes.

**Scope.** All six players start with 100 bb and can hold any two cards.
One big blind is two chips. There are no antes, limps, re-raises or rake.
The only open is to 2.5 bb. A call here ends betting and deals the
entire board. A move that works in this exercise can cost money if a
player can bet again. These are [estimates for one trained
profile](cfr-research.md#dealing-six-full-ranges). To play another
street, try [Button & blinds](button-and-blinds.md).

## Train wide preflop ranges

1. Choose **Tools → Table → Wide ranges**. The **Three seats** example
   trains automatically. **Edit setup** shows stacks of 11, 16 and 21
   chips and `66+,A9+,KTs+,76s:0.5` for each seat. Keep seed 42 and
   choose **Train ranges**. Across 100 batches of 512 tries, training
   accepts 30,422 deals and rejects the rest for overlapping cards.
2. Choose **Raise to 5** to see the next player’s options. If training
   never saw a hand when opponents could reach that decision, the
   **Uniform fallback** gives each action equal weight.
3. Choose **Evaluate**. **Fit** accepts 4,905 deals in 8,192 tries and
   picks an alternative for each seat. Hands without fit data keep the
   trained mix. **Test** accepts 38,615 deals in 65,536 fresh tries.
   It scores both plans on those deals. In each row only one seat switches.

Read **Change** over the whole game. Seat 1 drops from **+0.376770** to
**+0.171864** net chips per deal, a change of **−0.204906**. **Paired SE**
is the standard error of that average change, **0.025029** chips here.
It estimates how much the change could vary on new test deals with
both plans fixed.

**Run evaluation** reuses the same deals with unchanged settings.
Adjust **Fit tries** or **Test tries** to change the budget.
Try **Back to hand → Heads-up → Evaluate** for the two-seat example.

Preflop training assumes no rake and no later bets. It allows 4,096
tree nodes and 20 million tries. Fit and test together allow another
20 million. Large trees can hit work or memory limits earlier.

### Read a six-seat chart

In **Tools → Table → Wide ranges**, choose **Six seats**. Once trained,
open **Chart** (C) and select **AA**. Keep **All 6** selected.

- **Mix** shows how often Seat 1 raises to 5 chips with aces, **99.36%**
  here. **Trained** shows all six pairs had training data.
- **Reached** counts 332 fresh deals with aces among 74,366 accepted
  deals. **Effective** can be smaller later when earlier moves give
  those deals unequal weights.
- On those deals, raising then following trained play earns an estimated
  **3.827 bb** more than folding. **Net bb** starts before the
  blinds. **Paired SE** of 0.183 bb measures sampling uncertainty in
  the difference and excludes training error.

Choose **Next** to inspect one exact pair. **Esc** returns to the hand.

### Compare two rivers

1. In **Tools → Table → Wide ranges**, choose **Blocker demo**. Seat 1
   called, seat 2 folded and seat 3 checked. In **Pick rivers**, replace
   `Kc,9d:2` with `Ac,9d` and choose **Compare**. The two cards now have
   equal input weights. Under **Possible rivers**, the ace of clubs goes
   from **33.33%** before those actions to **14.29%** after them.
2. Choose **Play turn**. Keep both bets at 2 chips and the round limit
   at 128. Choose **Train turn → Bet 2 → Call 2**. The chance of `Ac`
   is now **50.00%**. The smaller number below it is the starting chance.
3. Choose **Start over → Check → Check**. Now `Ac` has **10.95%**.
   Select it to play the river.

Why the difference? Seat 1 often holds `AhAc` after calling preflop.
Those deals rule out `Ac` on the river. Even the folded player’s unseen
cards block draws. Each turn action changes how much weight the model
gives each possible deal, so a bet and call leave a different mix than
two checks. Selecting a hand to inspect leaves the odds alone.

These chances cover only the chosen rivers. The chip strategy keeps
preflop fixed, checks through the flop and allows no raises. **Gain**
measures possible improvement from the turn onward. Turn play supports
2–6 seats and up to 256 remaining deals within the work limits.

## Compare chips and prizes

Choose **Tools → Table → Bubble → Shove to 10 → Fold**. Each seat started
with 10 chips and the blinds are 1 and 2. The big blind holds `AsKd`
and faces an 8-chip call into 13.

- With **Prizes · ICM** and payouts of 60, 40 and 0, folding leads by
  **3.979 prize units**. Net EV measures the change from expected prize
  before posting.
- Choose **Chips** to solve again at the same decision. Calling now
  leads by **1.616 chips**. Switch between **Simple** and **Details**
  without solving again. Hover over an action in Details for full values.

The independent chip model assumes equal skill at one table. Try another
payout in **Edit setup**. List prizes highest first. Unpaid places default
to zero.

## Import a tournament list

Start with **Tools → Tournament ICM → Reset example**. Three players
have 50, 30 and 20 chips. The top two win 60 and 40. The independent
chip model (ICM) estimates how much each seat would win on average if
all players were equally skilled. Seat 1 has half the chips but expects
only **43.57** of the 100 in prizes.

1. Choose **Import list → Prize example**. From Home you can also press
   **Command-K**, type `paste payouts` and open **Tournament list**.
2. Under **Check prizes**, compare **Current** and **With list**. Paying 65 and 35
   increases Seat 1’s average prize to **44.38**. The total stays at 100.
   **Use prizes** replaces only the prizes. Choose **Cancel** to keep
   the starting tournament for the next steps.
3. Open **Import list → Read image…** on Mac. Choose
   [tournament-stacks.png](../examples/tournament-stacks.png) in the
   download’s **examples** folder. You can also drop one image into the
   importer. Compare all three seats in the image with the editable rows.
   Click an image row or press Tab to magnify its original amount.
4. Check **10,000**, **6,000** and **4,000** in order, then choose
   **Use stacks**. Why is Seat 1 still worth 43.57? Everyone gained the
   same proportion of chips. The chance of winning first is still 50%.
5. Open **Import list → Read image…** again. Choose
   [tournament-prizes.png](../examples/tournament-prizes.png). Try changing
   the first prize to `70`. The new pool is 110. Seat 1 now expects
   **48.57**, or **44.16%** of that pool. The image stays unchanged.
   Confirm with **Use prizes** or switch back with **Paste table**.

### Paste two columns

Paste the following lines into **Import list** and choose **Review list**.

```text
Place   Payout
1st     $60.00
2–3     $20.00
```

Both second and third get 20. With the starting chip proportions the
first seat expects 40. Everyone is guaranteed 20 and half the time Seat 1
wins another 40. For chips choose **Stack example** or paste this table.

```text
Seat    Chips
1       10000
2       6000
3       4000
```

- Include a header. Separate columns with spaces, a tab or `|`. Keep the
  numbers in order starting at 1. Use all 2–10 remaining seats and keep
  them in the same order as the calculator. The comparison follows seat
  numbers. Each stack needs 1 to 1,000,000,000 whole chips.
- Enter US dollar prizes highest first with up to two decimal places.
  Enter up to 999,999,999.99 per place. Use a dot for cents.
  Unlisted places receive zero. If there are more
  payouts than seats, add the stacks first. When reducing the field,
  shorten the prize list first. A tie range repeats the amount for
  every place within it.
- Correct numbers on the right. Editing the source table on the left
  discards those corrections. The preview shows every seat when there is room.
  For long tables check the summary and the paid count.
  Paste up to 4 KiB. Each reviewed list must fit the calculator’s
  100-byte field after conversion to plain comma-separated amounts.

### Check an image before use

Use a downloaded, still PNG or JPEG of one two-column table with headings.
Crop out names, extra columns and other tables. The limits are 8 MiB,
8 million pixels and 4,096 pixels on either side. A poker table with
scattered chip counts or a full lobby with extra columns can fail.
Paste a table instead if the crop is unclear.

WSolver uses [Apple Vision](https://developer.apple.com/documentation/vision/recognizing-text-in-images)
on this Mac. It reads the image you select. It does not capture your
screen, upload the file or save the image to your studies. The first
read can take a while. **Paste table** discards the image review.
A previous read may still need to finish before another can start.

Check the headings, the last row, every digit and the total. Gold marks
beside the image flag lower confidence. A high-confidence reading can
still lose a digit or a whole final row. If any places or seats are
missing, try a clearer crop or enter the table yourself. Only
**Use prizes** or **Use stacks** changes the Exact ICM calculation.

## Price a preflop call

Choose **Tools → Tournament ICM → Preflop call → Try 50% wins**.
Keep the example’s 4% tie chance, leaving 46% losses. Seven players
remain and six get paid. You’re the big blind facing a button shove.
Calling adds 8 to 28 chips. The button gets 11 back, leaving 25 to win.
On a tie you get 13 and the button gets 12. **Hand & stacks** shows
the payments and final stacks.

| Stacks at other tables | Call minus fold in chips | Call minus fold in expected prize units |
| --- | ---: | ---: |
| 40 / 17 / 3 | +5.02 | −1.304 |
| 20 / 20 / 20 | +5.02 | +0.502 |

With a three-chip stack elsewhere, folding leaves you a better chance
to outlast someone and get paid. Spreading the same 60 chips evenly
changes the prize decision. The independent chip model (ICM) assumes
equal skill. You supply the showdown odds. **Win needed** holds ties
fixed and gives the break-even chance of an outright win.

Choose **Edit spot**, edit one version 1 JSON object up to 8 KiB,
then select **Use this spot**. List 2–6 dealt seats clockwise. Use whole
chips for stacks before posts. Count everyone remaining, including
outside stacks, up to 10. Use unique IDs of 1–16 ASCII letters, digits,
hyphens or underscores.

Enter at most two raises. Stop before your choice against one all-in
opponent. Calling must close the action and let you win the whole matched
pot. `raise_to` includes your blind and excludes the ante. `paid` is
the amount added on that action.

Enter prizes highest first in whole units. Omitted places pay zero.
`win_bp`, `tie_bp` and `loss_bp` must total 10,000. An optional
`alternate_outside` must keep the same player count and chip total.

## Compare a Hold’em river call

Open **Tools → Tournament ICM → Hold’em**. For each example, Compact
Stock trains separately for chips and for expected prizes. Two players
act and a third still has chips. The prizes are 60, 40 and 0.

1. In **1   Fixed bet**, keep **OOP** for the extra tick (0.25 bb) on
   an ICM split. Chip EV splits ties evenly. Your check with queens
   and your opponent’s 5.25 bb bet into 5.25 bb are fixed.
   Compared with folding, calling gains **1.050 bb** in chips but costs
   **1.820 prize units**. Losing to kings leaves you with fewer chips
   than the inactive player. Both solves met their targets in 40 rounds.
2. Choose **2   Both adjust**. Neither player has a fixed move. With
   **Threes**, compare the bluff rate for chips (50.00%) and prizes
   (62.51%). Select **Queens** to see how often they call a pot-sized bet
   for chips (50.01%) and prizes (44.91%). Both runs hit the 20,000-round
   limit above target. Treat these mixes as provisional.

**Back to ICM** returns to the calculator. These examples have their
own stacks and payouts. To try another game, use **From Study** or
the [Hold’em prize APIs](#price-holdem-for-prizes).

### Fund a Study spot

1. In [Catch a bluff](#take-the-lesson-by-keyboard), choose **Solve in Study → Replace Study**.
   Open **Tools → Tournament ICM → Hold’em → From Study**.
   Keep the **Catch a bluff ledger**. At one tick per bb, **Pre-hand stacks**
   `35,40,20` and **Paid into pot** `5,5,0` fund 10 bb. OOP and IP have
   30 and 35 left, so the effective stack is 30. The third seat sits out.
   **Payouts** `60,40` leave third place unpaid.
2. **From Study** copies the setup and line, leaving the Native result
   in Study. **Compare** runs two fresh Compact Stock solves. Both players
   adapt to chips in one and prizes in the other. At **Study line**, `QdQc` faces
   10 bb into 20. Under **Call 10**, the chip strategy calls **49.99%**
   of the time and the prize strategy **44.93%**. Neither frequency
   measures the chance of winning.
3. Chips met the 0.03% pot target. Prizes show **Round limit** after
   2,000 rounds. Mean gain **0.00086** exceeds the target of **0.00001**
   prize units. The prize strategy is provisional. Chip EV counts from
   the street start. Prize changes count from before the players paid in.

Use **Start** to inspect the opening and **Study line** to return.
For your own unlocked f32 flop, turn or river, choose **Copy Study**
after changing Study. Compact setups keep their method. Use **Edit funding**
to match the pot and effective stack. Every bet must fit whole ticks.
The model assumes equal skill at one table without side pots, rake or bounties.

## Price a knockout

Open **Tools → Tournament ICM → Bounties**. Choose **Reset example**.
Seat 1 covers Seat 2. Each risks 80 chips, and Seat 3 sits out.
The independent chip model (ICM) estimates regular prizes from stacks.

| Field | Example |
| --- | --- |
| Chip stacks | `120,80,100` |
| Regular prizes | `120,60` |
| Whole bounties | `30,20,50` |

1. Keep **50/50 PKO** and **Proportional**. Choose **Seat 1 wins**.
   Seat 2’s bounty of 20 pays 10 cash. The other 10 raises Seat 1’s
   bounty from 30 to 40. **Claimable** is now 20 for knocking out Seat 1.
2. Read Seat 1’s **Total** of 170. Regular prizes contribute 100 and
   cash adds 10. Seat 1 holds 200 of 300 chips, so the model projects
   two thirds of the remaining 90 in bounties, or 60. Seat 1’s bounty
   of 40 is already in that pool.
3. Choose **Seat 2 wins**. Seat 1 keeps 40 chips. Both survive, so no
   bounty pays out. Seat 1’s total falls to 42.47619.
4. Switch to **Cash only**. This keeps regular prizes and immediate
   bounty cash, dropping projected receipts from all three outcomes.

| Seat 1 | Before | Win | Loss | Win rate to break even |
| --- | ---: | ---: | ---: | ---: |
| Proportional | 108.727273 | 170 | 42.47619 | 51.9519% |
| Cash only | 68.727273 | 110 | 29.142857 | 48.9560% |

The rate is (before − loss) / (win − loss). **Cash only** reduces the
cost of losing from 66.25 to 39.58 prize units. Winning still earns 10 cash,
so you need fewer wins to break even. Try **Fixed KO** to pay the full
bounty in cash. The champion collects both final bounties in either format.

Enter 2–10 positive stacks, prizes highest first and one whole bounty per
seat. Use the same units for prizes and bounties. Exclude earlier winnings.
Each list accepts up to 100 bytes. The price assumes equal skill, no posts
and no ties. Future receipts depend on chip share alone. This estimates
the win rate you need without predicting your cards or how anyone plays.
For a game with posts, try the [KO example](#call-with-ace-king).

## Call with ace-king

1. Open **Tools → Push / fold → Bounties → KO example**. Keep **50/50 PKO**
   and **Cash only**. Choose **Compare** and look at **Seat 2 · Call**.
2. Seat 1 shoves with `QdQh`. Seat 2 holds `AcKs` and has already posted
   10 of the 80 chips at risk. Calling costs another 70. Seat 3 sits out.
3. Choose **Proportional → Compare**. Read **Call − fold** in expected
   prize units. **Call if shoved** is how often Seat 2 calls after a shove.

| Model | Call − fold | Call if shoved |
| --- | ---: | ---: |
| ICM prizes | −4.92 | <0.01% |
| PKO · cash (Cash only) | +1.48 | >99.99% |
| PKO · share (Proportional) | −3.27 | <0.01% |

Seat 2 covers Seat 1. Winning pays 15 cash and moves the other half
of Seat 1’s 30 bounty onto Seat 2’s head. A tie returns both posts.
**Show outcomes** gives net changes from before posting.

**Cash only** counts the immediate reward alongside regular prizes.
Calling beats folding because it loses less on average (−2.82 vs −4.30).
**Proportional** also estimates future bounties by chip share. Losing
leaves Seat 2 with just 40 of 300 chips, cutting that future share enough
to favor folding. See the [Rust example](#train-with-bounties) for a
different setup.

## Estimate prizes in a large field

Choose **Tools → Tournament ICM → Large field → Try 512 seats**.
Moving 30,000 chips from seat 512 to seat 1 raises seat 1’s estimated
prize from **44.3042** to **174.7089**. Select **Seat 512** to inspect
the other side. **Restore inputs** returns to your draft.

For your own estimate, enter 2–1,000 positive whole-chip stacks in seat
order and list prizes highest first. A transfer must leave everyone at
least one chip. Choose **Calculate**. This numerical ICM estimate uses
fixed stacks and equal skill. It gives no betting strategy. **Exact table**
handles 2–10 players.

## More Mac examples

- **Equity** → **Preflop** → **Example** compares `AsAh` with `KdKc`.
  The aces have 81.26% equity across all possible boards. **Use Study**
  copies the Hold’em board and starting ranges before any actions.
  In **Omaha 4** → **Example**, each high hand uses exactly two hole cards
  and three board cards. All Equity modes split ties and ignore betting.
- **Tools → Preflop → Raise or shove → Load example → Solve preflop** starts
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
"$solver" replay examples/pokercraft.txt
"$solver" replay examples/all-in.txt
"$solver" replay examples/river.ohh
"$solver" analyze examples/replay.txt examples/analyze.json
"$solver" session examples/replay.txt examples/session.json
```

From a source checkout, run `cargo build --release --locked` and use
`solver=./target/release/wsolver` instead. A single `-` can replace one
input path to read from standard input. For **replay**, **analyze** and
**session**, use a file ending in `.ohh` (any case) for
[Open Hand History](#grade-an-open-hand-history). Standard input uses
the English history reader.

**Replay** accepts a subset of English PokerStars, PokerCraft and
[ACR](#open-an-acr-export) USD
no-limit Hold’em cash histories (UTF-8, up to 1 MiB, one board). Include the
full summary. PokerCraft headers start with `Poker Hand #HD` or `Poker Hand #RC`.
PokerCraft permits rake. Its Jackpot, Bingo, Fortune and Tax fields must
be zero or absent. ACR can show rake and a separate JP Fee.
Cashouts are unsupported. Check each record’s `status` for
errors. Hand amounts are in cents. The `review` decisions use big blinds
(bb). In [the all-in sample](../examples/all-in.txt), hand 202
returns $5 to Ash, shown as a payment of `-500`. Side pots are unsupported.

For OHH, **replay**, **analyze** and **session** accept 2–10 dealt players
under the same [single-pot rules as a fresh Mac import](#grade-an-open-hand-history).
A short call must use the caller’s last chips. Replay returns any excess
and runs out the board. In a hand dealt to more than two players, select
an eligible earlier decision for analysis. The all-in finish has no grade.
ACR follows the same all-in rule as OHH. PokerStars and PokerCraft
still require two dealt players for all-ins.

When all remaining players show their cards, WSolver checks the single
pot against the final board. Replay rejects an award to a weaker hand.
Tied winners’ shares after rake must be within one cent of each other.
Any tied winner can receive an odd cent. If a player still in the pot
mucks or leaves cards undisclosed, WSolver can check the totals without
verifying who won. Knowing your own cards doesn’t count as showing them.
A fold can end the hand without a showdown.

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

**Session** accepts 1–32 requests and returns them in input order.
Append `--jobs 2`, `--jobs 3` or `--jobs 4` to let independent solves overlap.
The default and `--jobs 1` use the original serial format. With two to
four jobs, `parallel` reports `requested_jobs`, `peak_jobs`, `peak_workers`
and `peak_estimated_mib`. Estimates cover tree reservations. Measure
the whole process for actual memory use. In [the sample](../examples/session.json),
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

## Solve your own spot

From a [source checkout](../README.md#build-from-source), run
`cargo build --release --locked`. These commands assume the default Cargo
output directory. For a guided example, [read the river demo](README.md#why-queens-sometimes-call).

```sh
target/release/wsolver estimate examples/turn.json
target/release/wsolver solve examples/turn.json
target/release/wsolver solve - < examples/flop.json
target/release/wsolver preflop examples/preflop.json
target/release/wsolver three examples/three.json
```

Edit a copy of a sample. WSolver uses the native
[chop-solver 0.7.0](https://docs.rs/chop-solver/0.7.0/chop_solver/) spot
and result types. The heads-up `solve` command runs discounted CFR (DCFR)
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

### Read the result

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

- [Preflop](../examples/preflop.json) models opening or folding, facing a
  shove or fold, then calling or folding. It uses a fixed equity table.
  Stacks include posted chips. The starting pot is posted plus dead money.
  The sample stops at 1,000 iterations before reaching its target. The
  Mac example allows 2,000 iterations.
- [Three players](../examples/three.json) supports turn and river spots with
  individual stacks. Players act in array order. All can win the initial
  pot. `gains_pct` gives each player's possible gain, and
  `exploitability_pct` is their mean. A small mean can hide a larger
  individual gain. DCFR has no general convergence guarantee in this game.
  Three-player spots do not accept locks.

### Inspect a Compact strategy

From the extracted Mac folder, run the bundled solver in Terminal.
**Keep the JSON private.** It includes hands, weights and strategies.

```sh
./WSolver.app/Contents/MacOS/wsolver solve-compact examples/river.json pcfr-plus
```

In `nodes[1]`, queens face `bet:10`. Read `actions` in order, then
match them to `strategy` and `ev`. In this run PCFR+ called 49.99% of
the time. Check `stopped` for `target` before using the result.
Compact needs exact action keys and a street start. See the
[method keys and queens walkthrough](compare-cfr.md#solve-one-method-and-inspect-queens)
for legal-deal probabilities and best-response limits.

### Set limits and integrate

- The CLI’s native solves use a private Rayon pool. Set `threads` to 1–64
  (default 2), `max_iterations` to 1–100,000 and `max_seconds` to a positive
  value up to 3,600 (default 60). Time is checked after each iteration.
  Setup, a full iteration, best-response checks and reporting can overrun
  the deadline. Engine `seconds` excludes WSolver’s tree check.
- Heads-up `estimate` reports `tree_nodes`, `total_mb` and `fits` without
  training. `seconds_per_iteration` is the engine's rough two-thread
  projection. `solve` rejects trees that fail the estimate. The budget
  covers nodes, strategy and regret storage, and showdown tables.
  Set `max_memory_mb` to 1–8,192 MiB (default 1,024) for local postflop
  jobs on a 64-bit machine.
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

### Project a preflop line onto a flop

In Rust, `table::heads_up::Prepared::flop` takes a frozen policy, a
completed sequence of seat and action pairs, and three specific cards.
Both players must still have chips to bet. It returns weighted hands
for each seat after earlier moves and card removal. Use them in a
separate Compact study. The [preflop chart](#read-a-heads-up-chart)
keeps its checkdown prices. On Mac, choose [Study a flop](#study-a-flop-from-a-chart).

### Settle a preflop table

```sh
cargo run --release --locked --example preflop_table
cargo run --release --locked --example table_values
cargo run --release --locked --example table_samples
cargo run --release --locked --example table_study
cargo run --release --locked --example table_prizes
cargo run --release --locked --example table_sampled
cargo run --release --locked --example table_evaluate
```

In `preflop_table`, stacks are 5, 10 and 15 chips. The button shoves
for 5. The small blind calls, the big blind shoves for 15 and the small
blind calls for 10 total. Ranks are `[3, 2, 1]` in seat order. Higher wins.
The button wins the 15-chip main pot. The small blind wins the 10-chip
side pot. The big blind gets 5 uncalled chips back. Net changes are
`[+10, 0, −10]`.

This example settles a specified line exactly. It trains no strategy.
The tree supports 2–9 seats, integer chips and up to eight raises, each
with up to four raise targets plus an optional all-in. Each stack must
cover its full ante and assigned blind. Supply one rank per seat at
settlement, even if players still have chips. Play stops preflop without
rake. The example allows 1,000 nodes. The library limit is 262,144.

- `table_values` averages net chip changes for `AcAh`, `KcKs`, `QdQs`
  over 1,370,754 boards. When kings fold, their cards still block the deck.
- `table_samples` compares sampled and exact **gross payouts** for the
  all-in line, including the 5 chips returned. Both examples price a
  specified line without choosing a strategy.
- `table_study` trains the [heads-up shove game](#play-a-preflop-table)
  and reports action frequencies, values and gains. Rust seats start at 0.
- [`table_prizes`](../examples/table_prizes.rs) runs the [bubble](#compare-chips-and-prizes).
  It values each settled outcome in prizes before averaging. If players
  bust together, larger starting stacks finish higher. Equal stacks split
  the prizes for those places.
- [`table_sampled`](../examples/table_sampled.rs) trains on fresh batches of
  random deals for three wider ranges. At each displayed decision, coverage
  counts hands seen when opponents could reach that point. A fallback row
  has no such observations. This run measures neither payoffs nor gains.
- [`table_evaluate`](../examples/table_evaluate.rs) reproduces both
  [Wide ranges examples](#train-wide-preflop-ranges). Rust seat 0
  corresponds to seat 1 in the app. A fitted reply can lose chips.

Exact Table allows up to 65,536 candidate hand pairs heads-up. For
three or more seats the caps are 20 million candidate boards and
1,048,576 potential finish orders across all deals. The estimates
include overlapping hands. At nine seats, two candidate deals fit these
limits, but four exceed the order cap. The desktop also caps the tree at
32,768 nodes. If training is too large, reduce hands, raises or rounds.

### Condition a sampled line

```sh
cargo test --release --locked --doc Report::condition
```

`table::sampled::Report::condition` takes a completed preflop line
and weighted flops or complete boards. It multiplies each legal deal’s
weight by the probability of each observed action, including folds, under
the frozen sampled strategy. In the example the small blind folds. If that
seat held `KcKs`, a river of `Kc` is impossible. The folded cards stay
hidden but still block that board.

You get the probability of the line on the selected boards and a list
of compatible deals whose weights sum to one. Use the same line with
`table::streets::Tree::after_preflop` and pass the deals to
`table::train::streets::Plan::new`. Conditioning is exact for the supplied
strategy, which assumed a check-down after preflop.

For explicit frequencies, `table::Tree::condition` takes a range for
each seat, a complete preflop line and the selected boards. Supply a
normalized row in legal action order for each requested hand. The
six-seat `table::cash::six_max` example changes how often two hands
fold early. Their cards still block later deals, changing the big
blind’s price against the button’s bet. The frequencies are assumptions.
A call runs out the board without more betting.

### Price and train three-seat turns

In Rust, `three::Game` starts on the turn with weighted, disjoint deals
and every legal river. There are no raises, locks or rake. Run the
worked example from the source checkout with
`cargo test --release --locked --doc three`.

- `Profile::price` changes just the acting hand’s next move and keeps
  later play fixed. Values count from the turn start. `Profile::evaluate`
  lets each player change all their choices against two fixed opponents.
- `Game::training_quote` estimates work and memory. `Game::train`
  alternates seats for the requested rounds and measures the returned
  average strategy. Check each player’s gain separately. A small mean
  cannot certify a three-player equilibrium.

### Follow betting through the river

```sh
cargo run --release --locked --example table_streets
cargo run --release --locked --example street_deals
cargo run --release --locked --example street_plan
cargo run --release --locked --example train_streets
cargo run --release --locked --example prize_streets
cargo run --release --locked --example pot_limit
```

[`table_streets`](../examples/table_streets.rs) follows three players
through a flop raise, a checked turn and a river all-in. With supplied ranks,
the two remaining players tie. The odd chip goes left of the button.
Net changes are `[8, 9, -17]` in integer chips. `table::streets::Tree`
allows 2–9 seats, up to eight betting levels per postflop street and
262,144 nodes, with no rake or prize model.

[`street_deals`](../examples/street_deals.rs) uses
`table::deals::streets::exact` to combine private ranges with a finite
set of weighted boards. Supply either complete boards or flops with every
legal ordered turn and river. Card conflicts change the starting odds.
One selected river blocks `KcKs`. The chance of holding those kings
is 60% with the selected boards and 66.67% with all continuations of the flop.

The limits are 4,096 input boards and 1,048,576 candidate scenarios before
removing overlaps. Use `Scenario::key` with the seat and public betting line.
The key contains only that seat’s hand and the public cards visible so far.

[`street_plan`](../examples/street_plan.rs) builds a
`table::train::streets::Plan` in Rust. With `AcAh`, the player sees the
same turn in all five scenarios, so they share one decision row. Each of
the three rivers gets its own row. The plan caches payouts by terminal
node and finish order.

[Several flops](#compare-several-flops) uses `Plan::solve_grouped` and
`Plan::solve_prizes_grouped`. These Rust methods combine
deals with the same private hands, public cards through the last decision
and finish order. They keep the original rows and price only the supplied
deals. Rounding can change close choices.

[`train_streets`](../examples/train_streets.rs) calls `Plan::solve` on
the nine legal scenarios in [All streets](#play-all-streets). It prints
the button’s strategy and action EVs from the blinds to each river.
Seat 0 is the app’s Seat 1. Each tick is one chip.

[`prize_streets`](../examples/prize_streets.rs) runs the same game with
`Plan::solve_prizes`. Only the three players at this table compete for
60, 40 and 0 prize units. The independent chip model (ICM) converts final
stacks into expected prizes. After 256 rounds, mean gain was 0.02697
prize units, above the 0.001 target.
[Try the prize game on Mac](#compare-prize-decisions).

In Rust, `Plan::solve_field` accepts a `TournamentField` with 2–6 dealt
seats and up to 10 players total, including outside stacks that stay fixed
while their expected prizes change.

[`pot_limit`](../examples/pot_limit.rs) follows heads-up pot-limit betting
from flop to river. In Rust, `pot_limit::Menu::percent` accepts up to four
whole percentages from 1 to 100. Bets use the current pot. Raise increments
use the pot after calling. Facing 10 into 10, call 10 to make 30, then
raise by 100% of 30 to reach 40 total.
The example settles a fold and tries each supplied showdown ordering.
For hand evaluation and training, see [Omaha strategies](#test-an-omaha-strategy).

### Split a pot among several players

```sh
cargo run --release --locked --example multiway_equity
cargo run --release --locked --example multiway_equity -- '' AsAh KdKc QdQc
cargo run --release --locked --example sample_equity
```

For `multiway_equity`, give a board followed by 2–9 Hold’em ranges.
Use `''` before the flop or give three, four or five board cards.
The default turn has five legal sets of hands and 42 possible rivers
each, for 210 completed deals.
The second command gives aces 67.23% equity over 1,370,754 boards.

Each legal deal gets the product of its hand weights. Equity includes
each winner’s share of ties in one pot without betting, side pots or rake.
The example uses two workers and allows 2 million candidate deals.
The library allows 1–64 workers and up to 20 million candidates.
The estimate removes hands blocked by the board and counts all possible
board completions. Hands that overlap between seats still count against
the limit. Narrow the ranges if the estimate is too high.

Use `sample_equity` for the [wide preflop estimate](#sample-wide-ranges).
It accepts the same board and range arguments.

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

### Measure equity after a bet

```sh
cargo run --release --locked --example line_equity
```

In [this river example](../examples/line_equity.rs), aces bet 5 bb,
kings check and threes bluff a quarter of the time. Facing the bet,
`AsAh` blocks `AsAd` and beats every remaining bluff. The other hand,
`TsTd`, accounts for 81.82% of deals at this decision but has only
11.11% equity.

`Solved::line_equity` uses the reported strategies, including locks and
provisional results. It counts legal runouts with no more betting or rake.
Each hand gets half of ties. An unreachable decision returns `Ok(None)`.

### Check a draw card by card

```sh
cargo run --release --locked --example hand_features
```

The [first hand](../examples/hand_features.rs) matches the [draw in Equity](#count-a-draw-once).
Read `Shared` to see which cards complete both draws.

### Count flops before betting

```sh
cargo run --release --locked --example flops
cargo run --release --locked --example flop_study
```

[`flops`](../examples/flops.rs) weights all 22,100 flops using both Hold’em
ranges. Blocked boards have zero probability. Coverage is the chance of
matching the filter, such as a pair with three different suits. Individual
probabilities within that selection assume the filter already matched.

[`flop_study`](../examples/flop_study.rs) compares the four live boards
among the [five picks](#browse-flops). Only complete rows that met the
target enter the mean. At the start each row counts by its deal probability.
Facing a shove, multiply that weight by the chance of a shove on that board.
Even a frequent call counts little if the opponent rarely shoves there.
Use `reports::flops::strategy::compare_all` for every opening decision
in one batch and `Batch::report` to look up a line by its action keys.

In Rust, opt in with `reports::flops::strategy::archive::compare_all`.
Keep the original spot, engine and ordered flop list for `archive::restore`.
It restores reports and drills without solving again. The cache holds
no optimizer state. Capture uses the comparison time budget. The **32 MiB**
cache cap is separate from drill memory and temporary snapshot space.
If caching fails, the comparison set remains usable. Only restore trusted
local bytes. A checksum can detect damage but cannot authenticate the data.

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

### Reopen a report or play a hand

```sh
cargo run --release --locked --example reopen
cargo run --release --locked --example reopen_compact
cargo run --release --locked --example play_hand
cargo run --release --locked --example fresh_board
```

`reopen` demonstrates the Rust snapshot API behind [Saved solutions](#reopen-a-saved-solution).
It restores a public report in memory given the matching input spot.
It requires a street start without locks or `root_values` and saves no
training state.

[`reopen_compact`](../examples/reopen_compact.rs) saves a Compact v2
report with `Solved::compact_snapshot`. Give `Tree::restore_compact` the
same spot, schedule and suit mode. The example checks the restored bytes
and builds a river setup after two checks.

`play_hand` scripts a turn call, keeps the opponent’s hidden cards
fixed and solves the river afresh. Winning the hand can still mean
losing expected value on the call.

[`fresh_board`](../examples/fresh_board.rs) repeats the queens decision
on a seeded river. It draws the board and deals the hands with separate
seeds. Compare the call’s EV loss with the showdown result.

### Check card removal on the river

```sh
cargo run --release --locked --example distribution
cargo run --release --locked --example river_values
```

`distribution` uses the [shared ace](#compare-ranges) with a different
betting rule. Only aces bet, always 5.25 into 10. The bet occurs on 40%
of deals. Facing that bet, IP must hold tens because the other hand
shares the ace of spades.

`river_values` checks win, tie and loss weights and showdown values
against direct enumeration with 1,081 hands per seat. It times updates
for one seat on a prepared river, including a separate fold case.
Those timings exclude setup and the pairwise check.

### Try the compact trainer and suit maps

```sh
cargo run --release --locked --example cfr_methods
cargo run --release --locked --example predictive
cargo run --release --locked -- compare-cfr examples/river.json
cargo run --release --locked -- compare-cfr examples/river.json --predictive
cargo run --release --locked --example shared_solve
cargo run --release --locked --example compact_solve
cargo run --release --locked --example compact_reports
cargo run --release --locked --example compact_study
cargo run --release --locked --example compact_locks
cargo run --release --locked --example locked_suits -- 4 3
cargo run --release --locked --example compare_sizes
cargo run --release --locked --example suit_orbits
cargo run --release --locked --example shared_layout
```

[`cfr_methods`](../examples/cfr_methods.rs) gives the six standard methods
80 rounds each on the same turn. Read the gap, each player’s gain in
chips, learned bytes and elapsed time. [`predictive`](../examples/predictive.rs)
solves a suited turn with each predictor and reopens each Compact report
in memory with the same method and requested suit sharing.

[`compare-cfr`](compare-cfr.md) uses your JSON limits. Add `--predictive`
last to include the three forecasts. Check `target_hits` before comparing
times. A `memory_limit` entry means the solver skipped that method.
The river example allows 20,000 rounds per method.
Set `max_iterations` to 1500 and `isomorphism` to `false`
in a copy to match the [lab exercise](#compare-training-methods).

[`shared_solve`](../examples/shared_solve.rs) repeats the
[Solver lab comparison](#compare-suit-storage) with
`Trainer::new` and `Trainer::with_suit_sharing`. Read `storage_mode()`
for the actual method, `payload_bytes()` for learned arrays and
`estimated_bytes()` for the logical budget. Without interchangeable
future cards the trainer keeps separate storage.

[`compact_solve`](../examples/compact_solve.rs) runs
`wsolver::postflop::Trainer` on the heads-up flop and river samples. Compare the
root frequencies and gap for `Stock`, `Hs15` and `Hs30`. On the flop,
`Hs15` and `Hs30` reach the 200-iteration limit above the 0.2% pot target.
This example uses separate suits. On flops and turns a private pool
can prepare boards and split larger chance branches across workers.
Small branches stay serial. This example starts the street without rake.
[Cash games](#compare-cash-fees) uses `Trainer::run_raked_with_reports`
to compare the two fee rules on its own setups.

[`compact_locks`](../examples/compact_locks.rs) fixes one hand’s play
on the starting street. Queens’ call EV falls to −10 bb without bluffs
and rises to +20 bb without value bets. The gap measures only permitted
deviations. Locks can reduce the number of interchangeable suits. A locked
result cannot be saved as a snapshot.

[`locked_suits`](../examples/locked_suits.rs) compares the costs of
shared and separate runouts for four sets of rules. Run with one or
four workers and compare the [Mac measurements](locked-suits.md#reproduce-the-measurements).

Compact needs a starting pot of at least `1e-6`. For each range, divide
its smallest positive weight by its largest. The product of those two
ratios must be at least about `1e-24`. This check applies to the starting
ranges. Later actions can make a hand rarer.

[`compare_sizes`](../examples/compare_sizes.rs) calls
`reports::sizes::compare` for the [Hold’em river bluff](#compare-opening-sizes).
Read the legal actions, EVs in chips and stop reasons for each distinct
game. Here a clear lead requires the estimated value intervals to be
more than 0.00070 chips apart.

[`compact_reports`](../examples/compact_reports.rs) uses
`Trainer::run_with_reports` for every decision on the starting street.
It reports each hand’s reach, action frequencies and net EVs from the
start of the spot. Facing the 10 bb bet, `QsQh` calls about half the time.
EV is unavailable when no compatible opponent reaches the line.
[Study](#choose-a-study-solver) lets you follow decisions on the
solved street. Solver lab’s [Edit lines](#edit-lines) compares mixes
at a decision available in both games.

[`compact_study`](../examples/compact_study.rs) reads the queens call
through the navigation API. In a separate turn example, it solves a new
river after two checks using the ranges that reached that line.

[`suit_orbits`](../examples/suit_orbits.rs) uses
`wsolver::equity::symmetry::Symmetry` on `Qs 9s 4s 2s`. Here,
22 representatives cover 48 possible rivers before private cards are
removed. `inverse_rows` maps each physical hand to the corresponding
representative row for check-down equity. The map checks the board and
weighted ranges. Any locks, strategies and reach weights must also
respect the suit swap before you reuse a value.

[`shared_layout`](../examples/shared_layout.rs) uses
`wsolver::postflop::sharing::Plan` on `As 8s 3s`. Grouping equivalent
turn cards leaves 23 representatives for 49 cards. This example inspects the
layout alone. Use `shared_solve` above for a training run.

### Restrict a betting menu

For the Rust equivalent of [Edit lines](#edit-lines), use
`navigation::Tree::removal` with the starting-street line, acting seat
and exact bet or raise key.
Pass removals from the same tree to `Tree::restrict`. Each applies to
every hand at that decision. Remove a shove explicitly. Checks, folds,
calls and later street menus stay intact. Start without locks.

Use `Restricted::estimate_compact` to check memory with reports, then
`Restricted::solve_compact` to train both seats from the street start.
The result stays in memory. Gains cover only the remaining actions.
Solve the original game separately to compare the two menus.

### Price one action two ways

In Rust, pass a `postflop::Selection` (opening line, actor and exact
cards) to `Preflight::continuation_bytes` and
`Trainer::run_with_continuation` for an unraked Compact solve.
Both columns hold the opponent’s average strategy fixed. `profile_loss`
assumes you follow the model later. `best_later_loss` lets you take the
best allowed replies later. Each compares moves under its own rule.

To include delayed averaging, use
`Preflight::trial_continuation_bytes` and
`Trainer::run_trial_with_continuation` with the same selection and
`Trial`. Use `Trial::Regular(method)` for the nine regular choices.
`Trial::Wop` needs at least 501 rounds. Read
`Trial::averaged_rounds` for the number included in the average.
The [hand comparison](hand-methods.md#reproduce-the-prices) uses
the same API to price the exact cards and the recorded line.

For example, take `8h8d` in `88` against `AA` on `Ts 7d 3c`, pot 6 bb,
57 behind. Allow half-pot bets on every street and one raise on the
flop. Include a half-pot raise and the fixed flop sizes used here.
After a bet of 2 and a raise to 6, calling 4 more trailed folding by
**24.88 bb** following the model and **3.05 bb** with best later play.
In this Stock solve targeting 0.1% of the pot, the joint probability
of the hand and line was **0.0134%**. A small whole-game gap gives no
error bound for either price. If no compatible opponent reaches the
line, both prices are absent. Study and Practice keep their usual values.

### Continue a Compact solve

For the desktop exercise, see [Refine a live solve](#refine-a-live-solve).
In Rust, `navigation::Tree::compact_session` retains a trainer. Its
`advance` returns progress on pause or a navigable `Solved` at a stop.
The lower-level `wsolver::postflop::Session::new` keeps a Compact trainer
in memory.
Call `advance` with an absolute round limit and target. Return
`ControlFlow::Break(())` from the callback to pause at a measurement.
Read `latest()`, then call `advance` again to continue with the same
training state. HS-15 and HS-30 require the original round limit. A hard
cancel or deadline closes the session. [Saved solutions](#reopen-a-saved-solution)
contain reports only.

For private checkpoints in Rust, `postflop::Session::write_checkpoint`
and `read_checkpoint` preserve any of the nine Compact methods on the same build.
Use a full street start without rake, locks or root values. Keep the
original spot and requested sharing mode with the stream. The navigation
API supports round one and multiples of ten via
`CompactSession::write_checkpoint` and `Tree::restore_compact_session`.
See the [restart comparison](cfr-research.md#can-i-switch-methods-when-i-reopen-a-study).
Use trusted local storage. The [Mac studies](#save-live-progress) use
separate directories and versioned recipes with `navigation::local::save_study`,
`preview_study` and `restore`. The app has no Rust checkpoint import command.

The [desktop estimate](#estimate-compact-memory) uses
`postflop::Preflight::new` to plan the layout before allocating training
arrays. Rust callers can reuse one layout across methods with `estimate`,
try any supported thread count with `estimate_for` and read the separate
training-only cost. The solver budget excludes temporary builders, worker
stacks and allocator overhead. Resident set size (RSS) measures physical
memory used by the whole process.

`ChanceWork::Runouts` counts outer branches that split at that thread
setting. Actual CPU use and speed vary. On a starting river,
Compact prepares the single board on the calling thread without a worker
pool. This path also runs under the desktop’s background solve.

On a solved starting river, Rust callers can use `Solved::river_response`
to inspect both seats and `Solved::preview_river` to replace the mixes of
several exact hands at one decision. Both evaluate the stored strategy
within its tree and locks. In Study, [preview a class](#preview-a-class)
or [try a different move with one hand](#try-a-different-move).

### Price a live river hand

The [live inspector](#inspect-a-live-strategy) uses
`CompactSession::price_river` and `price_turn`. Pass the current measured
revision, ordered actions and physical deals from `inspect`, actor,
two cards, limits and cancellation flag. Discard replies when the
session, revision, line or hand changes.

Default price limits allow one second with cooperative checks. The
river allows 2 MiB and 8 million work units, the turn 4 MiB and
32 million. These limits cover the read separately from training.
An over-budget request returns no partial prices.

### Compare river training schedules

```sh
cargo run --release --locked --example river_study
cargo run --release --locked --example raked_river
```

Study’s **Native** method and the `solve` command use Chop’s discounted CFR (DCFR).
The [river study](../examples/river_study.rs) also runs
`wsolver::river::Trainer` on a fixed heads-up river without rake. This
trainer runs serially. Compare the fixed exponents in `Stock` with
`Hs15`, which varies them over the planned iteration budget. Check the
measured gap for each run.

The [fee example](../examples/raked_river.rs) uses the same trainer’s
`run_raked` with `Schedule::Stock` for both cases in the
[Quick river comparison](#compare-river-fees). It prints expected rake,
best-response gains and each hand’s action frequencies and EVs.

### Test an Omaha strategy

```sh
cargo run --release --locked --example omaha_runouts
cargo run --release --locked --example omaha_profile
cargo run --release --locked --example omaha_train
cargo run --release --locked --example omaha_orders
cargo run --release --locked --example omaha_sweep -- --methods 3
cargo run --release --locked --example omaha_locks -- --methods
```

The Rust library and the [Mac explorer](#explore-omaha-streets) train
heads-up pot-limit Omaha high (PLO4) from the flop, turn or river.

- [`omaha_runouts`](../examples/omaha_runouts.rs) counts legal cards with
  weighted ranges. Holding `Kc` rules out that river. Holding `Ks` blocks
  the opponent’s kings, leaving `Kc` available on 1 of 40 rivers (2.5%).
- [`omaha_profile`](../examples/omaha_profile.rs) evaluates a fixed
  strategy and each seat’s best response. Facing a pot bet with
  `KhQhJcTc`, calling costs 2.8 ticks of EV relative to folding.
- [`omaha_train`](../examples/omaha_train.rs) trains for 4,096 rounds
  without a target. Facing a bet of 100 ticks, queens call 67.09% on
  the turn with more betting possible. A separate solve starts on a
  blank river with the original stacks and ranges. Queens call 48.45%.
  The measured gaps were 0.0862% and 0.4782% of the pot respectively.
- [`omaha_locks --methods`](../examples/omaha_locks.rs) compares the
  [cost of five bluff rates](omaha-locks.md#reproduce-the-method-choice)
  with the gains available after lifting the restrictions on the same strategy.
- [`omaha_sweep --methods 3`](../examples/omaha_sweep/methods.rs) compares
  nine methods on ten games with one worker and alternating updates.
  See [the data and timing protocol](omaha-methods.md).
- [`omaha_orders`](../examples/omaha_orders.rs) compares simultaneous
  updates with alternating updates where IP sees OOP’s new strategy.
  After 4,096 Stock rounds in this river game, queens called 48.448%
  and 50.024% respectively. The equilibrium frequency here is 50%.

In Rust, use explicit hands. The deal builder allows up to 1,024 hands per seat
after board blockers and 1,048,576 candidate hand pairs and runouts
combined before excluding shared hole cards. Training has separate work
and memory limits. Check `Prepared::train_estimate` before increasing
the round limit.

### Evaluate Omaha play in prizes

```sh
cargo test --release --locked --doc prizes
```

In this Rust example, two players each put in 10 chips from stacks of
40. A third sits out with 20. Facing a 20-chip bet into 20, a call wins
40% of the time. Calling gains 4 chips over folding. With prizes of 60
and 40, that same call costs about 2.36 expected prize units.

`icm::postflop::Table` prices each outcome before averaging. For four-card
Omaha, `equity::omaha::postflop::Prepared::prizes` builds a
`PrizeEvaluator`. Its `evaluate` method compares a supplied strategy with
each active player’s best response in prize units. For a custom tournament,
`equity::omaha::postflop::navigation::PrizeExplorer::solve` trains once.
Use `replay` to follow public actions without retraining. The desktop
[Prize example](#call-for-chips-or-prizes) uses a fixed tournament.

### Price Hold’em for prizes

The Mac tool offers [preset rivers](#compare-a-holdem-river-call)
and [a copy of your Study setup](#fund-a-study-spot).
In Rust, supply your own unraked heads-up Hold’em game and regular prizes.
`icm::postflop::Table::holdem_cache` checks the pot and stacks against
the funded table and prices folds, wins, losses and ties. Specify ticks
per bb and who gets an odd tick on a split.

- `navigation::Solved::river_prize_response` is available only in Rust.
  It keeps the chip strategies from a starting river (Native or Compact,
  including reopened results).
  It prices that play and each seat’s best permitted response to the
  fixed opponent, one seat at a time.
- `postflop::prizes::solve` trains new Compact strategies for prizes
  from a flop, turn or river. Turn off `root_values`. Set a mean gain
  target in prize units instead of a percentage of the pot.

Net values measure expected prize changes from before funding the pot.
Only two seats act. Other stacks can gain or lose prize equity, so the
two changes need not balance.

### Study an Omaha river or tournament payouts

```sh
cargo run --release --locked --example plo_river
cargo run --release --locked --example tournament -- 50,30,20 60,40 1 2
cargo run --release --locked --example field_icm
```

`plo_river` solves heads-up Omaha high with four hole cards. It allows
checks, bets up to the pot or remaining stack, folds and calls. There are
no raises or rake. It runs both [Omaha river examples](#price-an-omaha-bluff).
The gap measures the mean best-response gain as a percentage of the
starting pot. Only `Target` means the solve met its goal.

Append `-- THREADS MAX_ITERATIONS` for 1–64 workers and 1–100,000 rounds.
The [work limits](omaha-river.md#work-and-memory-limits) depend on the
ranges and number of bets. The [method comparison](omaha-river.md#repeat-the-comparison)
includes games with 178,365 hands per seat.

`tournament` takes 2–10 positive stacks, prizes in descending order and
two optional seat numbers starting at 1. The independent chip model (ICM)
assumes equal skill. Expected prizes use the payout units. The example
pays 60 and 40, then zero. Seat 1 risks 30 chips against seat 2. This
comparison transfers the smaller stack and assumes no ties or dead chips.

[`field_icm`](../examples/field_icm.rs) starts 512 players with 100 chips
each and pays five places. Transferring 50 chips from seat 2 to seat 1
raises seat 1’s estimated prize from 22.461 to 33.657.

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

### Train with bounties

From a source checkout, run the example in `src/icm/shove/bounty.rs`.

```sh
cargo test --release --locked --doc solve_with_bounties
```

`wsolver::icm::shove::Spot::solve_with_bounties` trains a shover and a caller.
This example uses the [calculator stacks](#price-a-knockout) and Proportional
pricing. Seat 1 covers Seat 2. With posts of 5 and 10 included in the
stacks, the shover loses about 3.801 expected prize units by folding
and gains 61.273 by winning at showdown. Both changes start **before
posting**. A tie returns the posts.

Use `Utility::Icm` for regular prizes. Pass a whole bounty per seat to
the method. Each post must be nonnegative and below the smaller active
stack. Only the two active seats get cards. Other stacks affect prizes.
Read each player’s gain separately in prize units per legal deal.
Idle players can benefit from an elimination, so the gains alone
cannot certify an equilibrium.
