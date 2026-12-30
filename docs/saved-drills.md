# Save a drill for tomorrow

Suppose you stop after folding K♦ Q♦ in [Call or fold?](call-drill.md).
You can pick up at the next question, try the same five hands again or
keep the bet and draw another five. Saved drills live on this Mac.

## Save your place

1. On Home, choose **Call or fold?**. For this example start at hand one
   and press **1**. The button wins the pot. Press **N** to deal J♦ 7♥.
2. Choose **Save drill** or press **D**. Check the board and the count,
   **1 of 5 answered**. Type `My Queens` and press Return. Choose
   **Resume practice** or press Return again.
3. Go to **Home → Saved drills**, or press **Command-K** and search
   for `saved drills`. Choose **My Queens**. The preview shows the flop,
   the big blind, the 34.5 bb pot and the 11.5 bb call.
4. Choose **Continue at hand 2** to see J♦ 7♥. Press **S** to review
   the original fold. Press **Esc** to get back to the question.

**Save drill** works on a question or its feedback. Back out of Results,
hand selection, retries from the results list or the rest of the hand
to return to that screen. A retry never replaces your first answer.
To start from another bet, choose **Practice here** in
[Follow actions](streets.md) and save from that decision.

## Choose what to play

| On the saved list | What opens |
| --- | --- |
| **Continue** | Your first unanswered hand. Earlier first choices still count. |
| **Review results** | All five first answers when the set is complete. Select a hand and retry it. |
| **Replay set** | The same starting deal and draw sequence with a blank score. See your comparison in Results after answering. |
| **New hands** | The same board, seat and bet with another sequence of deals. You might see the same cards again. |
| **Resume attempt** | The question or feedback you left when returning to the list in this window. |

Opening another set from the list ends the paused attempt. So does
closing the window or changing the saved entry. Save first to keep
your work. Starting **New hands** again after closing the app may
reuse a previous sequence if you never saved it.

## Compare first answers

On a fresh **Call or fold?** set, try the five answers `12122`.
Press **N** between hands. After answering the fifth, save a new copy
called `First try`. Open it in **Saved drills**, choose **Replay set**
and play `21211`. Press **S**. With the original bet and training settings
you should see these estimated costs per choice in big blinds (bb).

| Hands graded both times | Saved | Replay |
| --- | ---: | ---: |
| First hand only | 25.27 bb | 0.00 bb |
| All five | 11.29 bb | 3.73 bb |

Lower is better. On the first hand the price of folding is the difference
between what calling and folding earned on average against the same
opponents. [Check the two estimates](call-drill.md#read-your-first-result).
The comparison only includes matching hands graded on both attempts.
A close or [poorly supported decision](line-sampling.md#try-it-on-the-mac)
stays out of both averages. Two scores on five familiar deals tell you
which decisions changed. They cannot predict your win rate.

This drill uses a sampled six-seat cash game. Earlier strategies stay
fixed, each street trains separately with one bet size, and estimates
assume no further betting on later streets. There are no postflop
raises or rake. A cost is an estimate against the trained opponents.

## Find or change a saved set

Try `BB flop Qs 8h`, `turn` or part of a name. Card searches use the
cards on the board. Use **Facing bet** when you want a call or fold,
or **Can check** for the opening bet. **To finish** shows incomplete
drills and **Done** shows completed ones. Use ↑ and ↓ outside the
search field to change the selection.

- **Duplicate** copies the original first answers. **Rename** keeps
  the hands. Each name must be unique, ignoring capitalization.
  Use 1–32 characters. This Mac holds up to 24 drills.
- To keep a new attempt, open **Save drill**, enter a different name
  and choose **Save a copy**. To change the original, choose **Update
  saved drill → Replace saved set**. **Keep original** goes back.
- **Delete… → Delete permanently** removes the selected copy, including
  its answers. Cancel keeps it. Deletion has no undo.

## Where the drills live

Starting with WSolver 0.81, this feature uses a separate file at
`~/Library/Application Support/WSolver/Postflop drills/decisions.json`.
It includes names, training settings, public actions and cards, the
study example, the learner’s dealt cards and first choices. The file
does not contain opponents’ deals, later unseen cards or fitted strategies.
It is local, readable data. Keep it private.

Opening a drill retrains the line, checks the hands and recalculates
the estimates. If another window changed the list, use **Reload** or
save a copy under a new name. If the file cannot be read, keep the
original and try the version that created it. Earlier builds can still
use their own [live solver progress](local-tools.md#save-live-progress).
