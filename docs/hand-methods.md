# How often should you call with pocket eights?

**On this river, folding costs about 9 big blinds.** The harder question
is how often to call instead of raising. Seven methods reached a gap of
0.001% of the starting pot. They called between **63.49% and 98.51%**
of the time. Each priced a call and a raise within 0.005 bb of each
other. You can learn a lot from the loss of folding even when you
cannot pin down one precise calling frequency.

## Compare two answers

1. In **Review**, start with sample hand **#103**, decision **5 of 5**.
   The pot was 18 bb at the start of the river. With **8♥ 8♦** on
   **T♠ 7♦ 3♣ 2♥ Q♠**, you checked and faced 9 bb into 18 bb.
   There are now 27 bb in the middle. The recording shows a fold.
2. Keep `88,77,66,55` against `Q8s,KJs,AJs`. Choose **Grade decision**.
   The Native solver estimates the fold cost **9.184 bb**. Choose
   **Compare later play** to solve the same model with Compact Stock.
3. Select **Compare methods → HS-15**. Compare each method’s call
   with its own raise. At the 0.1% target, Stock favors calling by
   0.120 bb. HS-15 favors raising by 0.078 bb.
4. Choose **Check both at 0.001%**. Both hit the 2,000-round limit.
   Stock now favors calling by 0.002 bb. HS-15 favors raising by
   0.004 bb. The amber **Provisional** labels matter. Both gaps
   exceed the requested target.

| Method | Target | Gap | Rounds | Call 9 bb, EV | Raise to 27 bb, EV |
| --- | ---: | ---: | ---: | ---: | ---: |
| Stock | 0.1% | 0.05579% | 90 | 9.139 | 9.019 |
| HS-15 | 0.1% | 0.09572% | 150 | 8.813 | 8.891 |
| Stock | 0.001% | 0.00420% | 2,000 | 8.993 | 8.991 |
| HS-15 | 0.001% | 0.00511% | 2,000 | 8.986 | 8.990 |
| PCFR+ | 0.001% | 0.00098% | 300 | 8.997 | 8.995 |

Use **Change method** to replace the right side or **View Stock**
to inspect one result. Cancelling a paired check keeps the earlier
pair. An individual **Check at 0.001%** also keeps the same round limit.
The separate [practice exercise](session-speed.md#check-a-close-choice)
tests different raise menus and allows a longer run.

## See all ten methods

From the single result choose **Choose method → All methods**.
Run the remaining methods. With just Stock cached, the button says
**Run 9 more**. Select **Call 9 bb** and then **Raise to 27 bb**.
The action marked **Recorded** always identifies the historical choice.
The EV column gives the estimated return in bb from the start of the
street, including any chips paid since then. Loss compares your move
with the highest value for this hand **in that row**.

Use **Check all at 0.001%** from the original target. **Show all**
switches between completed results immediately. **Stop run** or
**Esc** keeps the finished rows. **Back to prices** restores the method
and target you entered with. **Back to grade** clears these comparisons.
They never replace your grade or Session scores.

| Decision | 0.1% reached | 0.001% reached | What to look for at 0.001% |
| --- | ---: | ---: | --- |
| #101 turn check | 10 of 10 | 4 of 10 | The four on target check between 70.87% and 70.88%. |
| #101 river bet | 10 of 10 | 9 of 10 | The nine on target use the recorded 15 bb bet less than 0.57% of the time. |
| #103 river fold | 10 of 10 | 7 of 10 | The seven on target value the call between 8.997 and 9.000 bb. |

For #101, choose **Review → Session → Load sample queue → Grade session**
in a fresh sample session. **Inspect** the turn check or the 15 bb
river bet. Choose **Grade decision → Compare later play**.
See the [full table of action values](hand-methods.csv).

## Why can later play change the price?

On the river in **#101**, your **A♠ K♦** makes two pair. If you bet,
your opponent can raise. Your reply affects the bet’s expected value.
Try **Stock** at the original target.

| Move | Average play, EV | Best later play, EV |
| --- | ---: | ---: |
| Check | 22.988 | 22.988 |
| Bet 14.5 bb | 22.986 | 23.026 |
| Bet 15 bb | 22.939 | 23.081 |

**Average play** follows the measured average strategy after the move.
**Best later play** lets you choose the best allowed replies against that
same average opponent. The opponent cannot adapt to your change.
The frequency stays fixed at **12.15%** for the recorded bet. Its
estimated loss falls from 0.049 bb to zero. At the tighter goal, the
same bet costs 0.034 bb under average play and 0.013 bb under best
later play. The advantage from an improved reply can shrink as training
progresses. Switching the rule just reads the stored prices.

On the eights river you have no further decision after calling or
raising in this model. Both rules give the same values there.

## Read the gap and the averaging window

The gap is the average gain available to the two players if each
could improve against the other’s fixed strategy, as a percentage
of the starting pot. For #103 the denominator is 18 bb. The gap covers
the entire model. An error on a rarely reached hand can move that
average very little. These ranges across methods describe this
experiment. They provide no confidence interval or guarantee for a hand.

The table counts rounds that contribute to the average. Experimental
[WOP-CFR](https://arxiv.org/html/2602.16928v3#S4.SS3.SSS2) first runs
500 warmup rounds. On #103 it met both targets at round 501, with
only **one** round averaged. On the tighter turn it needed 540 rounds
and averaged 40. A tiny reported gap can reflect numerical precision.
Keep the warmup, total time and any missed goals in comparisons.
[Alternating regret updates](https://arxiv.org/abs/2611.02521) also
have different theoretical guarantees from simultaneous updates.
See [which research applies to these methods](cfr-research.md).

## Reproduce the prices

From the unzipped Apple silicon release, run these commands in Terminal.

```sh
ws=./WSolver.app/Contents/MacOS/wsolver
"$ws" analyze examples/replay.txt examples/analyze.json --later stock --versus hs-15
"$ws" analyze examples/replay.txt examples/analyze.json --later all --tight
```

Use one key after `--later`, two with `--versus`, or `all` on its own.
The ten keys in display order are `stock`, `hs-15`, `hs-30`, `cfr-plus`,
`dcfr-plus`, `dcfr`, `pcfr-plus`, `pdcfr-plus`, `half` and `wop-cfr`.
The last two are experimental. The optional final flag `--tight` asks
Compact for 0.001%. It keeps the planned round limit, which affects
the weights in HS-15 and HS-30. If the original goal is already that
tight or tighter, repeat without the flag.

The JSON keeps the ordinary grade in `native`. Each entry in `later`
has its own status. A measured entry met the target. A provisional
entry reports the latest complete measurement at a round or time
limit. An unavailable entry explains why a price could not be produced,
for example a missing grade or fewer than 501 rounds for WOP-CFR.
With no compatible opponent reach, `values` is null. If only your own
reach is zero, any displayed prices are hypothetical.

These are two-player, no-rake, street-start solves. The three examples
use one thread, 2,000 rounds at most, and a separate 15-second limit
for each Compact run. Each starts from scratch with separate physical
cards. Memory checks use a 1,024 MiB model budget. WSolver runs the
methods one at a time and keeps only the small hand reports.

To recreate the [CSV](hand-methods.csv) from a source checkout, use
the [Rust example](../examples/hand_methods.rs).

```sh
cargo build --locked --release
cargo run --locked --release --example hand_methods -- target/release/wsolver > hand-methods.csv
```

It runs the first three [sample requests](../examples/session.json)
at both targets. The published rows are from one Apple M3 Max run
per case and goal. There are 60 method runs and 160 action rows.
Filter `recorded` to `true` for one row per method run. Ten runs
reached their round limits. The CSV repeats `wall_seconds` and
`estimated_bytes` for each action. Time includes preparation of each
Compact solve and excludes the Native grade and process startup.
Estimated bytes cover solver storage. The app also uses memory for
its interface and temporary allocations. Both `probability` and
`joint_probability` are fractions. The first is the chance of this
move with these cards. The second is the chance of reaching this line
with these cards on a legal deal. The `to_bb` field for a raise includes
earlier payments on that street. Use [repeated measurements](compare-cfr.md#set-the-budget)
to compare speed.
