# The `release` environment holds no publish secrets

2026-12-14

The environment exists with a `v*` tag deployment policy, and `publish-crates`,
`aur-bin`, `brew-tap` and `scoop-bucket` run in it. It holds no secrets and
neither does the repository, so those jobs get the organisation's (checked with
`gh api` on 2026-12-23: `CARGO_REGISTRY_TOKEN`, `AUR_SSH_KEY`, `BREW_SSH_KEY`
and `SCOOP_SSH_KEY`).

Waiting on the owner, neither done nor decided:

- The owner moves the four into the environment with
  `gh secret set <NAME> --env release -R kryptic-sh/gpur`.
- They stay on the organisation.
