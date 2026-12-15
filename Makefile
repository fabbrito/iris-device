include .config/make/base.mk # mise's tools on PATH, deps, hooks, check, fmt, upgrade
include .config/make/shell.mk
include .config/make/dprint.mk
include .config/make/rust.mk
.DEFAULT_GOAL := help # base.mk defines `deps` first

# esp32-c6-rainbow - targets. The gate's lanes: lefthook.yml on commit,
# .config/make/*.mk over the whole tree.

# The workflows' lanes: lefthook.yml's actionlint and pinact, over the tree.
check::
	actionlint
	pinact run --fix=false --no-api

# Every action to its newest sha, cooled the day base.toml's mise is.
.PHONY: bump-actions

bump: bump-actions

bump-actions:
	pinact run -u -m 1

# Pins `bump` cannot move - a git dependency, an exact prerelease: says when
# the release each waits for is out. Never edits; the swap is a commit.
.PHONY: bump-pending

bump: bump-pending

bump-pending:
	.config/pending.sh

# Not adopted (yet): nursery is unstable, and the casts cost more ceremony than
# they buy here. Advisory - see the `advisory` target.
ADVISORY = -W clippy::nursery \
           -W clippy::arithmetic_side_effects \
           -W clippy::as_conversions \
           -W clippy::cast_precision_loss \
           -W clippy::cast_possible_truncation \
           -W clippy::cast_sign_loss

# The board, through the RFC2217 bridge on the Windows host (README). A board
# on another port: make flash ESP_PORT=...
ESP_PORT ?= rfc2217://host.docker.internal:4000?ign_set_control
ELF = target/riscv32imac-unknown-none-elf/release/esp32-c6-rainbow
IMAGE = target/esp32-c6-rainbow.bin

.PHONY: help build image flash monitor test lint advisory clean

define HELP_AWK
BEGIN {
	FS = ":.*##"
	printf "\nUsage: make \033[1m<target>\033[0m\n"
	printf "       make -n \033[1m<target>\033[0m prints its recipe, runs nothing\n"
}
/^##@/ { printf "\n\033[1m%s\033[0m\n", substr($$0, 5) }
/^[a-zA-Z_-]+:.*?##/ { printf "  \033[36m%-22s\033[0m %s\n", $$1, $$2 }
endef
export HELP_AWK

##@ Setup
help: ## show this help
	@awk "$$HELP_AWK" $(MAKEFILE_LIST)

##@ Build
build: ## cargo build - release, the only profile the board runs
	cargo build -p firmware --release

# One file, flashed at 0x0: espflash adds the bootloader and partition table
# esp-hal needs. 16MB is the C6 devkit's flash.
image: build ## bootloader + partition table + app, one image
	espflash save-image --chip esp32c6 --flash-size 16mb --merge --skip-padding $(ELF) $(IMAGE)

##@ Board
# espflash cannot open an rfc2217:// URL; esptool, through pyserial, can.
flash: image ## write the image to the board - [ESP_PORT=...]
	esptool --chip esp32c6 --port "$(ESP_PORT)" -b 921600 write-flash 0x0 $(IMAGE)

# --dtr 0 --rts 0: pyserial's default asserts both, which holds the C6 in reset.
monitor: ## serial console, Ctrl+] quits - [ESP_PORT=...]
	pyserial-miniterm --raw --dtr 0 --rts 0 "$(ESP_PORT)" 115200

##@ Quality
# The host crates' tests; the firmware has none - the board is its test.
test: ## cargo nextest on the host - one process per test, slow ones flagged
	cargo nextest run --workspace --exclude firmware --all-features --target $(HOST_TARGET)

# Clippy levels live in Cargo.toml's [workspace.lints.clippy]; -D warnings is
# what catches the rest. Clippy is not a lane: it is not fast enough to sit
# between you and a commit. Two targets, as in .config/make/rust.mk.
CLIPPY_FIRMWARE = cargo clippy -p firmware --all-features
CLIPPY_HOST = cargo clippy --workspace --exclude firmware --all-targets --all-features --target $(HOST_TARGET)

lint: check ## the commit gate lanes + clippy - read only
	$(CLIPPY_FIRMWARE) -- -D warnings
	$(CLIPPY_HOST) -- -D warnings

advisory: ## the lints make lint does not deny - advisory
	$(CLIPPY_FIRMWARE) -- $(ADVISORY)
	$(CLIPPY_HOST) -- $(ADVISORY)

clean: ## cargo clean
	cargo clean
