# Ready cash

The gallery includes 12 heads-up studies at 20 bb and
[six flops at 100 bb](sixmax100-v1/README.md) where one blind and the
button reach the flop from a six-handed table. The deeper games use
assumed ranges and retain flop decisions only. Each collection has
its own index and checksums.

## HU20 v1 · Heads-up cash at 20 bb

[The index](hu20-v1/index.json) pairs each study’s `<id>.json` setup with its
`<id>.sol` report. Keep the board and both weighted range strings byte for
byte. To read one study in Rust, deserialize the setup as `Setup` and call
`setup.restore(snapshot_bytes)` with its Compact report (WSOL format 2,
model 1). The index and [preflop chart](hu20-v1/hu20.json) use schema 1.
The index’s `wsolver` field names the generator package, 0.27.0. That release
shipped without these assets. Choose **Ready cash** on **Home** or in
**Library** to [open a built-in study](../../docs/local-tools.md#ready-cash).

[Practice facing a bet](../../docs/local-tools.md#practice-facing-a-bet) uses
the four stored flops for the pot you choose. **Study this answer** reads
the button’s exact hand, class and range at the same half-pot bet.
[Compare two river hands](../../docs/local-tools.md#compare-two-river-hands)
uses the 3 bb bet in `limp-as7d2c-4h-qd`.

[Study another flop](../../docs/local-tools.md#study-another-flop)
uses the chart to weight hands on five possible preflop lines. Only the
two lines and exact flop orders in the index have stored flop results.
To reuse the sizes on another board, [save a betting plan](../../docs/local-tools.md#save-a-betting-plan)
in **Advanced sizes**. It leaves the weighted ranges behind. Opening a
[saved setup](../../docs/local-tools.md#save-a-decision-facing-a-raise)
replaces Study and starts a new solve with its own board and ranges.
See [Stock and DCFR+ on Ready cash](../../docs/cash-methods.md) for timings
on these games.

## Reading the decisions

Both players start with 20 bb before the button posts 0.5 bb and the big
blind posts 1 bb. There is no ante or rake. The chart uses two ticks per bb,
button first, with uniform physical hands, limps, raises to 2.5 and 7.5 bb
and all-ins. Stock ran 256 rounds on four threads assuming a checkdown after
preflop. EV starts before posting. Each page gives the policy for 169 hand
classes. A null `reached` means the class has no share or price on that line.

Each of four flops appears in two pots. The button either raises to 2.5 bb
and gets called (5 bb pot), or limps and the big blind checks (2 bb pot).
The boards cover a dry ace-high flop (`As 7d 2c`), connected cards
(`Jh Th 8c`), one suit (`Kc 8c 3c`) and a pair (`9s 9d 4c`).

In each flop’s `source`, `probability` gives the preflop line frequency and
`given_board` conditions it on the flop. The big blind acts first postflop
and comes first in the EV and gain arrays. Two turns and two rivers follow
the ace-high flop.

| Pot on flop | Flop actions | Turn | Turn actions | River |
| --- | --- | --- | --- | --- |
| 5 bb | Bet 2.5 bb, call | 4h | Check, bet 5 bb, call | Qh |
| 2 bb | Check, check | 4h | Bet 1 bb, call | Qd |

Each study carries forward the private hand weights after the listed actions
and card removal. Both seats can bet half pot on the flop and turn and 75%
on the river, with a 95% stack threshold for all-in bets and no raises.
Compact Stock used physical f32 storage and requested 16, 4 and 1 threads
for flop, turn and river starts respectively. Each solve had limits of 500
rounds, 60 seconds and 2,048 MiB including reports.

Action EV assumes you take that action and then follow the stored policy.
All twelve studies reached a gap of at most 0.1% of their own starting pot.
Each solves a separate game conditional on its entry line. The preflop
checkdown and the later solves give no joint Nash guarantee across streets.

## Check the original bytes

From the repository root on macOS, verify the [26 SHA-256 digests](SHA256SUMS).

```sh
(cd assets/cash/hu20-v1 && shasum -a 256 -c ../SHA256SUMS)
```

The files total 2,934,702 bytes. The index takes 9,248 bytes and lists
`chart_bytes` (341,160) and each pair’s `setup_bytes` and `snapshot_bytes`.
`estimated_bytes` is solver memory.

## Reproduce manually

The original run used Rust 1.99.1 on Apple Silicon at commit
`7114ed1fc26e05bce1b438b939ad2a3a826bfcbf`. The public revision below
contains the same generator and lockfile.
With Rust and cached dependencies, run from the repository root on a Mac
with room for the solves. This runs the full workload in scratch space.

```sh
(
  set -eu
  pin=5429d5daba928d6a3a21ee42236a162681363148
  scratch=$(mktemp -d "${TMPDIR:-/tmp}/hu20.XXXXXX")
  git archive --format=tar -o "$scratch/source.tar" "$pin"
  mkdir "$scratch/src"
  tar -xf "$scratch/source.tar" -C "$scratch/src"
  cd "$scratch/src"
  lock=9da0fd8c542b00ad39469fecfb3b615604db285d30685d5c3f4c14a26dcadd44
  printf '%s  Cargo.lock\n' "$lock" | shasum -a 256 -c -
  out=$(mktemp -d "$scratch/output.XXXXXX")
  printf 'Output directory %s\n' "$out"
  WSOLVER_CASH_DIR="$out" cargo test --release --locked --offline --bin wsolver -- \
    --ignored --exact desktop::library::cash_build::generate --nocapture
  test -s "$out/index.json"
)
```

A missed target stops publication. Compare the JSON files with `cmp`.
For each pair, restore both reports with their own setups to validate the
checksums. Compare the decoded inputs, rounds, gap, gains, EVs, reaches and
action mixes. Elapsed seconds can vary and change the trailing eight-byte
FNV-1a checksum.
