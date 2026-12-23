# Small bugs and hardening fixes

2026-08-04

All low, found by reading; none reproduced. A fix starts with a failing test.

## Wrong output

- **`--once` and `--json` with `--replay` print the second record.**
  `snapshot`'s priming poll consumes the record `ReplayBackend` preloaded. The
  0.13.0 changelog calls headless skipping the first record the bug; print the
  first.
- **One `--tick-ms` run forgets the rate chosen with `+`/`-`.** `main` sets
  `tick_explicit` false whenever the flag is given, and `App::save_state` writes
  the one-off value over the chosen one, so the next run takes `config.toml`.
- **A pid in both of NVML's lists loses its compute figure.** `processes` in
  `nvidia.rs` takes the graphics entry whole, memory included.
- **A failed child's error text is lost while a sibling's cards survive.**
  `CompositeBackend::poll` bails only when every child fails or no card is left;
  otherwise the cards read "(unavailable)" and the reason is dropped.
- **A zero `temp1_crit` would label an AMD card "thermal" for good.** `amd.rs`
  reads it without the `> 0` filter that `power1_cap` has.
- **Holding a digit key toggles a fold.** `run` in `main.rs` drops only
  `KeyEventKind::Release`, so `Repeat` events fold and unfold the card.

## Hardening

- **`--json` and `--log` leave DEL and the C1 controls raw.** serde_json escapes
  only C0, so a U+009B in a recorded name reaches a terminal that prints the
  JSON. `--once` strips them (`strip_controls`).
- **`lock_log` is a blocking `flock` on the render thread.** A second
  `gpur --log` appender stopped while holding it stalls every poll. A
  non-blocking retry with a status line would do.
- **`write_private` follows symlinks**: `O_CREAT` without `O_EXCL` on
  `state.json.<pid>.tmp`, in the user's own cache directory.
- **`sweep_clients` sums a process's memory with a plain `+=`.** Saturate.
- **A start time unreadable when the kill dialog opens but readable at confirm**
  refuses the kill as a reused pid. It fails closed, with the wrong reason.

## Cost

- **A replayed frame's process list is refreshed and sorted every poll**, with
  no bound but the line cap (`MAX_LINE_BYTES`).
- **A headless run walks `/proc` once per backend per poll**, since the shared
  walk is lost in synchronous mode: an AMD and Intel machine pays twice. Share
  one walk per poll.
