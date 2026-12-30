# How would you play top pair?

You have K♣ Q♦ on Q♠ 8♥ 3♣. The button called your raise. You have
90 big blinds (bb) left and the pot is 23 bb. You act first.

Want to bet on later streets? [Play the full hand](streets.md) with
**Command-K → Play to river**. This page covers the shorter flop lesson.

## Try it before reading on

1. Press **Command-K**, type `play flop` and press Return. You can also
   choose **Tools → Table → 3-bet pots → Play a flop**. This shortcut
   keeps your other preflop study in place.
2. Press **1** to check for free or **2** to bet 11.5 bb. If you check
   and the button bets, press **1** to fold or **2** to call.
3. **Why this result?** shows who got the chips. Pick either player to
   see their best five cards at showdown. The folded hands stay hidden.
4. **Back to deal → Review my moves** compares each choice against its
   alternative. The app only shows this review when the hand is over.
5. **Same pair** (`R`) keeps your cards. **Next hand** (`N`) draws from
   the first player's range. Both deal fresh hidden hands on the same
   flop. The study stays in memory while you move between tools.

The deal order repeats when you start this exercise again with the same
settings. Here and below, examples use the first deal on a fresh start.

## What did the call cost?

After your check and the button's bet, calling adds 11.5 bb to 34.5 bb.
You pay 11.5 of the final 46 bb, or **25%**. With no more betting or
rake you need a quarter of the pot on average to match folding. Include
your share of ties. The 10 bb you already paid preflop stays in either way.

On the first deal the button has A♥ 8♣. The last two cards are 4♠ 7♣.
Your queens beat their eights. You get 46 bb back after paying 21.5 bb
in total, for **+24.5 bb**. Fold instead and your net is −10 bb. The
button takes back the uncalled bet. The turn, river and button's hand
stay hidden.

**Replay the split.** Choose **Flop setup → Change cards**. Paste
`Kc Th Qs 8h 3c`, choose **Use cards → Play this flop**, then check
and call. Each player has a pair of tens with king, queen and eight
kickers. Each gets 23 bb back. Both earn 1.5 bb because the cutoff and
small blind put in a combined 3 bb before folding.

## Was it a good decision?

With the original K♣ Q♦, both opening moves can win the first deal.
The review asks what would happen if you changed one move and then
followed the trained strategy. It keeps your cards, the flop and actions
up to that point. Other players get new private cards consistent with
what they have done. The review never uses the specific opponent's pair
you saw at showdown.

| Decision | Your move | Other move | First gap in bb | Second gap in bb |
|---|---|---|---:|---:|
| Act first | Check | Bet 11.5 bb | +0.122 | +0.180 |
| After a check and bet | Call | Fold | +25.316 | +25.358 |

A gap is your estimated net minus the alternative on the same deals.
The two sample sets are disjoint. The second decision is conditional on
the button betting. Adding the two gaps would double count some outcomes.
On the third deal with **Same pair**, the same line returns
**−21.5 bb**. Your review is unchanged.

A grade needs at least 100 supporting training deals, two samples with
at least 200 effective deals each, no missing strategies on the sampled
paths and a standard error (SE) for each gap. The sets must agree in
direction by more than twice their respective SEs. These are teaching
rules. They cannot tell you that a strategy is optimal.

## Set up your own flop

- **Play the squeeze from the start.** Find `squeeze`, choose **Train
  the squeeze → 3-bet to 10 bb → Fold → Call 7.5 bb → Study this flop**.
  The button and big blind paid 10 bb each. The other 3 bb came from
  players who folded. The big blind acts first after the flop.
- **Play more opponents.** In **Table → Limp pots**, choose **Train six
  seats → Check → Study this flop**. All six have paid 1 bb. The small
  blind acts first. You can also study other preflop paths that reached
  a flop with equal live stacks and chips left.
- **Change cards** edits the first player's hand and the board. Type
  all five cards or select them from the deck. **Flop settings** offers
  one opening bet, from one big blind to the effective stack, or a
  smaller all-in. Pot fractions round to half a blind. A third of the
  23 bb pot becomes 7.5 bb. After one call, the pot is 38 bb.
- **Solve this flop** shows the trained bet rate and two price samples.
  **Range grid** groups hands by ranks and suitedness. Choose a specific
  pair to check its price. In the original squeeze KQo has nine available
  suit combinations. Together they bet 45.3% of the time. K♣ Q♦ alone
  bets 62.7%. Checking earns more on both price samples for that pair.
- **Compare six** uses the same cards for all methods. Choose a method
  to apply it. **Test replies** measures what one player could gain by
  changing their strategy, holding everyone else fixed. Read the
  [method comparison](cfr-research.md#which-method-after-the-call)
  and [raw measurements](after-call.csv).

## What stays fixed

The six-seat preflop study assumes a checkdown after the final call.
This exercise freezes those earlier ranges and starts a separate flop
study. Folded players still remove cards. The short lesson permits checks,
one bet, calls and folds. No raises, turn or river bets, rake or tournament
payouts enter this exercise. Repricing the flop leaves the preflop
recommendation unchanged. These sampled games have no certificate of
a full-game equilibrium.

From the source directory, repeat the squeeze, a three-player call and
the six-player limped pot with the same example.

```sh
cargo run --locked --release --example after_call
cargo run --locked --release --example after_call -- call
cargo run --locked --release --example after_call -- limps
```
