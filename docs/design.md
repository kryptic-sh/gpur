# Design

Decisions and properties that hold across backends, where the code does not
already say them. Declined ideas are in [declined](declined.md).

## Checked and sound

The August 2026 reviews traced these and found them correct. Re-check one when
its code changes, rather than re-deriving all of them.

- **The kill path.** The pending kill pins `(pid, start_time)` across the
  confirmation; pid 1, gpur itself and a process with no readable executable are
  refused; `confirm_kill` checks `can_signal` again, since a failed poll can
  swap the backend under the dialog. Mock and replay refuse, so a stranger's
  recording is not a signal primitive, and `CompositeBackend::can_signal` needs
  every child.
- **Device identity.** A duplicate or absent `device_id` degrades to a
  positional key, which is never persisted. `CompositeBackend` namespaces ids by
  backend name, adding the child index only where two children share one. A slot
  whose device came back lower drops its id.
- **Process rows.** The composite rebases by each child's slot high-water mark,
  not the current poll's device count, and drops rows outside their child's
  span.
- **Input.** Control chords cannot reach the filter buffer, the mouse is ignored
  while a modal is up, `Ctrl-C` quits from filter mode and only cancels in the
  kill dialog, and a click cannot select a row outside the drawn slice.
- **Untrusted recordings.** The TUI's control characters are filtered by ratatui
  and `--once` strips them itself; `--json` escapes only C0
  ([open](backlog/small-hardening-fixes.md)). A replay line past the cap
  (`MAX_LINE_BYTES`) is dropped.
- **Numbers and text from outside.** `gradient` takes empty and one-stop ramps,
  `parse_size` and the Apple VRAM total saturate, `le_int` rejects non-scalars,
  `windowed` takes short data, `proc_pane_height` computes in `u32`, and kernel
  and vendor text that does not parse degrades rather than panics.
- **Suspected bugs, also traced and disproved,** in braille dot orientation,
  `parse_start_ticks`, the scanner's sequence numbers, `Instant` deltas, counter
  resets, layout arithmetic, sweep-state pruning and unreadable-against-zero
  rendering.
- **Files.** A `--log` file is created owner-only on Unix and appenders take
  `flock`; `state.json` is written to an owner-only temp file and renamed.

Those reviews predate everything under `src/backend/windows/` and
`src/backend/intel/`. They left out `assets/` and prose docs, mostly did not
read dependency internals, and read the Windows and macOS gated code without
compiling it.

## Decisions

- **`enforced_power_limit` is read every poll**, not cached at probe as the
  static NVML values are: it changes when the user moves the power cap, and a
  cached one would show the old limit until restart.
- **`--once` prints memory in MiB**, unlike the cards' `human_bytes`: a one-shot
  diagnostic is not width-constrained, and MiB matches `nvidia-smi` and `nvtop`.
- **`transparent` is config-only**, and `main` applies it over what
  `theme::load` returns. If a second path ever builds a theme, move it into
  `load` rather than copying the overwrite.

## By design

- The signal teardown thread restores the terminal while the main thread may be
  drawing: a cosmetic race at exit. A signal exit also drops unsaved UI state.
- The pidfd kill path has a sub-microsecond window between `pidfd_open` and the
  identity re-read, the standard practice, and it fails closed.
- The fdinfo sweep relies on the kernel keeping `drm_client_id` global.
- `default_keymap` panics on an unparseable chord; the table is constant.
- A killed gpur leaves the stub backend's `sleep` running. It is a test hook.

## Elsewhere

- Inside a tmxr pane gpur sees `TERM=tmux-256color` and the server's locale, so
  it draws Unicode; tmxr maps the cells for an ASCII client itself through
  capr's table. Expected, not a bug.
- The lock lists `psm`, `stacker` and `nix` 0.32.0, which no target compiled
  when checked with `cargo tree --target all -i` at 0.13.8: they come through
  `termwiz`, reached via `ratatui-termwiz` and `vt1k`. They matter only if a
  feature that pulls them in is enabled.
