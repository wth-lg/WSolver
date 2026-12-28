# Six-max cash v1 · Heads-up flops at 100 bb

**Assumed ranges · No rake.** Six players start with 100 big blinds each.
The small blind posts 0.5 bb and the big blind posts 1 bb. Everyone before
the button folds. There is no ante. Each line leaves two players.

- **BB vs BTN.** BTN opens to 2.5, SB folds and BB adds 1.5 to call.
  The folded 0.5 brings the pot to 5.5 bb with 97.5 behind.
- **SB vs BTN.** BTN opens to 2.5, SB adds 8.5 to raise to 9, BB folds
  and BTN calls 6.5. The folded 1 brings the pot to 19 bb with 91 behind.

The [range rules](../../../src/desktop/library/cash_build/deep.rs) assign
each combination weight 1, ½, ¼ or zero. Before card removal, BB defends
378 hands against 418 button hands. BB gives queens and kings half weight
and aces and AK a quarter. The tighter SB line gives full weight to QQ+
and AK, with 94 hands against 118 button calls. These are original study
assumptions. No player data, preflop solve or inference about folded
cards enters the model.

Each line uses the same three boards in order. Counts show compatible
pairs after excluding board cards and private overlap.

| ID suffix | Flop | BB vs BTN | SB vs BTN |
| --- | --- | ---: | ---: |
| 1 | As 7d 2c | 110,014 | 6,680 |
| 2 | 8h 7h 5c | 121,829 | 8,727 |
| 3 | Qc Qd 6c | 106,396 | 6,579 |

In the [index](index.json), `source.hands`, EV and gain use
`source.postflop_seats` order, blind first. Divide the product of a
compatible pair’s weights by `source.pair_mass` to get its probability.
Each seat can check or bet half pot on the flop and turn and 75% on the
river. Facing a bet, fold or call. Bets reaching 95% of the stack become
all-in. All six unlocked Compact Stock studies reached a measured gap of
at most 0.1% of their starting pot.

## Open or reproduce

For one index ID, deserialize `<id>.json` as the desktop `Setup` and pass
the matching `<id>.sol` bytes to `setup.restore`. These WSOL format 2,
model 1 snapshots hold the flop decisions. Keep the board order and
range text intact. Verify the shipped files from the repository root.

```sh
(cd assets/cash/sixmax100-v1 && shasum -a 256 -c SHA256SUMS)
```

The original build used WSolver 0.32.0 and Rust 1.99.1 on Apple Silicon.
Each physical f32 solve requested eight workers, 500 rounds, 60 seconds
and 1,024 MiB including reports. To regenerate with cached dependencies
on a Mac, use a fresh empty directory.

```sh
(
  set -eu
  out=$(mktemp -d "${TMPDIR:-/tmp}/sixmax100.XXXXXX")
  printf 'Output directory %s\n' "$out"
  WSOLVER_CASH_DIR="$out" cargo test --release --locked --offline --bin wsolver -- \
    --ignored --exact desktop::library::cash_build::deep::generate --nocapture
  cd "$out"
  test -s index.json
  LC_ALL=C shasum -a 256 btn-* index.json
)
```

The generator reopens each saved pair and compares the report with the
live result before publishing the directory. Compare decoded prices and
strategies across runs. Elapsed time affects snapshot bytes and digests.
