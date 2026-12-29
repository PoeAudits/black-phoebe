.PHONY: check run

run:
	cargo run --release

# The one way to check this project; it also runs make lint. proptest property
# tests run with a fixed seed and 1000 cases, four times its default.
check:
	cargo fmt --check
	PROPTEST_RNG_SEED=1 PROPTEST_CASES=1000 cargo test


check: lint
.PHONY: lint
lint:
	cargo clippy --all-targets -- -D warnings
