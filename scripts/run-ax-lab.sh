#!/bin/bash
# Launch as its own macOS application, never inherit a terminal's AX authorization.
set -euo pipefail
app=${1:?Supply the path printed by package-ax-lab.sh}
mode=${2:---check}
case "$mode" in
  --check|--identity|--once|--lifecycle|--bench) ;;
  *) echo "Use --check, --identity, --once, --lifecycle or --bench" >&2; exit 2 ;;
esac
[[ -f "$app/Contents/MacOS/ord-ax-observer" ]]
codesign --verify --deep --strict "$app"
log=$(mktemp "${TMPDIR:-/tmp}/ord-ax.XXXXXX")
trap 'unlink "$log"' EXIT
open -n -W --stdout "$log" --stderr "$log" "$app" --args "$mode"
# Launch Services can return early for short-lived preflights. Wait for local
# output only. Never repeat an AX request when launch status is uncertain.
for _ in {1..30}; do
  if grep -Eq '^(PASS$|STOP )' "$log"; then break; fi
  sleep 0.05
done
cat "$log"
if grep -q '^STOP Permission' "$log"; then
  printf 'System Settings > Privacy & Security > Accessibility > + > Cmd-Shift-G\n%s\n' "$app"
  echo 'Grant only to this observer if you choose. macOS grants broad access. Revoke after use.'
fi
grep -qx 'PASS' "$log"
