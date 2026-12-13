# nonfic

Downsample synchronized time series for charts while preserving the relationships you specify.

> **Early development.** Nothing is released yet and the API will change.

Reducing each chart series on its own can make two lines cross that never did, and it can drop a brief event such as a speed-limit violation. nonfic picks one shared set of original row indices for all series, keeps the events you mark as important, and tells you when the point budget is too small to keep them. You keep your own timestamps, payloads and renderer.

## Versioning

The Rust crate and the npm package always share one version. nonfic follows [Semantic Versioning](https://semver.org), and which indices it selects is part of the contract:

- **Breaking changes** need a new major version, or a new minor version before 1.0. They include incompatible API changes and changes to guaranteed output, such as which events are protected, documented tie rules, ordering or overflow behavior.
- **Minor releases** may also choose different fill points for the same input and options, or raise the minimum supported Rust version.
- **Patch releases** never change the selected indices, except to fix a violation of a documented guarantee. Before 1.0 they may add new API.
- Within one version, the same input and options give the same indices on every platform, native and Wasm.
- A broken release is yanked from crates.io and deprecated on npm once a fix is out.

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

### Contribution

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.
