# Contributing

nonfic is small and correctness-first. A change that keeps every documented guarantee and comes with tests is easy to merge.

For anything bigger than a bug fix, open an issue first so we agree on the behavior before you write code.

## Development

Install Rust with [rustup](https://rustup.rs). `rust-toolchain.toml` selects the version for you. The check script also needs a recent [Node.js](https://nodejs.org) with npm (tested with 22), `curl` and `tar`, because it tests the WebAssembly build and the npm package in `packages/nonfic` and downloads the matching `wasm-bindgen` CLI into `target/`. ShellCheck is required (`winget install koalaman.shellcheck` on Windows; preinstalled on GitHub's Ubuntu runners).

Run the checks before you push:

```sh
bash scripts/check.sh
```

CI runs the same script: formatting, Clippy, tests, docs, a `wasm32-unknown-unknown` build with tests of the Wasm bindings and the npm package in Node, and a build with the minimum supported Rust version (`rust-version` in `Cargo.toml`). On Windows, run it from Git Bash. Run `packages/nonfic/node_modules/.bin/biome check --write .` to fix formatting.

## Pull requests

- Branch from `main` and keep one change per PR.
- Title the PR `area: Summary`, for example `sampler: Keep both sides of a step change`. Don't use prefixes like `feat:` or `fix:`.
- End the description with release notes, which a check requires:

  ```text
  Release Notes:

  - Fixed overflow mode counting a protected point twice.
  ```

  Write one bullet per user-visible change, starting with Added, Fixed, Improved or Changed. Use `- N/A` when users won't notice the change. Start the bullet with `Breaking:` for an incompatible API change or a weaker guarantee, or with `Output:` when the fill points change. These prefixes set the minimum version bump of the next release.
- PRs are squash-merged with the description as the commit message, so the release notes stay in history and the changelog is drafted from them. Commits inside your branch can be anything.
- Add tests. A bug fix needs a test that fails without the fix.
- Don't edit `CHANGELOG.md` or version numbers. The maintainer does that when releasing.

## Output changes

Which row indices nonfic selects is part of its contract. If your change alters the selected indices for any existing test or fixture, update the expected output in the same PR and say why in a release note:

- If the change restores a documented guarantee, such as keeping a protected event the old code dropped, write a `Fixed …` note that names the guarantee. It can ship in a patch release.
- If it changes which fill points are chosen, start the note with `Output:`. The [versioning policy](#versioning) keeps these changes out of patch releases.

## Design rules

- The core crate has no runtime dependencies and no `unsafe` code.
- Public enums and option, result and statistics structs are `#[non_exhaustive]`, so adding a variant or field is not a breaking change.
- Results must be identical on every platform, including Wasm. Don't iterate hash maps for output, and stick to basic IEEE operations (`+ - * /`, comparisons, `sqrt`) in anything that decides selection.

## Versioning

The Rust crate and the npm package always share one version. nonfic follows [Semantic Versioning](https://semver.org), and which indices it selects is part of the contract:

- **Breaking changes** need a new major version, or a new minor version before 1.0. They include incompatible API changes and changes to guaranteed output, such as which events are protected, documented tie rules, ordering, or overflow behavior.
- **Minor releases** may also choose different fill points for the same input and options, or raise the minimum supported Rust version.
- **Patch releases** never change the selected indices, except to fix a violation of a documented guarantee. Before 1.0 they may add new API.
- Within one version, the same input and options give the same indices on every platform, native and Wasm.
- A broken release is yanked from crates.io and deprecated on npm once a fix is out.

## License

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed under MIT OR Apache-2.0, without any additional terms or conditions.
