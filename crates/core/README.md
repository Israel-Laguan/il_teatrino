# Local cut evaluation crate

This crate contains the renderer-independent Ragatta state model and evaluator.
Il Teatrino maintains this copy locally in `crates/core`. The Cargo package is
named `core` and its Rust library is named `il_teatrino_core` to avoid a
collision with Rust's standard `core` library. Its source and tests come from Ragatta
commit `f666b628d51b9b792b28e7348810a399f2c8e4fe`. See [NOTICE](NOTICE)
for attribution and the original license declaration.

The upstream integration tests use scene and library manifests from elsewhere
in the Ragatta repository. Those manifests are included under `tests/fixtures`,
and the test paths have been adjusted to use them. They contain references to
assets and are used as data model fixtures; they do not provide rendered Matrix
parity evidence.

Run the crate's tests from the repository root:

```bash
cargo test --locked -p core --all-targets
```

One upstream timing benchmark is ignored by default. Run it in release mode
with `cargo test --locked --release -p core --test motion -- --ignored`.
