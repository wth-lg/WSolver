# Find a costly river fold

Hand **#103** lost **$4.50**, or **9 big blinds**. Its river fold shows
an estimated loss of **9.184 big blinds**. How can one move give up
more value than the player lost in the whole hand?

The cash result counts money already put in the pot. The grade compares
what you could do **at the decision**. With the sample ranges and no
rake, calling would earn an estimated **9.184 bb more than folding** on
average. The history never shows the other player's cards. You can't
tell who would have won this particular call.

[Recheck that price at a tighter target](session-speed.md#check-a-close-choice)
to see why two ways of grading a hand can favor different moves.

## Play the hand again

Start with the examples on a fresh launch. If you have an import open,
[save the list and queue](local-tools.md#resume-a-saved-queue) before
replacing them. WSolver runs the lesson locally.

1. Choose **Review → Session → Load sample queue → Grade session**.
   With the default budget we saw **3 of 5 graded**. Choose **Close**.
2. Choose **Board report**, or press **Command-K**, type `board report`
   and press **Return**. The three example hands contain **eight**
   postflop decisions by the player marked as Hero in each history. Hand #102
   ended before the flop.
3. Choose **By high card → Total loss**. Open **Details** for
   **River · Queen high**. The board is T♠ 7♦ 3♣ 2♥ Q♠ on both rows.
   The check and the fold are separate choices. Only the fold has a
   grade in this sample queue.
4. Choose **Retry graded**. You have 8♥ 8♦. Calling 9 bb into a pot
   of 27 bb makes a 36 bb pot. A call breaks even at 9 ÷ 36 = **25%**
   equity. Choose **Call 9 bb** to compare it with the fold.
5. Choose **Back to report → Back to patterns → Loss filter**. Pick
   **Loss ≥ 1 bb**. Only the fold remains. **Retry report** practices
   the matching grades across every page, even when the report is sorted
   by something else. The drill keeps earlier decisions from the same
   hand first and counts your first attempt.

For an explanation of the call, use **Inspect** on the fold, then
[grade that decision and open it in Study](local-tools.md#open-a-graded-hand-in-study).
[Results](local-tools.md#read-recorded-results) shows actual money won and lost.

## Why three river choices come from two hands

The examples give these counts before you set a loss filter.

| Board at the decision | Recorded choices | Graded in the sample queue |
| --- | --- | --- |
| Flop, unpaired, all suits different | 3 | 0 |
| Turn, unpaired, all suits different | 2 | 1 |
| River, unpaired, two of a suit | 3 | 2 |

On the river, #101 contributes a bet. In #103 you checked, faced a bet
and folded. **By board** groups the two hands together even though the
stakes and the highest cards differ. **By high card** separates the ace-high
and queen-high rivers. **By line** compares the postflop action sequence,
position, big blind and price to call. None of these views groups a flop
by a card dealt on the turn or river.

The [sample queue](../examples/session.json) includes a preflop-only
hand and a second request for the same fold. They don't create extra
grades. The multiway flop in #101 counts as an observed decision even
though the heads-up grader can't price it.

## Grade both moves from one hand

Try this separately with the examples and an empty queue.

1. Choose **Review → Filter → Board filters → Two → Apply**.
   Two records match. Choose **Board report → By high card**. The report
   follows your active Review filter. Open **Details** for the queen-high
   river.
2. Choose **Add group**. Enter `88,77,66,55` for the player who acts first
   (**OOP**) and `Q8s,KJs,AJs` for the player who acts second (**IP**).
   These are assumed ranges at the start of the river. Keep the two
   decisions selected and choose **Add selected → Grade session**.
3. The check shows **0.000 bb** of EV loss. The fold shows **9.184 bb**.
   Choose **Close → Board report → Loss filter**. **Graded only** counts
   both moves, including the check. **Ungraded only** counts the bet in
   #101. A minimum loss of **0.1 bb** keeps only the fold.

A dash means the model has no grade. It can mean a move was never queued,
was unsupported, or missed the solve target. Only grades that met the
target enter the loss columns. Thresholds apply to each estimate before
rounding. Adding estimates from several decisions can count the effect of
later play more than once.

**Add group** keeps the exact choices in the group. **Add matches** uses
the broader Review filter and is available in **Current filter** with
**All decisions**. Check the eligibility reasons, ranges and remaining
space before adding. A queue holds 32 choices. Cancel keeps the existing
grades. Adding clears them, so choose **Grade session** again.

## Find a board you remember

Use **Review → Filter → Board filters**. The live count measures records.
The report counts your decisions in matching records. Switch to **All
hands** to compare against the entire list.

| What you remember | What to enter or select |
| --- | --- |
| Ten of spades, seven of diamonds and some three | `Ts 7d 3` or `10♠ 7♦ 3` in **Cards on the board** |
| Two queens, suits unknown | `QQ` |
| The ace of clubs and one other ace | `Ac A` |
| A board with a pair or two pairs | **1 or 2 pairs** |
| A full house, trips or quads | **Trips or more** |
| Exactly two cards in the most common suit | **Two**, including boards with two hearts and two clubs |
| A ten-high board on the turn | **Turn → Ten** |

Searches ignore card order. Each specified card uses a different place
on the board. Use the search field above the hand list for **your**
cards. Combine board choices with dates, marks or a sequence of actions.
The sequence must occur on one street. A decision in the report must end
the selected sequence on a matching board.

**Any street** opens the first matching street in replay. A hand may
match because of a later runout with no decisions left. Such a hand can
appear in the list and contribute no choices to the report. In #103 the
flop and turn are ten high, then the queen changes the river group.

A [saved Review copy](local-tools.md#save-a-week-in-review) keeps the
hand filters. Reopening **Board report** starts a new view of those hands.
After **Inspect** or **Replay**, choose **Session** to return to your
place in the existing report.

## Check the numbers

From the source folder run these read-only commands.

```sh
target/release/wsolver replay examples/replay.txt
target/release/wsolver session examples/replay.txt examples/session.json
```

Read `hero_net` in cents in the replay and `ev_loss_bb` on graded rows
in the session. The first number is the result of the whole hand. The
second depends on the chosen ranges, available actions and solver target.
