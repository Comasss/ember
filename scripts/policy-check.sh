#!/bin/sh
# Fails when code the hard rules in AGENTS.md forbid comes back:
#
# - Phoenix's early-access gate: its locators, its evaluator,
#   `client_access::enforced`, the strings those were anchored on, a gate-only
#   launch mode, or a patch on the 14-day build expiry of early-access builds.
# - A system tray or menu bar icon: `Shell_NotifyIconW` on Windows,
#   `NSStatusItem` on macOS, StatusNotifier or AppIndicator on Linux.
#
#   sh scripts/policy-check.sh
#
# Run from the repository root. Only tracked files are read, matched
# case-insensitively as extended regexes.
set -eu

gate='access[ _-]*gate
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

tray='shell_notifyicon
notifyicondata
nim_(add|modify|delete)
nsstatusitem
nsstatusbar
statusitemwithlength
appindicator
statusnotifier
traywindow
start_tray
trayconfig'

# This script and the rules that name what it forbids.
allowed=':!scripts/policy-check.sh
:!AGENTS.md'

patterns=${TMPDIR:-/tmp}/ember-policy.$$
trap 'rm -f "$patterns"' EXIT
failed=0

check() {
   printf '%s\n' "$2" >"$patterns"
   # shellcheck disable=SC2046
   if git grep -nIiE -f "$patterns" -- . $(printf '%s\n' "$allowed"); then
      echo "::error::$1" >&2
      failed=1
   fi
}

check "access gate code or text is back (lines above). Ember never touches Phoenix's early access screen or build expiry." "$gate"
check "a tray or menu bar icon is back (lines above). Ember puts its actions in User Settings and shortcuts instead." "$tray"

if [ "$failed" -ne 0 ]; then
   exit 1
fi
echo "policy check passed"
