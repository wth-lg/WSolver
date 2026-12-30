# When does a second solve help?

If you're reviewing a list of hands, your Mac can grade several
decisions at once. If you're unsure which move to play in one hand,
try [solving it more precisely](#check-a-close-choice). These two
controls change different things.

## Work through a queue

1. Open **Review → Session → Load sample queue**. The list has five
   entries. Two won't need a solver.
2. Choose **1 at a time → Up to 4**. Leave the budget at **30 s** and
   choose **Grade session**. The example should finish with **3 of 5
   graded** and **9.229 bb** of model EV loss. One item repeats a
   decision. One has no supported postflop choice.
3. Read the peak number of jobs. A short queue may never use every slot.
   Choose **Save queue** to keep the number you requested with the hands,
   their ranges and the time budget. The copy omits the answers.
4. Choose **Retry graded** to practice from those grades without another
   solve. To compare board types, [open the Board report](board-report.md).

Keep one at a time for a small list or a Mac short on memory.
Use two to four for independent hands. More jobs do not give any
single hand a tighter goal or more training time.

| Median elapsed time in ms | 0.68.0 | 1 job | 2 jobs | 3 jobs | 4 jobs | 1 vs 4 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Sample queue | 73.643 | 73.766 | 72.659 | 72.974 | 72.726 | 1.01× |
| 32 river decisions | 56.041 | 56.413 | 34.715 | 27.469 | 23.487 | 2.40× |
| 16 turn decisions | 284.797 | 285.953 | 159.435 | 113.901 | 92.502 | 3.09× |
| 8 mixed decisions | 1040.550 | 1039.813 | 582.337 | 516.540 | 363.004 | 2.86× |

The longest sample decision dominates its queue. In the mixed set, four
jobs saved about 677 ms at the cost of more memory. Maximum resident
memory for the process rose from **17.14 to 41.92 MiB**. The measured processes recorded
zero swaps. These are complete local command
times, including startup and reporting.

### How much work fits?

Sessions accept up to 32 requests. Each active solve reserves its requested
workers and a checked estimate for the tree. Together they can reserve
at most **8 workers** and **1,024 MiB**. For instance, two trees of
643 MiB each have to take turns even if you picked **Up to 4**.
Those bounds describe reservations. The app, reports, workspaces and
thread stacks can use more memory. The OS can run other threads.

The first request for a decision owns it, even if it fails. Reports
keep the submitted order. Time runs from a shared start. When time runs
out or you cancel, a running solve may still have work to finish. Only
decisions that qualify for grading enter the total. Compare coverage
before comparing totals, especially with short time limits.

### Reproduce the measurements

The [100 raw measurements](session-speed.csv) come from an M3 Max
with 16 CPU cores and 64 GiB of memory. We compared the
[0.68.0 release](https://github.com/wth-lg/WSolver/releases/tag/v0.68.0)
and the [session scheduler](https://github.com/wth-lg/WSolver/pull/930)
in optimized Rust builds.

For each case we warmed up every mode once. Then we rotated the
starting case and first job count across five measured rounds.
Each launch ran under `/usr/bin/time -l` on macOS. We timed the whole
command from the parent process. All reports matched after removing
only the optional `parallel` reservations. We used the median wall time
and the largest observed resident size in each group. Ratios divide
the new one-job median by the new four-job median.

From a [source checkout](../README.md#build-from-source), use a fresh
output directory. The [Rust example](../examples/session_speed.rs)
generates the same public cases and checks the reports before it
prints the measured rows. It leaves the input files in that directory.
On other systems the RSS and swap columns are empty.

```sh
cargo build --release --locked --bin wsolver --example session_speed
target/release/examples/session_speed target/release/wsolver hands-run > times.csv
```

Pass an older WSolver CLI as the final argument to include a
`baseline` column value for that executable. For the original comparison
the baseline was 0.68.0. Without that argument you'll get 80 measured
launches. For one solve of a queue, run the session command directly.

```sh
target/release/wsolver session examples/replay.txt examples/session.json --jobs 4
target/release/wsolver session hands-run/hands.txt hands-run/mixed.json --jobs 2
```

The example uses [hand #103](../examples/replay.txt) to make 16 hands
with different IDs, turns and rivers. The river set asks about both
decisions on that street. The turn set uses one per hand. The mixed
set uses the turn and the last river decision from each of the first
four hands. It includes wider ranges on the turn. Each generated request
uses one worker and seeks a gap of 0.1% of pot. The fourth case uses the
[unmodified sample queue](../examples/session.json).

[Kim and Sandholm](https://arxiv.org/abs/2605.14277) describe how to
parallelize operations within a CFR iteration. [Real-Time Parallel
CFR](https://arxiv.org/abs/2605.19928) also batches leaf work on a GPU.
Here the jobs are independent full solves. Each uses the original Native
algorithm and checks its own stopping condition. The measured gains apply
to a list of decisions on this CPU.

## Check a close choice

**What if the most frequent action has a lower estimated payoff?**
With pocket eights, the starter solution calls most of the time.
One model puts the raise first on expected value (EV). A tighter solve
reverses that ranking.

1. On a fresh launch open **Review → Practice decision** for **#103**,
   decision **5 of 5**. Keep the starting ranges. Choose **Call 9 bb**
   with 8♥ 8♦ and then **Reveal recorded action**. The recording shows
   a fold. It played no part in the practice solve.
2. Choose **Grade & compare**. This also grades the recorded move in
   Review. If you have already graded the decision, choose **Compare
   models**. The two columns show the same cards and street-start
   ranges. Both use Native without rake.
3. Look at **Your EV loss**. Practice estimates that calling gives up
   **0.092 bb** against a raise to 27 bb. The grade favors the call.
   Each estimate compares your choice with the most valuable action
   in its own game.
4. Choose **Check at 0.001%**. Now both models favor calling. Compare
   the current loss with the starter amount. **Show 0.1%** and
   **Show 0.001%** switch between completed results immediately.
   **Back to answer** keeps the original question. Your single grade
   for the recorded fold remains **9.184 bb** when you return to Review.

| Target gap | Raises allowed | Iterations | Reached gap | Call frequency | Call EV | Raise EV |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0.1% | 1 | 72 | 0.0787% | 88.79% | 9.1838 bb | 8.9775 bb |
| 0.1% | 2 | 99 | 0.0700% | 91.09% | 8.7651 bb | 8.8572 bb |
| 0.001% | 1 | 5,070 | 0.000994% | 80.26% | 9.0018 bb | 8.9975 bb |
| 0.001% | 2 | 3,645 | 0.000908% | 80.64% | 9.0006 bb | 8.9960 bb |

**Why did that change?** The grade allows one raise. Practice allows
two, so a raise can face another raise. On this hand the other inputs
match. Compare the two rows with **two** raises. We held the game
fixed and asked for a smaller gap. The leader changed even though
the rules stayed the same.

The gap measures exploitability of the whole strategy as a percentage
of the starting pot. An individual hand can be much less certain.
At the finer target the estimated advantage of calling is under
0.005 bb in either model. It would be a mistake to infer from that
small difference that you must always call. Read the [strategy
explanation](cfr-research.md#what-a-small-gap-tells-you).

**What if a bet is missing?** In the sample queue choose **Inspect** for
**#101 · River Bet** and try **Practice decision → Check → Reveal
recorded action**. Practice offers a half-pot bet of **14.5 bb**.
The recording has **15 bb**. Grading adds that exact size. **Not
offered** means the practice model has no estimate for it. WSolver
keeps the two sizes separate.

The starter targets 0.1% with up to 2,000 iterations. The optional
check allows 20,000 per model. Each model has up to 15 seconds of
training plus setup and reporting. The two checks run in sequence.
**Stop check** discards the attempt. A running solve finishes in the
background. If either misses, choose **Use starter results**. You can
reproduce a miss on #103 by changing the second range to
`AQ,KJs,AJs` before practice. We reached 0.002298% after 20,000
practice iterations. No partial price replaced a starter estimate.

### See the actual game inputs

With `jq` installed, run these commands from the source checkout.
The grade includes a machine-readable copy of the game. Changing only
the raise cap reproduces the practice menu **for this fold**. When the
recorded action adds a wager, the menus can differ in other ways too.

```sh
solver=target/release/wsolver
out=$(mktemp -d)
jq '.requests[2]' examples/session.json > "$out/request.json"
"$solver" analyze examples/replay.txt "$out/request.json" > "$out/grade.json"
for goal in 0.1 0.001
do
  for raises in 1 2
  do
    jq --argjson goal "$goal" --argjson raises "$raises" '
      .spot | .raise_cap=$raises | .target_exploitability=$goal |
      .max_iterations=(if $goal==0.1 then 2000 else 20000 end)
    ' "$out/grade.json" > "$out/spot.json"
    "$solver" solve "$out/spot.json" | jq '
      {stopped, iterations, exploitability_pct,
       hand: (.nodes[-1].combos[] | select(.cards=="8h8d"))}
    '
  done
done
```

The action order here is fold, call, raise. The `strategy` entries are
fractions. Multiply each by 100 to get its percentage.
