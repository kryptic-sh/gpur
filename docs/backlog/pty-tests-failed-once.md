# Two PTY tests have each failed once

2026-12-01

Neither is root-caused. Capture the panic text next time.

- `resize_changes_layout_and_restores_it` (`tests/tui.rs`) on macOS CI, run
  46590822206 (2026-12-01, `--mock 4`): every layout assertion passed, then
  `Tui::wait_exit` panicked with "child did not exit" after its deadline. The
  re-run passed. If it recurs, check whether quitting stalls on the macOS
  runner, for example in teardown.
- `block_graphs_draw_eighth_blocks_and_swap_colours_below_the_midline`
  (`tests/support/rendering.rs`) on 2026-12-12, in one full `cargo test` run
  with six other jobs loading the machine; four `--test tui` reruns and three
  full `nextest` runs passed. Its message was not kept. Not the glyph mode
  (Unicode resolves there and the capr pass returns early); it needs waveform
  history, so a too-early frame under load is the likely cause.
