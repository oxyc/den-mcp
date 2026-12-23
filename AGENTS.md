# Contributing to den-mcp

den-mcp is the [Model Context Protocol](https://modelcontextprotocol.io) server for Den: a small Rust service that
lets an assistant search Den's index (through [den-atlas](https://github.com/oxyc/den-atlas)) and, with the right
consent, read or queue changes to a person's library. `README.md` documents the tools, scopes, routes and
configuration; read it before changing behavior.

## Build and test

CI (`.github/workflows/ci.yml`) runs these three, and a PR should pass them locally first:

```
cargo fmt --all --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

- `rustfmt.toml` sets `max_width = 110`; run `cargo fmt --all` rather than wrapping by hand.
- Tests live in `src/tests.rs` (tool calls against a stub atlas and stub den-edge started in-process) and in
  `#[cfg(test)]` modules beside the code. Each test starts its own stubs, so tests do not share state.
- Concurrent requests reach a stub in no fixed order. Assert the set of requests, or make the stub wait for what the
  test needs, rather than asserting an arrival order or a wall-clock bound.
- Run it locally with `ATLAS_URL=http://<atlas> PUBLIC_ORIGIN=http://localhost:8096 TOKEN_PUBLIC_KEYS=<key> cargo
  run`; `cargo run --example mint -- http://localhost:8096` makes a development key and a short-lived token.

## Conventions

- **Allowlist answer fields.** A tool answer carries only fields picked from atlas's answer by name. Never copy an
  atlas object through and remove what is unwanted. Nothing from TMDB (overviews, posters, ratings, popularity,
  availability) may reach a model; see "What an answer may carry" in the README.
- **Never log arguments, keys or tokens.** The request log line is the method, route, status, timing, tool name and
  request id.
- **Filter URLs are built in atlas's canonical spelling** in `src/sel.rs` and held to
  [den-spec](https://github.com/oxyc/den-spec)'s `vectors/atlas-filter-canonical-v1.json` (read from a sibling
  `../den-spec` checkout or `DEN_SPEC_DIR`; set `DEN_SPEC_OPTIONAL=1` only when running without one), so one
  question is one cache entry.
- **Small and dependency-light.** The server uses hyper and tokio directly with no MCP SDK, on one runtime thread.
  Think twice before adding a dependency; the binary and its memory use are small on purpose.
- **Do not bump `Cargo.toml`'s version.** Releases change only the `VERSION` file (`scripts/release.sh X.Y.Z`); the
  image supplies the version at run time.
- **Shared formats come from den-spec.** The sealed-request, grant and projection formats are defined in
  [den-spec](https://github.com/oxyc/den-spec) (`wire/assistant-v1.md`), with vectors in `testdata/`. A change to a
  format starts there, as a new version.

## Pull requests

- One change per PR, with a test that fails without it.
- Comments describe what the code does and why, not the history of the change.
- Do not commit secrets or real keys; `.env.example` documents every setting with placeholders.
