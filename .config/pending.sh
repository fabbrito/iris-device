#!/usr/bin/env bash
# Pins `make upgrade` cannot move, and the release each waits for: a git
# dependency cargo never compares with crates.io, and an exact prerelease. Asks
# the crates.io index whether that release is out and says so - edits nothing.
# The pins are Cargo.toml's; the versions here follow them by hand, and the
# environment may override them to test this script.
set -uo pipefail

: "${SMARTLED_PINNED:=0.18.0}"  # esp-hal-smartled: git, at the commit with esp-hal 1.3
: "${RADIO_PINNED:=1.0.0-rc.0}" # esp-radio: =rc, until 1.0 is stable

# Every unyanked version of crate $1, one a line. The sparse index's path:
# 1-3 letters by length, longer names by their first two pairs of letters.
versions() {
	local name=$1 path
	case ${#name} in
		1 | 2) path="${#name}/$name" ;;
		3) path="3/${name:0:1}/$name" ;;
		*) path="${name:0:2}/${name:2:2}/$name" ;;
	esac
	curl -fsS "https://index.crates.io/$path" |
		grep '"yanked":false' |
		sed -n 's/.*"vers":"\([^"]*\)".*/\1/p'
}

# The newest version in stdin past pin $1, or nothing. A prerelease pin's own
# release counts: sort -V puts 1.0.0-rc.0 after 1.0.0, so a pin like that is
# compared by its base, 1.0.0, which the release itself reaches.
newest_past() {
	local pin=$1 base newest
	newest=$(sort -V | tail -n 1)
	[ -n "$newest" ] || return 0
	if [[ $pin == *-* ]]; then
		base=${pin%%-*}
		[ "$(printf '%s\n' "$base" "$newest" | sort -V | head -n 1)" = "$base" ] && echo "$newest"
	else
		[ "$newest" != "$pin" ] &&
			[ "$(printf '%s\n' "$pin" "$newest" | sort -V | tail -n 1)" = "$newest" ] && echo "$newest"
	fi
	return 0
}

check() {
	local crate=$1 pinned=$2 filter=$3 what=$4 all newer
	if ! all=$(versions "$crate"); then
		echo "pending: crates.io unreachable, $crate not checked" >&2
		return
	fi
	newer=$(grep -E "$filter" <<<"$all" | newest_past "$pinned")
	if [ -n "$newer" ]; then
		echo "pending: $crate $newer is on crates.io - $what"
	else
		echo "pending: $crate - nothing newer than $pinned yet"
	fi
}

# Any release: 0.19 is the first after the git pin's commit.
check esp-hal-smartled "$SMARTLED_PINNED" '.' \
	'swap the git pin in Cargo.toml for it'
# Stable only: another rc is no reason to move.
check esp-radio "$RADIO_PINNED" '^[0-9]+\.[0-9]+\.[0-9]+$' \
	'move off the exact prerelease pin in Cargo.toml'
