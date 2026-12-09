# Contributing to den-mcp

The contributor guide for this repository is **[AGENTS.md](AGENTS.md)**: how to build and test, the conventions
(allowlisted answer fields, no logged arguments, atlas's canonical filter spelling) and what a pull request needs.
It is written for people and coding agents alike.

The short version is what CI (`.github/workflows/ci.yml`) runs:

```sh
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

Shared formats (sealed requests, grants, projections) come from [den-spec](https://github.com/oxyc/den-spec). A
change to one starts there, as a new version file, never an edit to a released one.

Security problems go through [SECURITY.md](SECURITY.md), not an issue.
