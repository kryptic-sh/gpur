# Major dependency versions waiting

2026-11-30

Seen by `cargo update --verbose` on 2026-12-23: the hjkl crates 0.40 to 0.47,
`nvml-wrapper` 0.12 to 0.13, `sysinfo` 0.39 to 0.40, `windows` 0.62 to 0.101 and
the dev-dependency `vt1k` 0.1 to 0.2. None was attempted; each is its own change
with its own CI run. Dependabot holds open pull requests for them, and for
`setup-rust-toolchain` 1 to 2.

[The refactor plan](../plan/05-refactor.md) says when to take them.
