#!/bin/sh
# Fails when code that opens, skips or hooks Phoenix's early-access gate comes
# back: its locators, its evaluator, `client_access::enforced`, the strings
# those were anchored on, a gate-only launch mode, or a patch on the 14-day
# build expiry of early-access builds. The mod runs only on
# accounts that already have Phoenix (AGENTS.md, Hard rules).
#
#   sh scripts/policy-check.sh
#
# Run from the repository root. Only tracked files are read.
set -eu

# One pattern per line, matched case-insensitively as extended regexes.
patterns='access[ _-]*gate
gate[ _-]*only
access[ _-]*evaluator
access[ _-]*enforced
client[ _-]*access
clientaccessgate
desktop_access_gate_blocked
phoenix-app-access
isn.t available for your account
(^|[^a-z_])no_gate([^a-z_]|$)
open_gate
build[ _-]*expir
expiry[ _-]*(killswitch|patch)'

# This script and the rule that names what it forbids.
allowed=':!scripts/policy-check.sh
:!AGENTS.md'

found=0
printf '%s\n' "$patterns" >"${TMPDIR:-/tmp}/ember-gate-patterns.$$"
trap 'rm -f "${TMPDIR:-/tmp}/ember-gate-patterns.$$"' EXIT
# shellcheck disable=SC2086
if git grep -nIiE -f "${TMPDIR:-/tmp}/ember-gate-patterns.$$" -- . $(printf '%s\n' "$allowed"); then
   found=1
fi
if [ "$found" -ne 0 ]; then
   echo "::error::access gate code or text is back (see the lines above). Ember never touches Phoenix's early-access gate." >&2
   exit 1
fi
echo "no access gate code found"
