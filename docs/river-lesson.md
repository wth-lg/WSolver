# Does the bet give away the river?

Press **⌘K**, search for `river lesson` and press **Return**. Imagine
you’re watching a replay. You can see A♦ 8♣ 5♣ 7♠ and a pot of 12 big
blinds (bb). The players check around. The replay hides the last card
from you. All three players see it. Seat 1 bets 9 bb.

Does hearing about the bet make you more likely to guess a club?
Pick an answer, then choose **Test my guess**. Try it before reading on.

## Read the clue

Think of a stack of replays, each with the same starting board. Keep
only the ones that match what you’ve seen so far.

| Which replays do you keep? | Share with a club on the river |
| --- | ---: |
| All of them, before any bets | 22.109% |
| Only those with three turn checks | 20.539% |
| Of those, only the ones where Seat 1 bets 9 bb on the river | 47.547% |

The bet is a clue because Seat 1 chooses this size on **21.005%** of
the club rivers after those checks, compared with **9.074%** of all
rivers after the checks. That makes a club about 2.3 times as common
in the last group as in the middle one. The difference between those
two bars is **27.008 percentage points**.

Why start at 22.109%? Eleven of the 48 unseen cards are clubs. Some are
more likely than others to be in someone’s hand. Each possible deal
leaves 42 candidates for the river once the three players have two cards
each. WSolver weights the deals by the starting hand ranges.

Only **0.0130%** of the starting deals follow the whole sequence. Even
a small change in strategy can move these numbers. They describe this
example and the strategy the solver kept.

## Pick a card

Choose **Explore suits**. The four rows cover all possible rivers.
**Before bets** refers to the first row above. **After bets** refers
to the last. The table now asks how **Seat 2** replies. This player
calls 9 bb on **33.011%** of club rivers, compared with **30.050%**
across all rivers. The difference is 2.961 percentage points.

Choose **Clubs**, then **J♣**. Try explaining each number in your own words.

| What you see | What it means |
| --- | --- |
| Card chance 4.906% | Of the replays with those checks and that bet, how many have J♣? |
| Line on this card 0.027% | Of the deals with J♣, how many follow those checks and that bet? |
| Call 9 bb 29.435% | Given both the bet and J♣, how often does Seat 2 call? |

Open **Explain odds** for the steps behind the card chance. Return to the
grid and choose **Show values**. Seat 2 averages **−0.153 bb** from the
start of this study on that river, including the folds. To inspect
a call itself, go **Back to hand** and use **See hands** to pick a hand.

## What if you know Seat 2’s cards?

In the grid choose **Filter hands → One hand · Tc9c → Update rivers**.
The ten and nine of clubs can no longer come on the river. You have 46
possible cards across compatible deals and nine possible clubs. Select
**Show actions** if you were looking at values.

| With those checks and the bet | All hands | Seat 2 holds 10♣ 9♣ |
| --- | ---: | ---: |
| Chance of a club | 47.547% | 40.744% |
| Chance of J♣ | 4.906% | 4.691% |
| Seat 2 calls on J♣ | 29.435% | 42.896% |
| Seat 2 net on J♣ | −0.153 bb | −0.090 bb |

Use **Sort cards → Suits** to find the first row. Filtering shows part of
the same solution. It gives the other players no new information.
To restore the range choose **Back to grid → Filter hands → Show all hands**.

Select a different river and choose **Use this card**. Step **Back** to see
the bettor, then the deal and the turn. **Lesson** returns to your answer.
**Back to setup** restores your original game. To edit or lock strategies,
open a regular **Turn** example in **Three-way study**.

## Try your own board

Solve a three-way flop or turn, then **Explore hand**. When a new card is
due, choose **Compare turns** or **Compare rivers**. You can also deal a
card, make one or more moves, and compare cards with that same betting
history. Choose the move you want to study, then sort or group by suit
or rank. A possible card can have zero chance after the bets. On a line
that nobody plays, conditional rates are undefined.

If betting ends before the deal, use the [all-in lesson](runouts.md) to
compare final outcomes. For board edits, stack sizes and starting ranges
see [three-way study](three-way.md).

## Reproduce the lesson on your Mac

In Terminal, start in the unzipped folder that contains `WSolver.app`
and `examples`. These commands make a temporary copy of the
[turn example](../examples/three-study-turn.json). The original file
uses Stock. The desktop example uses PDCFR+, which matters on this rare
line. From a source checkout, build with `cargo build --release --locked`
and replace the first line with `solver=target/release/wsolver`.

```sh
solver=./WSolver.app/Contents/MacOS/wsolver
folder=$(mktemp -d "${TMPDIR:-/tmp}/river.XXXXXX")
sed 's/"stock"/"pdcfr-plus"/' examples/three-study-turn.json > "$folder/turn.json"
"$solver" three-study "$folder/turn.json" --street 8 'Ad 8c 5c 7s' > "$folder/checks.json"
"$solver" three-study "$folder/turn.json" --street 22 'Ad 8c 5c 7s' --prices > "$folder/bet.json"
"$solver" three-study "$folder/turn.json" --street 22 'Ad 8c 5c 7s' --hands 2 Tc9c --prices > "$folder/known.json"
open "$folder"
```

The first report stops after the checks at node 8. The others follow the
9 bb bet to node 22. Node numbers depend on the betting tree. Check
`street.line` and `street.actions` when changing the game. Leave the river
out of the board so the report can compare all possible cards.

Sum `probability` for cards ending in `c` under `street.cards` to get the
club share in each file. To check Seat 2’s club call rate in `bet.json`,
multiply each club’s probability by its call rate, add those products
and divide by the club share. Use `street.actions` for the order of
`rates`. Values in `net_bb` follow seat order. Probabilities are fractions,
so 0.25 means 25%.

On the reference solve, PDCFR+ kept round 80 with the largest gain from
one player changing strategy at **0.390%** of the starting pot. This met
the 0.5% target. The target measures the whole game. It gives no guarantee
of accuracy for one rare decision or convergence in three-player poker.
