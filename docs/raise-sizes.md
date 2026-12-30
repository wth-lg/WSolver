# What does the bigger raise buy you?

Five players called the big blind. You have a king and a queen of
different suits (**KQo**). Should you check for free, raise to 2.5 big
blinds or raise to 5? First compare the amounts with **the same hand**
and opponents. Then try the whole range.

## Try both raises

1. Press **Command-K**, type `preflop raise sizes` and press Return.
   You can also choose **Tools → Table → Limp pots → Raise sizes**.
2. Choose **2.5 and 5 bb → Train with sizes**. On a first visit the big
   blind has KQo after five calls. To return here, choose **Five limps**
   and **KQo**. Use **Linear CFR** to match these numbers.
3. You already posted 1 bb. Raising **to** 5 bb costs **4 more**.
   Check **Compare EV**. Net values include chips already posted.
   The last row compares the two raises directly. A positive number
   favors the larger raise.
4. Choose **Whole range**. This asks what would happen if every hand
   made that move, including the weakest hands. Switch back to **KQo**
   before continuing.

| Hands forced to take the action | Check | Raise to 2.5 | Raise to 5 | 5 minus 2.5 | Gap SE |
| --- | ---: | ---: | ---: | ---: | ---: |
| KQo | +0.300 | +0.776 | +1.289 | +0.513 | 0.198 |
| Whole range | −0.162 | −0.314 | −0.796 | −0.482 | 0.016 |

All prices are in big blinds (bb). The larger raise earned more for
KQo but less across the whole range against these opponents. The
solver tried both actions on the same cards. **Gap SE** measures
sampling error in the difference, including how the two payouts move
together. The solver subtracts before rounding.

Choose **Show moves → Raise to 5 bb**. The first caller also has 1 bb in
and faces 4 more. Choose **Undo move → Raise to 2.5 bb**. The same
player owes only 1.5 bb. Each player still has all their possible hands.
Selecting KQo lets you inspect it without revealing it to an opponent.

## Why did the answer change?

Go back to **Five limps** and choose **Train here → Explain hand →
Compare samples**. Pick **5 vs 2.5** if needed. You can open this
comparison even if you skipped Compare EV.

| KQo after five calls | 5 minus 2.5 bb | Gap SE | Effective deals |
| --- | ---: | ---: | ---: |
| Compare EV | +0.513 | 0.198 | 653 |
| Original | +0.713 | 0.104 | 2,598 |
| Trained here | +0.656 | 0.095 | 2,598 |

Read down the table one step at a time.

- **Compare EV to Original.** Same strategy, fresh deals. The first
  price used 74,082 accepted deals across all hands. The repeated
  measurement used 295,674. Only a fraction support KQo.
  [Effective deals](cfr-research.md#what-if-one-hand-rarely-appears)
  account for different weights.
- **Original to Trained here.** Same test cards, new strategies after
  the five calls. The supporting training count for KQo rose from
  167 to 4,931. Choose **Follow replies** to see who responds
  differently. Choose **See prices → Test both** to check for profitable changes in the
  [whole continuation](retraining.md#try-a-different-plan).

The error in each row describes that row's action gap. It excludes
training uncertainty. It cannot tell you whether the change between
rows is reliable. A dash means the estimate or its error is missing.

**Try a close call.** Return to the pot, open **Raise sizes** and enter
**3.5** and **6**. Train, return to **Five limps → KQo** and open the
same comparison. The first two estimates are **−0.143 ± 0.182** and
**+0.192 ± 0.101** bb. Only the test sample changed. Both gaps are
within two standard errors of zero. Even after extra training the
estimate of **+0.166 ± 0.094** leaves the ordering uncertain.

## Set your own amounts

Enter 2 to 100 bb in steps of 0.5, with the smaller total first.
**Clear second** gives every seat just one raise size. **Face a raise**
starts with the largest available size. To face the smaller one,
choose **Five limps** and make that raise yourself.

**Go back** keeps your old study. Training with a different menu creates
fresh strategies, even for actions that kept the same name. WSolver
keeps your hand, action sequence, grid view and method when possible.
Remove a raise that someone made and you return to the decision just
before it. The preview identifies the seat. Prices, earlier method
comparisons and extra training belong to the old game.

Every player starts with 100 bb. Anyone can call before someone raises.
After a raise, each remaining opponent can fold or call. There is no
rake or betting after the flop. The solver deals the full board and
splits ties. [The one-size lesson](overlimps.md) still opens with
**Train six seats** on a first visit. This simplified game leaves out
several ways real opponents can respond.

To reraise after a raise and a call, [try a squeeze](squeeze.md). This opens
a separate game and keeps your limp study.

## Run the same study in Rust

From the source directory, run any of these commands.

```sh
cargo run --locked --release --example raise_sizes
cargo run --locked --release --example raise_sizes -- hand 8 3.5 6
cargo run --locked --release --example raise_sizes -- study 8 4 > results.csv
```

The hand example uses seed 42. The optional numbers are worker count,
first total and second total. The study command uses eight workers and
four seeds, 19400 through 19403, for both the 2 and 2.5 bb menu and the
2.5 and 5 bb menu. It runs **192 trainings and evaluations** and takes
longer than the interactive example. See the [published CSV](raise-sizes.csv)
and [budget comparison](cfr-research.md#how-many-updates-for-two-raise-sizes).
