# Small gaps in the release jobs

2026-12-14

In `.github/workflows/ci.yml`:

- `tag-release-status` runs only on a `push` of a tag, so a release re-run by
  `workflow_dispatch` from a tag gets no verdict job. tmxr has the same gap.
- The `build` job keeps its own `setup-rust-toolchain`, `rustup update` and
  `rust-cache` steps; it was left alone when the check jobs moved to the shared
  actions. `rust-setup` runs on macOS and Windows too and takes `targets` and
  `cache-key`, so `build` can move to it.
- That a full re-run of a published release fails at `github-release`, as the
  job's comment says, has never been tried against a real re-run.
