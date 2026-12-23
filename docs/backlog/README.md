# Backlog

Open work only, one line per item: its title, linked to its file in this
directory, and its issue number if it has one. The commit that closes an item
deletes its file and its line.

## Waiting on the owner

- [Decide the refactor plan's open questions](refactor-plan-decisions.md)
- [Do we want a free-VRAM figure on discrete Arc?](intel-arc-free-vram.md)
- [Readings are unreadable on a light terminal](light-terminal-contrast.md)
- [The `release` environment holds no publish secrets](release-environment-secrets.md)

## Next

- [Run only the CI jobs a pull request needs](scope-pr-ci-runs.md)

## App

- [Take capr's colour detection and lowering](capr-colour.md)
- [Poll and render costs have never been measured](poll-and-render-costs-unmeasured.md)
- [Two PTY tests have each failed once](pty-tests-failed-once.md)
- [Small bugs and hardening fixes](small-hardening-fixes.md)
- [Code comments that no longer match the code](stale-code-comments.md)

## Linux backends

- [AMD paths no hardware test reaches](amd-paths-no-test-reaches.md)
- [Intel device-wide engine busy from the i915/xe perf PMU](intel-engine-busy-from-perf-pmu.md)
- [Intel on Linux: checks that need hardware](intel-linux-hardware-checks.md)
- [Gaps in the Intel sensors on Linux](intel-linux-sensor-gaps.md)

## Windows

- [Small fixes in the Windows PDH backend](windows-backend-small-fixes.md)
- [The Ryzen 7000 iGPU reads as discrete on Windows](windows-igpu-reads-as-discrete.md)
- [Windows checks still to make on real machines](windows-live-checks.md)
- [Power limit and slowdown temperature are not read on Windows](windows-unread-limits.md)
- [Windows drops adapters by vendor, not by adapter](windows-vendor-exclusion-per-adapter.md)

## Testing and release

- [The `.deb` declares the wrong glibc](deb-declares-wrong-glibc.md)
- [NVML, nouveau and macOS have no live test](no-live-tests-nvml-nouveau-macos.md)
- [Small gaps in the release jobs](release-job-gaps.md)

## Dependencies and other repositories

- [hjkl-splash's changelog files a removal against the wrong release](hjkl-splash-changelog.md)
- [Major dependency versions waiting](major-versions-waiting.md)
