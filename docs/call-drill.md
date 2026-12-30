# Call or fold?

You checked. The button bet 11.5 big blinds (bb) on Q♠ 8♥ 3♣.
There’s 34.5 bb in the pot. You have K♦ Q♦. Do you call?

Choose **Call or fold?** on Home, or press **Command-K**, type
`call drill` and press Return. On a fresh start you get the hand
above. Try the five questions before reading the example answers.

## Play the set

- Press **1** to fold or **2** to call. The board and bet stay the
  same for all five questions. Each new hand comes from players who
  could have taken these actions. Cards can repeat.
- Press **H** before answering to see who put money in. Use the arrows
  to step through the action. Press **Esc** to return to your seat.
- After you answer, **E** shows the two estimates. **R** lets you
  practice the same hand again. Only the first answer counts.
- Press **N** for the next question. Press **S** for **Results**.
  Select a hand or use ↑ and ↓. **Retry hand** restores that deal.
  After answering, **Next miss** cycles through the decisions where
  the alternative came out ahead. **Back to results** brings you back.
- Switch to Home and choose the same exercise to continue in this
  window. To [keep a set on this Mac](saved-drills.md), press **D** on a
  question or its feedback. **New set** on question five clears the list. Returning
  to the public line with **Back to line** also leaves this set.

## Read your first result

A call adds 11.5 bb and makes the pot 46 bb. That’s a quarter of the
final pot if nobody bets again. With no rake you break even on the
call at a 25% share of the pot, including your share of ties.

For K♦ Q♦, both sets of fresh deals favor calling. The first gives the
call a net of +15.241 bb. Folding leaves you down the 10 bb you had
already put in. The difference is **25.241 bb**. The second difference
is **25.294 bb**. If you folded, the estimated cost is the average,
**25.27 bb**, or **73.2% of the 34.5 bb pot** you faced. A call has
zero estimated cost against the other choice.

Choose **Play it out** on the feedback screen after a call. Pick
**Check down**. On this deal A♣ and 3♦ finish the board. You win
with two pair, queens and threes. You get back 46 bb after putting in
21.5 bb, for a net win of **24.5 bb**. Choose **Why this result?** to see
the five cards. **Back to drill** leaves your first answer in place.

You can also deal the turn and keep playing. [Later streets](streets.md)
train separately from the actions so far. Each estimate compares two
moves and assumes no further betting **after that street**. The estimates
use one permitted bet size per street, no postflop raises and no rake.

## Check a whole score

Try **1, 2, 1, 2, 2** with **N** between answers in a fresh exercise.
The last column shows what happened on that particular deal with
no further bets.

| Hand | First choice | Estimated cost | Net on this deal |
| --- | --- | ---: | ---: |
| K♦ Q♦ | Fold | 25.27 bb | −10 bb |
| J♦ 7♥ | Call | 3.71 bb | −21.5 bb |
| Q♥ T♥ | Fold | 22.86 bb | −10 bb |
| T♠ T♣ | Call | 0 bb | −21.5 bb |
| 9♦ 2♣ | Call | 4.59 bb | −21.5 bb |

The fourth call lost the pot, yet in both estimates calling earned
more on average than folding. **Results** shows one choice ahead and
**11.29 bb per graded choice**. The app averages unrounded costs and
counts each graded question once.

## When the app skips a grade

Both price samples must favor the same action by more than two paired
standard errors each. The comparison needs at least 100 supporting
training deals, at least 200 effective deals in each price sample
and no fallback in either sample. A fallback means the solver lacked
a trained action distribution and needed a substitute. Unsupported or
close decisions stay out of the mean and the missed-hand list.

These checks limit how much weight to give noisy estimates. They do
not measure the error in the learned strategy or guarantee equilibrium.
The frequency bar describes how often that strategy takes each action.

Try the [cutoff after four calls](line-sampling.md#try-it-on-the-mac).
At step 3 choose **Practice here** instead of inspecting the range.
The first hand is 5♥ 2♥. Only nine training deals support this choice.
All five questions in this set receive **No grade**.

## Try another seat or your own pair

From **Back to line**, choose **Undo move** to take back the button’s
bet. Press **P** to play the button with 4♦ 4♣. Try checking, then
choose **Play it out** and deal the turn. The big blind acts first.

From any open question in a regular set, press **C** to **Choose pair**.
Click two cards, or use the arrows and Space. **U** selects the hand
from the study. Press Return to practice that pair. Cards on the board
are unavailable. A hand must have a chance of reaching this decision.
**Outside set** lets you try a particular hand without changing your
score. **Back to drill** restores the original question.

To start elsewhere, [choose a line or a later card](streets.md) and
open **Follow actions**. Choose **Practice here** when the player you
want to study has a decision. Your own moves before that point are
part of the exercise and stay out of your review.

## Replay in Rust

From the source directory, run the first command to play interactively.
The next two replay the example answers with eight workers.

```sh
cargo run --locked --release --example after_call -- drill 8
cargo run --locked --release --example after_call -- drill 8 12122
cargo run --locked --release --example after_call -- cutoff 8 12122
```

The example uses the same Linear CFR strategy, hands and pairs of
price samples as the default exercise. The final column above uses
the example’s checkdown rule.
