# Refactor

## Status

**Planned** (2026-12-23), asked for by the owner. Nothing is done. No slice
starts until the owner says so. The rules are in [AGENTS.md](../../AGENTS.md).
Sizes were measured at `56c8c74`, production and test lines apart: an inline
`#[cfg(test)] mod` block is test code.

## Survey

Only `src/app.rs` is past a limit. No test file is near the test limit. The only
large tracked code file that is not Rust is `.github/workflows/ci.yml`.

| File                            | Prod / tests  | Verdict                                                                                   |
| ------------------------------- | ------------- | ----------------------------------------------------------------------------------------- |
| `src/app.rs`                    | 1,514 / 1,475 | `app/{container,kill,ui_state,record,devices,processes}.rs`; `App` stays                  |
| `src/ui.rs`                     | 1,327 / 927   | `ui/{graph,cards,processes,popups}.rs`; the frame layout stays                            |
| `src/backend/linux.rs`          | 976 / 1,015   | `linux/{fdinfo,sweep,pci_ids}.rs`; the sysfs readers and card scan stay                   |
| `src/backend/nvidia.rs`         | 634 / 194     | `nvidia/nouveau.rs`: a second backend. NVML stays                                         |
| `src/backend/mod.rs`            | 606 / 694     | becomes `backend.rs`; `backend/{snapshot,composite}.rs`; the trait and detection stay     |
| `src/main.rs`                   | 561 / 130     | `terminal.rs`, `headless.rs`, `event_loop.rs`; `open_log` to `app/record.rs`              |
| `src/theme.rs`                  | 227 / 92      | leave: the colour code is to be replaced by capr's ([backlog](../backlog/capr-colour.md)) |
| `src/backend/windows/native.rs` | 361 / 207     | leave: DXGI listing is the first step of this backend's probe and has no other user       |
| `src/backend/windows/parse.rs`  | 232 / 328     | leave: AGENTS.md puts Windows decoding here so every OS tests it                          |
| `.github/workflows/ci.yml`      | 723 / none    | leave: see "Left alone"                                                                   |

The rest of the production code was read in full and needs no split. That
includes `amd.rs`, `intel.rs`, `apple.rs` and `replay.rs`. The files under
`tests/` were skimmed for size and test names.

### Where the code goes

- `app/container.rs`: `container_of_cgroup`, `container_of_pid`,
  `cached_container`.
- `app/kill.rs`: `PendingKill`, `parse_start_ticks`, `proc_start_ticks`,
  `can_signal`, `request_kill`, `confirm_kill`.
- `app/ui_state.rs`: `UiState`, `state.json` load and save, `restore_state`,
  `save_state`, `persisted_folds`, `MAX_FOLDS_PERSISTED`.
- `app/record.rs`: `record`, `write_log`, `lock_log`, `unlock_log`.
- `app/devices.rs`: `DeviceKey`, `device_keys`, `History`, `Mean`, `peak`,
  `SessionStats`, eviction, folding, `history_at`, `session_at`.
- `app/processes.rs`: `ProcRow`, `SortBy`, `command_of`, `cpu_sample_due`,
  `unmeasured_last`, `evict_departed_processes`, the process refresh, view and
  filter.
- `app/testing.rs` (`#[cfg(test)]`): the test helpers that more than one module
  needs (`LocalBackend`, `ScriptedBackend`, `RecordedBackend`, `app_with`,
  `app_from`, `arm`, `status_of`, `Scratch`).
- `ui/graph.rs`: `windowed`, `mini_spark`, the glyph ramps, the waveforms,
  `samples_per_column`.
- `ui/cards.rs`: the card stack, folded and full cards, their readouts and the
  meters.
- `ui/processes.rs`: `proc_pane_height`, `draw_processes`, its cell formats.
- `ui/popups.rs`: the help and confirm popups, `popup_width`, `centered`.
- `ui.rs` keeps what its children or `main` share: `celsius`, `mib`, `caption`,
  `draw_scrollbar`, `draw`, `draw_frame`.
- `backend/snapshot.rs`: `GpuSnapshot`, `MemReadout`, `ProcKind`, `GpuProcess`,
  `join_throttle`, `clamp_pct`, `pcie_lanes`.
- `backend/composite.rs`: `Child`, `CompositeBackend`, `compose`,
  `compose_with_generic`, `NO_BACKEND`.
- `backend.rs` (was `backend/mod.rs`, the one file against the repository's
  `x.rs` style): the trait, detection, `BackendSource`.
- `linux/fdinfo.rs`: `FdClient`, `drm_clients`, `parse_fdinfo` and its parsers,
  `proc_pids`.
- `linux/sweep.rs`: `ns_delta_util`, `build_proc`, `sweep_clients`,
  `ProcScanner`, `SweepCursor`, `client_device` and their types.
- `linux/pci_ids.rs`: `PCI_IDS_PATHS`, `pci_device_name`, `marketing_name`,
  `card_name`.

The repository keeps tests inline, and a test moves with its code. The shared
helpers of `app.rs` go to `app/testing.rs`, so the kill and process tests can
move too. `linux::testing` stays in `linux.rs`. Where a test still cannot move,
the item it reaches becomes `pub(super)`.

## Long functions

Lengths are whole functions. Cuts come after the moves.

| Function                  | Lines | Cut at                                                                |
| ------------------------- | ----- | --------------------------------------------------------------------- |
| `ui::draw_gpu`            | 165   | PCIe caption; the sensor info line                                    |
| `ui::draw_processes`      | 160   | scroll window; counter caption; empty message; header; row and widths |
| `App::confirm_kill`       | 146   | check the target; send by pidfd; send by `kill_with`                  |
| `PdhBackend::poll`        | 145   | read the counters; build process rows; build one adapter's snapshot   |
| `main::run`               | 141   | handle a key; handle a mouse event                                    |
| `main::main`              | 118   | resolve theme and glyphs; set up the terminal                         |
| `App::refresh_processes`  | 118   | sysinfo refresh; build one `ProcRow`; resolve a user name             |
| `App::poll_inner`         | 97    | handle a failed poll; record the samples                              |
| `IntelBackend::attribute` | 89    | the utilization step (`xe` or `i915`)                                 |
| `main::snapshot`          | 86    | one GPU line; one process line                                        |
| `CompositeBackend::poll`  | 79    | namespace the ids; hold the vacated slots                             |
| `ui::draw_frame`          | 77    | the header line                                                       |
| `ui::draw_gpus`           | 76    | the scrolled list                                                     |

Left whole: `AmdBackend::attribute`, whose per-client closure is no seam (it
would take 7 inputs; the Intel closure as a whole would take 11). `amd`
`sample`, the NVML and Intel `poll` and the mock `poll` are mostly one struct
literal. `draw_waveform_cells` and `draw_waveform` are one loop each.

## Names

| Old                                    | New                                                   | Kind               | Users see it |
| -------------------------------------- | ----------------------------------------------------- | ------------------ | ------------ |
| `history_len`                          | `min_history_samples`                                 | config key         | yes          |
| `GpuSnapshot::pcie_rx_kbs`             | `pcie_rx_kib_per_sec`                                 | field, JSON key    | yes          |
| `GpuSnapshot::pcie_tx_kbs`             | `pcie_tx_kib_per_sec`                                 | field, JSON key    | yes          |
| `GpurConfig::history_len`, `App`'s     | `min_history_samples`                                 | field              | no           |
| `MAX_HISTORY_LEN`, `clamp_history_len` | `MAX_HISTORY_SAMPLES`, `clamp_history_samples`        | constant, function | no           |
| `App::history_need`                    | `history_needed_samples`                              | field              | no           |
| `App::proc_text`                       | `containers` (it holds container ids)                 | field              | no           |
| `CARD_MIN`                             | `CARD_MIN_ROWS`                                       | constant           | no           |
| `MAX_LINE_BYTES`                       | `LINE_MAX_BYTES`                                      | constant           | no           |
| `ui::kbs`                              | `human_rate`                                          | function           | no           |
| `SweepCursor::next`                    | `next_unseen` (`None` is not the end)                 | function           | no           |
| `mod win` with `#[path]`               | `mod native`, no `#[path]`                            | module             | no           |
| `total_mem` (Apple)                    | `total_mem_bytes`                                     | field              | no           |
| `sys_mem_total` (Intel)                | `sys_mem_total_bytes`                                 | field              | no           |
| `vram_total` (Intel, PDH)              | `vram_total_bytes`                                    | field              | no           |
| `shared_total` (PDH)                   | `shared_total_bytes`                                  | field              | no           |
| `local_mem`, `system_mem` (Intel)      | `local_mem_bytes`, `system_mem_bytes`                 | field              | no           |
| `mps` (`pcie_kbs`)                     | `max_packet_bytes`                                    | parameter          | no           |
| `pcie_kbs`, `pcie_bw_kbs` (AMD)        | `pcie_kib_per_sec`, `pcie_bw_kib_per_sec`             | functions          | no           |
| `last_util_ts`                         | `last_util_ts_us`                                     | field              | no           |
| `cgroup_container_detection`           | `a_cgroup_path_names_its_container`                   | test               | no           |
| `parses_amdgpu_client`                 | `an_amdgpu_client_is_parsed`                          | test               | no           |
| `parses_i915_client_skipping_capacity` | `i915_capacity_lines_are_not_engines`                 | test               | no           |
| `xe_cycles_utilization`                | `xe_utilization_is_the_cycle_ratio`                   | test               | no           |
| `pcie_gen_from_gts_string`             | `a_link_speed_string_names_its_pcie_gen`              | test               | no           |
| `glyph_mode_precedence_and_bad_values` | `a_higher_glyph_source_wins_and_a_bad_value_names_it` | test               | no           |

What a user has to change:

- **`history_len`**: rename it in `config.toml`; the README's sample has the
  key. An old key is not silent: `GpurConfig` has `deny_unknown_fields`, so gpur
  refuses to start and names it. That stops `--once` and `--json` too, because
  the config is loaded before either.
- **`pcie_*_kbs`**: scripts that read `--json` or `--log` must use the new keys.
  **This one is a trap.** `GpuSnapshot` has `#[serde(default)]` and accepts
  unknown keys, so `--replay` of an old recording drops the rate. The README
  tells scripts that `null` means "not measured", so a renamed key looks like a
  missing sensor. `--log` appends, so one file can hold both keys, and replaying
  with `--json` or `--log` writes the loss on. No test reads these keys. See
  decision 2.

The environment variables (all `GPUR_*`), the CLI flags, the other config keys
and the `state.json` keys follow the rules and stay.

## Rust idiom

- **Shared lints not adopted.** `Cargo.toml` has no `[lints.clippy]` table. Grep
  finds these candidates; clippy's own run decides the list:
  - `format_push_string`: 6, `grep -rn 'push_str(&format!' src`.
  - `map_unwrap_or`: 12,
    `git ls-files 'src/*.rs' | xargs perl -0777 -ne 'while(/\.map(\((?:[^()]++|(?1))*\))\s*\.unwrap_or(?:_else)?\(/g){$n++} END{print "$n\n"}'`.
  - `redundant_pub_crate`: 6, `grep -rn 'pub(crate)' src`.
  - `or_fun_call`: 5, `grep -rnE '\.or\([a-z]+\.map\(' src`.
  - `assigning_clones`: `self.filter_input = self.filter.clone()` in
    `App::apply`.
  - `use_self`: the `match` arms in the `impl`s of `SortBy`, `ProcKind` and
    others.
- **`unsafe` without `// SAFETY:`.** `grep -rn 'unsafe {' src` finds 75 blocks,
  tests included. `grep -rn SAFETY src` finds 6 comments, all in `adlx.rs`.
- **Cleanup by hand instead of `Drop`.** The pidfd in `confirm_kill` is closed
  with `libc::close` on two paths (use `OwnedFd`). The PDH query is closed on
  two error paths of `probe` and again in `PdhBackend::drop` (a query type with
  `Drop`). `enumerate_accelerators` releases IOKit objects by hand (a guard).
- **Parallel vectors instead of a type.** `NvmlBackend` holds `uuids`, `names`,
  `integrated`, `pcie_max_gen`, `pcie_max_width`, `temp_slowdown`, `fan_count`
  and `last_util_ts`, all indexed by device. It becomes one `Vec<NvmlDevice>`,
  and `cached` goes.
- **Tuples for identities and samples.** `(u32, u64)` means (pid, DRM client id)
  in the AMD and Intel state maps and (pid, start time) in the container cache.
  Each gets its own type. `(u64, u64, Instant)` in `ns_delta_util`, `i915_state`
  and `pcie_state` becomes named structs.
- **Two `Option`s where an enum exists.** `backend::detect(mock, replay)` takes
  the pair that `BackendSource` was made to replace. `detect` takes a
  `&BackendSource`.
- **Strings and numbers for closed sets.** DRM drivers are compared as `"xe"`,
  `"i915"`, `"amdgpu"` and `"radeon"`: enums per backend. PCI vendor ids are
  `u16` in `backend/mod.rs`, `&str` in the Linux backends and a `u32` `AMD` in
  `native.rs`: one type. `GpurConfig::graphs` and `glyph_mode` are `String`s
  parsed in `main.rs`: typed at load.
- **Home-made trait.** `GraphStyle::from_config` becomes `FromStr`, or goes in
  favour of clap's `ValueEnum::from_str`.
- **Bools that are choices.** `request_kill` and `PendingKill::force` take a
  signal enum. `poll_inner(log: bool)` takes a named enum.
- **`_` on an own enum.** `draw_meter` and `draw_waveform_cells` match
  `GraphStyle` with `_`.
- **A sentinel.** `enumerate_accelerators` sorts a missing entry id as
  `u64::MAX`; sort on the `Option`.
- **Paths as `&str`.** `cards_with_driver`, the backends' `scan` and
  `claimed_ids` take `drm: &str`; they take `&Path`.
- **A magic offset.** `container_of_cgroup` slices `path[idx + 8..]`; use
  `split_once("/docker/")`.
- **`allow` without a reason.** `grep -rn 'allow(dead_code)' src` finds 3.
- **A discarded `Result` without a reason:** `SetConsoleCtrlHandler` in the
  Windows `install_signal_teardown`. `write_log` drops the error's cause; the
  status line should carry it.
- **Missing `//!` docs:** `app.rs`, `ui.rs`, `main.rs`, `cli.rs`, `config.rs`,
  `windows/{aggregate,native,parse}.rs`.

Nothing to do: the only production `expect`s are the two in `default_keymap`,
both invariants. gpur is a binary, so `anyhow` is right.

## Slices, in build order

One commit per move and per cut. The package fix comes first. Then moves, cuts,
renames and idiom changes, so no line is moved and rewritten in one diff. Slice
5 needs slice 2, which creates `app/record.rs`. Slice 21 comes after slice 17,
so the new types are written under the new lints.

Every move is proven the same way: compare old and new lines, and list the test
names before and after (`cargo nextest list`, function names, duplicates
counted). Every cut: the reviewer puts the pieces back and compares. "Only CI"
names what a Linux run of the tests cannot check; a slice without it adds
nothing of that kind.

### Package

1. **`Cargo.toml`**: add `exclude = ["/AGENTS.md"]`. It has neither `exclude`
   nor `include` today. Proof: `cargo package --list`.

### Moves

2. **`app.rs`**, one commit per new module: `testing`, `container`, `kill`,
   `ui_state`, `record`, `devices`, `processes`. Re-export what `ui.rs` and
   `main.rs` name. Add `app.rs`'s `//!` docs. Update AGENTS.md's line on the
   pidfd path. Keep: kill guards, and the `cfg`s on `container_of_cgroup`,
   `container_of_pid`, `start_ticks`, `parse_start_ticks`, `proc_start_ticks`,
   `lock_log` and `unlock_log`. Only CI: Windows and macOS compile of the gated
   items and their imports, where an unused `use` fails under `-D warnings`.
3. **`ui.rs`** into `graph`, `cards`, `processes`, `popups`. Add the `//!` docs.
   Reword `proc_pct`'s "The GPU cards above", which goes stale. Proof adds the
   `tests/tui.rs` suite. Keep: the ASCII pass stays last in `draw`. Only CI: the
   same suite under ConPTY.
4. **`backend/mod.rs`** to `backend.rs`, then `snapshot` and `composite` out of
   it. `mem_pool_tests` goes with `snapshot`, the composite tests with
   `composite`. Update AGENTS.md's line on `src/backend/`. Keep: `backend::X`
   paths. Only CI: macOS, where `pcie_lanes` is compiled out; Windows, for the
   items `windows/` imports.
5. **`main.rs`** into `terminal`, `headless`, `event_loop`; `open_log` to
   `app/record.rs`. Add `//!` docs to `main.rs`, `cli.rs` and `config.rs` (not
   in `cli.rs`'s help text). Update AGENTS.md's lines on `src/main.rs`. Keep:
   teardown on panic and signal; the log file's 0600 mode. Only CI: the Windows
   console handler and the non-Windows kitty `cfg`s.
6. **`backend/linux.rs`** into `fdinfo`, `sweep`, `pci_ids`. Re-export from
   `linux`. The re-exports of `parse_fdinfo`, `proc_pids`, `drm_clients`,
   `client_device`, `pci_device_name` and `marketing_name` are `#[cfg(test)]`:
   outside `linux.rs` only tests name them. Update README's note on fdinfo
   fixtures. Keep: one shared scanner. The live tests need the owner's AMD and
   Intel machines with `GPUR_REQUIRE_AMD` and `GPUR_REQUIRE_INTEL`.
7. **`backend/nvidia.rs`**: `mod nouveau` to `nvidia/nouveau.rs`. Update
   AGENTS.md. Keep: the partition test over one DRM tree. Only CI: Windows and
   macOS compile of the `nvidia.rs` that is left.

### Cuts

8. **`confirm_kill`.** Proof: the kill tests and the PTY kill tests. Keep: the
   order of the guards, and that nothing but an unsupported pidfd falls through
   to `kill_with`. Only CI: the non-Linux path.
9. **`refresh_processes` and `poll_inner`.** Proof: the `app` tests. Keep: the
   order of eviction, refresh and log write.
10. **`draw_gpu`, `draw_gpus`, `draw_processes`, `draw_frame`**, one commit per
    function. Proof: `ui` and PTY tests; `--mock` output of the frame unchanged.
    Keep: `proc_visible` and the scroll clamps, which mouse clicks rely on. Only
    CI: ConPTY.
11. **`main`, `run`, `snapshot`.** Proof: `tests/smoke.rs`, `tests/tui.rs`.
    Keep: the terminal check before `open_log`; `--once` text byte for byte.
    Only CI: Windows input and teardown.
12. **`CompositeBackend::poll`.** Proof: the composite tests.
13. **`PdhBackend::poll`.** Only CI: all of it, and only as a compile and lint.
    No CI runner reads a real adapter, so the owner runs the live Windows tests
    (`--run-ignored all`) before and after.

### Renames

14. **`history_len`**: key, fields, constant, clamp, README. `Breaking`.
15. **`pcie_*_kbs`**: fields, JSON keys, the README's "Record shape" (say which
    keys changed and in which release) and the field table in
    [windows-backend.md](../windows-backend.md). `replay.rs` checks every
    record, not only the first, for an old key with a value, and says so once:
    in the TUI's status line, and on stderr for `--once` and `--json`. It reads
    no value from it. The notice has no route to the screen today: `GpuBackend`
    offers only `driver_info`, and `App::set_status` is private. So a commit of
    its own first adds a small trait method that `App` and `headless` read.
    Tests: the JSON keys, and the notice. `Breaking`.
16. **The other internal names and the test names**, one commit each. Proof for
    the tests: the same count, only those names changed. None is in the Windows
    job's required list. Only CI: the PDH and Apple fields and `mod native`.

### Idiom

17. **Shared lints.** The table and every fix, in one refactor, with a reason on
    each `allow(dead_code)`. Only CI: the findings in Windows and macOS code.
18. **Enums for choices**: `detect` takes `&BackendSource`; the signal enum; the
    poll enum. Proof: the re-detect test and the kill tests. Keep: a replay
    never re-detects as live hardware.
19. **`NvmlDevice`.** Keep: one utilisation watermark per device, and the live
    fallback when a probe query failed. No test drives `NvmlBackend`, and CI has
    no NVIDIA card: compare `--once` on the owner's NVIDIA machine before and
    after.
20. **Linux `unsafe`** (`app/kill.rs`, `app/record.rs`): `OwnedFd`, `SAFETY`
    comments. The log status line carries `write_log`'s error, with a changelog
    line. Proof: kill and log tests. Only CI: macOS compile of `flock`.
21. **Identity and sample types** in AMD, Intel, `sweep` and the container
    cache. A commit of its own cuts the utilization step out of
    `IntelBackend::attribute`. `container_of_cgroup` uses `split_once`. Proof:
    unit tests, then the live tests.
22. **Drivers, vendor ids, `&Path`.** Proof: the scan tests. Only CI: the vendor
    id change in Windows code.
23. **Typed config values** for `graphs` and `glyph_mode`, `FromStr`, the two
    `GraphStyle` matches. Parsing stays case-insensitive, so it goes through
    these parsers, not a derived `Deserialize`. Tests: a bad value of each key,
    and a mixed-case one. See decision 3.
24. **macOS `unsafe`**: IOKit guards, `SAFETY` comments, and the accelerator
    sort on the `Option`. Keep: an entry without an id sorts last, for example
    with the key `(id.is_none(), id)`, because a plain `Option` puts `None`
    first. Only CI: everything, as a compile and lint. It has no live test, so
    it needs a run on a Mac.
25. **Windows `unsafe`**: the PDH query type; `SAFETY` comments in `kmt`,
    `native`, `pdh`, `pcie`, `adlx`; the reason at `SetConsoleCtrlHandler`; the
    `//!` docs of `windows/{aggregate,native,parse}.rs`. Only CI: compile, lint
    and the PDH tests; live tests on the owner's machine.

## What breaks silently here

- A forgotten `mod` drops a file's tests and the run stays green. Gated tests
  (`linux`, `unix`, `windows`) vanish unseen on other OSes: compare the lists on
  each.
- `ci.yml`'s "Require Windows terminal integration coverage" names tests in
  `tests/tui.rs` and its modules. No slice renames them.
- `splash.rs` has `include_str!("art.txt")`; `windows.rs` and the files under
  `tests/` use `#[path]`. No slice moves `splash.rs` or those test files.
- `#[cfg]` and `cfg_attr` lines left behind when an item moves.
- AGENTS.md's "This project" list names the files with gated code. README names
  `linux.rs`, `amd.rs` and `intel.rs` for fixtures, and shows `history_len`.
  [declined.md](../declined.md) names `draw_meter`, and
  [the backlog](../backlog/README.md) names files and functions that the slices
  move, such as `compose_with_generic` in `backend/mod.rs` and `pcie_kbs`. The
  changelog keeps the old paths.
- Doc comments in `cli.rs` are `--help` and the man page.

The repository has no script that checks citations or lists tracked files, and
no `module_path!`, `file!` or log target to follow a move.

## Checks

Each slice runs the commands in AGENTS.md "This project" on Linux:
`fmt --check`, clippy with `-D warnings`, build, nextest, and the `--once` smoke
run. `machete`, `deny` and `audit` matter for slices 1 and 17.

A push to a branch other than `main` runs no CI. Before a slice with gated code
lands, run CI on its branch: open a pull request, or dispatch `ci.yml` on the
branch, which publishes nothing.

`rustup target list --installed` on the planning machine shows Windows and macOS
targets, so `cargo clippy --target` may check gated code locally (untried).

Only CI can prove: the Windows and macOS tests (and their compile and lint,
where the local cross-check does not work); ConPTY behaviour on both Windows
images. CI cannot prove live readings on any vendor.

## Order against other plans and open branches

- The [Windows Intel sensors](windows-intel-sensors.md) plan adds to `windows/`.
  It waits for hardware. Slices 1 to 13 go before it, as AGENTS.md asks.
- The open branches are Dependabot's. All but one touch only `Cargo.toml` and
  `Cargo.lock`; the other touches `ci.yml`. The
  [major versions waiting](../backlog/major-versions-waiting.md) (`windows`,
  `nvml-wrapper`, `sysinfo`, the hjkl crates, `vt1k`) may each need source
  changes. Take them after slice 13: `nvml-wrapper` before slice 19, and
  `windows` before slice 25.
- The [`.deb` glibc fix](../backlog/deb-declares-wrong-glibc.md) edits
  `Cargo.toml` and [CI scoping](../backlog/scope-pr-ci-runs.md) edits `ci.yml`.
  Neither blocks a slice.
- [Taking capr's colour half](../backlog/capr-colour.md) rewrites part of
  `theme.rs`, which this plan leaves alone.

## Left alone

- **`ci.yml`.** Releases have to live in this workflow, as its header says.
  Splitting it into reusable workflows would change behaviour and check names,
  and could not be proven as a move.
- **[Declined micro-optimisations](../declined.md)** (history `VecDeque`, meter
  spans). This plan does not reopen them.

## Decisions for the owner

1. **Rename `history_len`?** (a) `min_history_samples`: says unit and meaning,
   and an old config fails loudly. (b) Keep it. Recommended: (a).
2. **Rename `pcie_*_kbs`?** (a) Rename with no alias, and replay says when it
   meets an old key with a value: a notice, not an alias. (b) Rename and say
   nothing: an old recording then looks like a missing sensor. (c) Rename and
   read the old keys through a serde alias: against the no-alias rule before
   1.0. (d) Keep. Recommended: (a).
3. **A bad `graphs` or `glyph_mode` in the config** is ignored today when a
   higher source decides: `--graphs` for the first, `--glyph-mode` or
   `GPUR_GLYPH_MODE` for the second. Typed config makes both an error, and
   `glyph_mode_precedence_and_bad_values` asserts the old behaviour. (a) Accept
   the error, as `deny_unknown_fields` already does for keys, and change that
   assertion. (b) Keep the strings. Recommended: (a), with a changelog line.
