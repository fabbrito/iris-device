# templates/rust: copy to .config/make/rust.mk, `include` it after base.mk.
# lefthook.yml's lanes, already whole tree; fmt is the one place cargo fmt
# writes.
#
# This repo: two targets. .cargo/config.toml defaults to the board's, which only
# the firmware builds for; every other crate is checked - tests too - for the
# host, where std and the test harness are. The firmware has no test target.
HOST_TARGET := $(shell rustc -vV | sed -n 's/^host: //p')

check::
	cargo fmt --all --check
	cargo check -p firmware --all-features
	cargo check --workspace --exclude firmware --all-targets --all-features --target $(HOST_TARGET)

fmt::
	cargo fmt --all

# Cargo.toml keeps its floors and the lock is what moves: cargo update never
# rewrites a manifest. cargo has no cooldown of its own on stable
# (-Z min-publish-age is nightly's), so cargo-cooldown applies cooldown.toml's
# day before the lock keeps the result.
.PHONY: bump-rust

bump: bump-rust

bump-rust:
	cargo cooldown update
