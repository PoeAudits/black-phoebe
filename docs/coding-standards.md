Edit this file only with the user's express approval.

<!-- overlord:begin intro v2 -->
<!-- overlord:end intro -->

<!-- overlord:begin lang-rust v2 -->

## Rust

- Use enums to make illegal states unrepresentable, and match exhaustively.
- Property tests use `proptest`; commit `proptest-regressions/`.

### Layout

- A module is a folder with `mod.rs`, an `x.rs` beside `x/`, or `src/` with `lib.rs`; its interface is the `pub` items of that file. A folder whose file has only `pub mod` lines only groups modules.
- A module's private inner modules are declared `mod part;`.
- Tests are `tests.rs` or a `#[cfg(test)] mod` in the interface file, using `pub` names, or sit in `tests/`. Shared test support is `tests/common/`.
- The entry points are `src/main.rs` and `src/bin/*.rs`.

<!-- overlord:end lang-rust -->
