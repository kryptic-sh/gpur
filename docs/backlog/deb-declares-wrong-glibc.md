# The `.deb` declares the wrong glibc

2026-12-23

`[package.metadata.deb]` sets no `depends`, so cargo-deb takes the list from the
build host. In the published 0.14.1 packages the amd64 one asks for
`libc6 (>= 2.34)`, which apt refuses on Debian 10 and 11 and Ubuntu 20.04, and
the arm64 one declares nothing. The binaries need 2.28. `Cargo.toml` still sets
none; the 0.15.0 packages were not read.

Set `depends = "libc6 (>= 2.28)"` in `Cargo.toml`, as tmxr 0.21.0 does, with a
`Fixed` changelog entry, and read `Depends` in both packages from the CI
artifacts.
