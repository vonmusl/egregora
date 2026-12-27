#!/bin/sh
#
# egregora — every complex third-party crate is named in its own module, and only there.
#
# Constitution, principle XII: the runtime, the system's randomness and, with
# its feature, the network layer are each wrapped inside one module of the
# library — the runtime also in the adapter over cygnus, which runs on it —,
# so that replacing one is a change to those modules alone, and no
# public signature exposes any of them. No other crate of the workspace names
# them: an application talks to egregora, never to its machinery. A crate counts as
# named where code uses it — `name::` or `use name` —, not where a comment
# mentions it.
#
# Before it reads the repository it proves itself on
# tests/fixtures/wrapped-libraries/: good/ passes, and bad/ is refused on exactly
# the lines bad.expect lists, each as <file>:<line>:<crate>.
#
#   sh tests/contracts/wrapped-libraries.sh
#
# One line per check; exits non-zero when any check fails.

set -eu

repo="$(cd "$(dirname "$0")/../.." && pwd)"
fixtures="$repo/tests/fixtures/wrapped-libraries"
failures=0

# The library crate, relative to the repository.
library="crates/egregora"

# Each wrapped crate and the paths, under the library's src/, where it may be
# named: a folder ends in /, a file is named whole. The adapter over cygnus runs
# on cygnus's own runtime, tokio, so the two meet in cygnus/; cygnus's backend
# on AWS-LC is the adapter's tests' alone (specs/001-links, research R10). The
# signature's crate is named where messages are checked, and in the tests' bench,
# which signs with throwaway keys (specs/003-messages, research R3).
rules="
	tokio=runtime.rs,runtime/,cygnus/
	getrandom=random.rs
	cygnus_core=cygnus/
	cygnus_aws_lc=cygnus/tests.rs
	ed25519_dalek=messages/signed.rs,testing.rs"

check() {
	if [ "$2" = ok ]; then
		printf '  ok  %s\n' "$1"
	else
		printf 'FAIL  %s — %s\n' "$1" "$2"
		failures=$((failures + 1))
	fi
}

# Whether the file `$1` (relative to src/) may name the crate whose places are `$2`.
allowed() {
	for place in $(printf '%s\n' "$2" | tr ',' ' '); do
		case "$place" in
		*/) case "$1" in "$place"*) return 0 ;; esac ;;
		*) [ "$1" = "$place" ] && return 0 ;;
		esac
	done
	return 1
}

# Every line of the Rust files under `$1` (whose paths are reported relative to
# `$1`) that names a wrapped crate where it may not, as <file>:<line>:<crate>.
# With `$2` = any, every naming is an offence: the tree is not the library's.
offences() {
	(cd "$1" && find . -name '*.rs' | sed 's|^\./||' | sort) | while read -r file; do
		for rule in $rules; do
			crate="${rule%%=*}"
			places="${rule#*=}"
			if [ "${2:-}" != any ] && allowed "$file" "$places"; then
				continue
			fi
			awk -v crate="$crate" -v file="$file" '
				/^[[:space:]]*\/\// { next }
				{
					if (match($0, "(^|[^A-Za-z0-9_:])" crate "::") || match($0, "use[[:space:]]+(::)?" crate "([[:space:]]*;|::|[[:space:]]+as)"))
						print file ":" FNR ":" crate
				}
			' "$1/$file"
		done
	done
}

# First the check itself.
found="$(offences "$fixtures/good/src" | tr '\n' ' ')"
if [ -z "$found" ]; then check "the fixture good/ passes" ok; else check "the fixture good/ passes" "refused on: $found"; fi

found="$(offences "$fixtures/bad/src" | tr '\n' ' ')"
expected="$(tr '\n' ' ' <"$fixtures/bad.expect")"
if [ "$found" = "$expected" ]; then
	check "the fixture bad/ is refused on the lines bad.expect lists" ok
else
	check "the fixture bad/ is refused on the lines bad.expect lists" "refused on: $found; expected: $expected"
fi

# Then the library, and every other crate of the workspace.
found="$(offences "$repo/$library/src" | tr '\n' ' ')"
if [ -z "$found" ]; then check "egregora names each wrapped crate in its own module only" ok; else check "egregora names each wrapped crate in its own module only" "$found"; fi

others=""
for crate in "$repo"/crates/*/; do
	[ "${crate%/}" = "$repo/$library" ] && continue
	[ -d "$crate/src" ] || continue
	others="$others$(offences "$crate/src" any | sed "s|^|$(basename "$crate")/|" | tr '\n' ' ')"
done
if [ -z "$others" ]; then check "no other crate of the workspace names a wrapped crate" ok; else check "no other crate of the workspace names a wrapped crate" "$others"; fi

[ "$failures" -eq 0 ] || exit 1
printf 'all checks passed\n'
