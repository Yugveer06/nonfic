If `AGENTS.local.md` exists beside this file, read it before starting work. Keep its contents out of commits, issues and pull requests.

# Rust coding guidelines

* Favor correctness and clarity. Keep changes focused and prefer existing modules unless the new code has a distinct responsibility.
* Keep the core crate free of runtime dependencies and `unsafe` code.
* Return errors for invalid input. Check lengths before indexing and propagate errors with `?` where appropriate.
* Mark public enums and public option, result and statistics structs `#[non_exhaustive]`.
* Use descriptive names. Reserve implementation comments for decisions a maintainer might otherwise undo by mistake.

# Row selection

* Select one sorted, duplicate-free list of original row indices for all synchronized columns. Sampling columns independently can invent a crossing.
* Count a protected row once against the budget, even when several events need it. Preserve all reasons for keeping it.
* Keep selection identical on native targets and Wasm. Make ties explicit, avoid hash iteration order and follow the floating-point rules in [CONTRIBUTING.md](CONTRIBUTING.md#design-rules).
* Treat the selected indices as public API. Check [versioning](CONTRIBUTING.md#versioning) before changing them.

# Tests and pull requests

* For a bug fix, add a small case that fails before the fix. Work out the expected indices by hand and assert the exact rows through the public API.
* Test both sides of a boundary. For example, try a budget that fits every protected row and one that falls short by one.
* Run `cargo test -p nonfic` during development and `bash scripts/check.sh` before pushing. Use Git Bash on Windows.
* Follow [CONTRIBUTING.md](CONTRIBUTING.md#pull-requests) for PR titles and release notes. Explain any changed fixture output. Leave version numbers and the changelog to the maintainer.
