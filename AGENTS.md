# esp32-c6-rainbow

Firmware for the ESP32-C6 devkit's RGB LED: an HSV-disk spiral. What it is meant to be lives in
`docs/DESIGN.md`; vocabulary is `docs/CONTEXT.md`.

**Write terse.** Sacrifice grammar for concision — prose, comments, commits, this file.

## Defer

Defer building until needed; revise decisions as issues surface.

Exempt from deferral — decide before the code lands. The test is reversibility cost, not importance:
an important decision that stays cheap to reverse still defers.

- durable storage shapes — anything written to flash beyond the image
- boundaries later code assumes — layout, naming, dependency direction

## The board

The board is the maintainer's desk devkit, reached through the RFC2217 bridge (README). An agent may
run `make flash` and `make monitor` on it, and read its console, without asking.

Ask first for anything that changes the board beyond the image: erasing flash, reading or restoring
a flash dump, writing eFuses, or a different board. The merge, a push, secrets and repository
settings are the maintainer's.

The bridge takes one connection: an agent never flashes while the maintainer's monitor is open. A
port that refuses is busy — ask, never kill what holds it.

The board's page is reachable from the sandbox when its network policy allows the board's address.
An agent may read `/state` and post settings to test a change, and leaves the defaults behind. The
address comes from the console, never from git.

## Guardrails

- Credentials never enter git — env, or a file `.gitignore` already covers.
- PII (IPs, MACs, home-network details, location) never enters git — config or env instead. A flash
  dump carries the board's MAC: it stays out of the tree.
- The repository is meant to be published; a disclosure is what no later commit undoes.

## The commit gate

Lanes come from copies of `fabbrito/repokit`'s templates, owned here: `.config/lefthook/` grades the
staged set on commit, `.config/make/` the whole tree as `make check` / `make fmt`. A lane lives in
both. This repo's own jobs sit in `lefthook.yml` — never a template's job name, the extended one
wins — and the Makefile, as another `check::` / `fmt::`. Message policy is
`.config/commitlint.config.mjs`, graded by commitlint. Per-repo tool flags go in the tool's own
config (`dprint.json`, `rustfmt.toml`).

Tools are pinned in mise — the gate's lanes in `.config/mise/conf.d/`, one file a lane; the build's
and the board's tools in `mise.toml` — Rust in `rust-toolchain.toml`. Hooks and `make` put mise's
tools on `PATH` themselves and fail without mise — never fall back to a system copy. Run the lanes
with `make check` / `make fmt`; lefthook is the git hooks only, never `lefthook run` by hand.

The gate is lanes matching paths by glob. A file no lane matches is never formatted or linted, so a
new kind of file means a lane. A missing tool fails: a skipped lane is not a green commit. Clippy is
not a lane — not fast enough to sit between you and a commit; it is `make lint`.

## Comments earn their keep

A comment carries knowledge from outside the code it sits on: why this choice, what breaks
otherwise, the gotcha the API hides. Narration of the code below it goes stale and dies. One line
where one line does.

## Promote what spans

Where knowledge lives, in order: `code > comments > docs > README`. Moving right raises altitude;
write at the lowest level that holds the knowledge.

| Where             | Holds                                                                       |
| ----------------- | --------------------------------------------------------------------------- |
| `docs/DESIGN.md`  | what the firmware is meant to be — the effect, the hardware, its invariants |
| `AGENTS.md`       | how to work here — the process an agent follows, never facts about the code |
| `docs/CONTEXT.md` | domain vocabulary                                                           |
| `README.md`       | orientation — layout, setup, where the docs are                             |
| `docs/agents/`    | how the engineering skills read this repo — domain docs consumption         |

A settled decision the project still lives under a year from now goes to `docs/adr/` — what was
chosen, what it costs, what reverses it, no paths or symbols.

Contradicting a row is allowed. Doing it quietly is not — name the line, and say which of the two
you would change.

**AGENTS.md is not a knowledge base.** The test: a rule that survives the code being rewritten is
process, and stays. A rule that stops being true when the code changes was a doc all along.

Name things in `docs/CONTEXT.md`'s vocabulary. A concept the glossary has no term for is a signal,
not a gap to fill in passing.

## The hidden contract

`.tmp/` holds plan-internal material — plans, handoffs, session scratch — and may go stale. `docs/`
and the README never mention it: they stand alone and publishable.

## Proof

A change is proven where it can be: the compiler, the lints, asserts — a `const` assert for a
relationship between constants, an `assert!` for a runtime invariant — and tests. Logic that needs
no hardware lives in a host crate (`crates/spiral`) and is tested there: `make test`. The firmware
crate only wires that logic to the board; it has no test target, so keep logic out of it.

What only the board shows — the LED, the console — is checked on the board: flash, then read the
console. Say what was seen, not what should have been.

## Rust

A workspace: `crates/firmware`, the `no_std` binary on esp-hal, built for the board's target; every
other crate is `no_std` logic, checked and tested for the host's (`.config/make/rust.mk`). The lints
deny panics, `unwrap`, `expect`, indexing and `todo` (`Cargo.toml`): a crash is the one deliberate
failure, written as an assert or `panic!` on a programmer error. The style rulebook is
`docs/STYLE.md`.

## Commits

- Never a red tree: every commit passes formatting, lint and build.
- `type(scope): subject`, scope `firmware` or a cross-cutting name. Subject-only by default; cut
  every word the diff already says.
- AI co-authored: `Co-Authored-By:` naming the model. Never a session link — history is permanent.
