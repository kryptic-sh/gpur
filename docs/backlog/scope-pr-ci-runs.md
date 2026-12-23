# Run only the CI jobs a pull request needs

2026-11-28

Asked for by the owner, not started. On a pull request `preflight`, `build`,
`rehearse-release` and the publish jobs already skip, so `linux`, `windows` and
`macos` are what is left to scope: each runs whatever files changed.

Without a new dependency: a first job lists the pull request's changed files
against its base (`git diff --name-only`) and the three jobs read its outputs in
their `if:`. Changes to `.github/`, the lockfile or the toolchain pin select
everything. A path-filter action such as `dorny/paths-filter` would be a new
dependency, which is the owner's call.

The summary job to require exists: `ci-result`, whose `allow-skipped` input
lists the jobs that may skip. Add the scoped ones there only when the first job
left them out. Pushes to `main` and tags still run everything, and a skipped job
says why in the run summary.
