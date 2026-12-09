# AGENTS.md — tagy

Conduct only. Start at [CONTEXT.md](CONTEXT.md); do not restate reference content here
(repo-docs 3).

- **Terminology:** read [`docs/reference/glossary.md`](docs/reference/glossary.md) first and use
  its terms. A new term gets its glossary entry in the same commit.
- **Docs language:** English everywhere except `docs/memo/` (repo-docs 4).
- **Open work** lives only in [`docs/plan/BACKLOG.md`](docs/plan/BACKLOG.md).
- **Commits:** Conventional Commits (`feat:`, `fix:`, `docs:`); each commit adds its entry under
  `## [Unreleased]` → `### YYYY-MM-DD` in `CHANGELOG.md`.
- **`docs/memo/`** is human-owned: read or tidy only when asked.
- **Build and test:**
  ```bash
  cargo test -p tagy-core                                        # unit + integration tests
  cargo test -p tagy-core -- --ignored                            # + corpus conformance checks
  cargo check -p tagy-core --target wasm32-unknown-unknown        # wasm target builds
  cargo clippy -p tagy-core --all-targets -- -D warnings          # lint (must be clean before commit)
  cargo fmt -p tagy-core                                          # format
  ```
