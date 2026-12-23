# Declined ideas

Proposed by a review and turned down, with the reason. Revisit one only if a
profile or a new caller changes the reason.

## Micro-optimisations

- **A `VecDeque` for the history.** `poll_inner` drains the front of four
  vectors once the ring is full, a memmove per poll. Single-digit MB/s at real
  widths.
- **Fewer spans in `draw_meter`.** It pushes one `Span` per meter column per
  frame: idiomatic ratatui, and frame rate is not a goal.
- **Caching the composite's `name_counts`.** `CompositeBackend::poll` rebuilds a
  map of a few entries every poll.
- **Caching lowercased filter keys.** An active filter lowercases each row's
  command, user and container every poll. A field on `ProcRow` saves nothing,
  since rows are rebuilt each poll, and a cache keyed on `(pid, start_time)`
  would go stale after an in-place `exec`, which is why the command line is not
  cached.

## Shape

- **A shared sub-cell quantization helper** for `mini_spark` and the two
  waveforms. They quantize against different unit counts and clamp floors, so a
  helper would take both and save only arithmetic. Revisit at a fourth caller.
- **Narrowing `UiTheme::temp_ok` alone.** Only `temp_style` uses it, but
  `temp_warn` and `temp_crit` beside it are public.
- **Removing `enum Mode { Normal }`.** `hjkl-keymap`'s `Keymap` needs a mode
  type; filter and confirm bypass the keymap, and no second mode is planned.
- **A table for the completion shells** in `cli.rs`: the variant mapping has to
  live somewhere, and the `match` is as short.
- **One percent formatter** for `pct_or_na` and `proc_pct`: `n/a` and `N/A` are
  deliberate, and the shared part is one `format!`.
- **A shared helper for the AMD and Intel twins** (the `SweepDevice` list in
  `attribute`, the hardware tests' `GAP`): it needs accessor closures and reads
  worse than the blocks, and the parallel structure is deliberate. The `powers`
  list `intel.rs` collects first is a borrow split, not duplication.
- **Dropping the first guard in `write_log`.** It looks redundant beside the
  `let … else` after it, but it skips serializing the whole record when `--log`
  is off.
