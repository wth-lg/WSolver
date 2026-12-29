# Compare the same decision on different flops

How often does the button call a half-pot bet? The answer depends on
which flops you include and how often the bet actually happens.

Want to play before seeing the answer? Press **Command-K** and type
`cash practice`. [Practice cash decisions](local-tools.md#practice-cash-decisions)
lets you choose a seat and try five hands. Inside the report, **Practice
line** deals by reach from the active filter. **Equal average** changes
the comparison only.

## Start with four flops

1. Press **Command-K**, type **Compare cash flops** and press **Return**.
   On a fresh launch you see four flops after a raise and call at 20 big
   blinds (bb). You can also choose **Ready cash → 20 bb · Heads-up →
   Raised pot → Compare flops** on Home or in Library.
2. Leave **Button faces a bet** selected. The big blind bet 2.5 bb into
   5 bb. With all four flops included, the button calls **82.69%** by
   reach. For the same boards, **Equal average** gives **85.33%**.
3. Select **Weight** to bring the largest contributor to the top.
   Open `Jh Th 8c`. The big blind bets on about 8% of deals on that board.
   The other three boards each see that bet less than 1% of the time.
   This one flop accounts for **88.60%** of the bets across the four.
   The button calls 82.28% of them.
4. Choose **Back to comparison → Equal average**. Now each board has
   25% weight. The button’s expected value (EV) changes from **2.554 bb**
   to **3.045 bb**. The strategy on each individual flop stays the same.
5. Try **Filter flops → Rainbow → Apply filters**. Two of the four examples
   have three different suits. Their by-reach call frequency is **85.58%**.
   Select **By reach**, then open a board to see why its weight changed.

Select **Replace Study** on an individual board to open that exact decision.
This replaces the current Study, including unsaved edits. Choose
**Practice this decision** to play a hand. Return through
**Library → Ready cash** or **Command-K → Compare cash flops** to resume
the report. **Esc** backs out one level at a time. Browsing, filtering
and copying the table leave Study untouched.

## Pick a starting game

In **Ready cash**, choose the stack depth, then the line and **Compare flops**.
Results below are for **Button faces a bet** with all saved examples selected.

| Start | Line | Saved flops | Pot | Bet | Calls by reach | Equal average |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| 20 bb | Raised pot | 4 | 5 bb | 2.5 bb | 82.69% | 85.33% |
| 20 bb | Limped pot | 4 | 2 bb | 1 bb | 88.83% | 81.85% |
| 100 bb | BB vs BTN | 3 | 5.5 bb | 2.75 bb | 71.57% | 72.60% |
| 100 bb | SB vs BTN | 3 | 19 bb | 9.5 bb | 48.78% | 59.46% |

Each game has four decisions. Start with the blind’s choice to check or bet.
After a check, the button can check or bet. After either bet, the other
player can fold or call. Changing tabs changes whose strategy and EV you
see. EV counts net big blinds from the start of the flop, including the
value of later play in the model.

- **20 bb** uses a [heads-up chart](local-tools.md#heads-up-starts)
  that assumes a checkdown after players reach the flop. The stored
  flop games add postflop bets. The chart and each postflop game have
  separate solutions.
- **100 bb** uses [assumed ranges](local-tools.md#six-handed-starts)
  for the two players left in a six-handed game. The pot includes the
  folded blind’s chips. The model makes no inference about folded cards
  or how often the preflop line occurs. BB is the big blind, SB the
  small blind and BTN the button.
- All examples use a limited betting menu with no raises after the flop
  and no rake. Each saved game reached the 0.1% pot [gap goal](local-tools.md#choose-a-hand-and-read-the-gap).
  A small gap applies to that game. It cannot tell you how representative
  these boards are. Changing the starting game can change the ranges,
  pot and cards together.

## Read coverage before drawing conclusions

The four raised-pot examples cover **0.01812%** of the possible flop
probability for their starting ranges. WSolver calculates chances for all
22,100 physical flops and reads strategies from the selected examples.
To solve more boards with custom ranges, try
[Library → Flop reports](local-tools.md#browse-flops). This comparison
leaves missing boards out of the averages. Two flops with the same ranks
and different suits can have different probabilities.

**Filter flops** combines suits, paired ranks, straight potential, highest
card and specific cards. All conditions must hold. The straight count is
the largest number of distinct ranks in any five-rank straight, including
ace-low straights. Choose **Trips** to see a possible filter with no
saved examples. Combine **Trips** and **3 ranks** to see an impossible
one. You can **Clear filters** from either empty report.

- **Filter chance** sums the probability of every physical flop matching
  the filter. **Flop coverage** divides the chance of the matching flops
  with measured decisions by that full filter chance.
- **Reach** is the probability of the selected action sequence on one
  flop. At the first decision this is 100%. The calculation uses compatible
  private hands and both players’ strategies along the path.
- **By reach** multiplies each board’s probability by its reach. Divide
  that product by the sum of the products on the measured boards to get
  its weight. **Equal average** gives each measured board the same weight.
  A missing or unreachable strategy contributes to neither mean.

## Deal a matching flop

Press **Command-K**, type `cash practice` and open **Practice cash decisions**.
In **Filter flops**, choose **Trips** and select **Qc** and **Qh** under
**Must contain**. Choose **Deal a flop**. Only `Qc Qd Qh` and `Qc Qh Qs`
match. Each has a 50% chance here.

- **Deal again** draws from the same selection. A board can repeat.
- **Use this flop** selects all three cards. **Apply filters** on its own
  ignores the proposal and keeps all matching boards.
- The draw starts with the 22,100 possible physical flops, including
  unsolved ones. It weights matching boards by compatible preflop hand
  pairs. How often the later action happens plays no part in the draw.

### Solve at a blind decision

1. Choose **Ready cash → 100 bb · Six-handed → SB vs BTN → Practice a line**.
   Select **Small blind faces a bet**, then **Filter flops**. Clear any
   previous restrictions. Select `4s 2d 7c` in that order under **Must contain**.
2. Choose **Apply filters → Preview this flop**. A three-card filter on an
   unsolved board also offers this preview in the comparison. You should
   see 92 SB hands and 115 button hands, with 8,996 legal hand pairs.
   The pot starts at 19 bb with 91 bb behind each.
3. **Open draft → Replace Study** discards unsaved Study edits. The new
   draft has no grades. **Check memory** estimates 137.540 MiB with
   the original settings. Choose **Cancel** to return.
4. **Solve spot** calculates the whole game. The answer opens after the
   small blind checks and the button bets 9.5 bb. There are 28.5 bb in
   the pot and 9.5 bb to call. Choose **Practice this decision** to try a
   hand. The gap measures the game as a whole. A rarely reached hand
   can still have an inaccurate price.

Changing the line or editing the spot can return the result to the start
of the flop. **Library → Ready cash** takes you back to the collection.
See [Study another flop](local-tools.md#study-another-flop) for the
starting ranges and the other blind’s pot.

## Check the numbers in a spreadsheet

Choose **Copy table** and paste into cell A1. Use tab-separated columns
and a decimal point. The table follows the current filter and sort order.
Only this report’s bundled data goes to the clipboard, which may sync
between devices.

For the four unfiltered raised-pot rows with **Button faces a bet** and
**By reach** selected, try the following formulas.

| Quantity | Formula | Expected display |
| --- | --- | ---: |
| Total weight | `=SUM(I2:I5)` | 100% |
| Button calls | `=SUMPRODUCT(G2:G5,I2:I5)` | 82.69% |
| Equal average | `=AVERAGE(G2:G5)` | 85.33% |
| Button EV | `=SUMPRODUCT(H2:H5,I2:I5)` | 2.554 bb |
| First row’s weight | `=M2/SUM(M2:M5)` | 3.75% with ace-high first |

Columns K and L contain the flop probability and reach. Column M is their
product. Format fractions such as weights, probabilities, frequencies and
coverage as percentages. The final column `gap_pct_of_pot` is already
in percent units. Row status distinguishes measured values from missing
data. Action keys such as `bet:2.5` use big blinds.
