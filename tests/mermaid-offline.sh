#!/bin/sh
# Run each mode in a fresh Linux network namespace with only loopback enabled.
set -eu

case "${1-}" in
    /*) cli=$1 ;;
    *) echo "Usage: sh tests/mermaid-offline.sh /absolute/path/to/installed/markview" >&2; exit 2 ;;
esac
test "$#" -eq 1 && test -x "$cli"
suite="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)/mermaid.browser.cjs"
node=$(command -v node)
browser=${MARKVIEW_BROWSER:-$(command -v google-chrome || command -v google-chrome-stable || command -v chromium || command -v chromium-browser || true)}
if [ -z "$browser" ]; then
    echo "No Chrome or Chromium found; set MARKVIEW_BROWSER." >&2
    exit 2
fi

run_offline() {
    # Create the namespace as root and drop privileges before running the suite.
    sudo unshare --net -- sh -eu -c '
        user=$1
        shift
        ip link set lo up
        exec runuser -u "$user" -- "$@"
    ' sh "$(id -un)" env CI=1 MARKVIEW_BROWSER="$browser" "$node" "$suite" "$cli" "$@"
}

run_offline
run_offline --review
