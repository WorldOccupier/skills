#!/bin/sh
set -eu
root=$(cd "$(dirname "$0")" && pwd -P)
server="$root/target/release/proof-viewer"
legacy="$root/server.py"
command -v ffmpeg >/dev/null || { echo "Install ffmpeg first" >&2; exit 1; }
if [ -f "$root/Cargo.toml" ]; then
    CARGO_TARGET_DIR="$root/target" cargo build --locked --release --manifest-path "$root/Cargo.toml"
elif [ ! -x "$server" ]; then
    echo "Missing proof-viewer binary in $root" >&2
    exit 1
fi
status=0

register() {
    if [ "$client" = claude ]; then
        claude mcp add --scope user proof-viewer -- "$@"
    else
        codex mcp add proof-viewer -- "$@"
    fi
}

for client in codex claude; do
    command -v "$client" >/dev/null || continue
    if ! existing=$("$client" mcp get proof-viewer 2>/dev/null); then
        register "$server" || status=1
        continue
    fi
    cmd=$(printf '%s\n' "$existing" | sed -n 's/^ *[Cc]ommand: //p')
    args=$(printf '%s\n' "$existing" | sed -n 's/^ *[Aa]rgs: //p')
    if [ "$cmd" = "$server" ]; then
        echo "$client already points to $server"
        continue
    fi
    if [ "$args" != "$legacy" ] || [ "${cmd##*/}" != python3 ]; then
        echo "Leaving unrelated $client registration intact. Check $client mcp get proof-viewer." >&2
        status=1
        continue
    fi
    if [ "$client" = claude ]; then
        printf '%s\n' "$existing" | grep -q 'Scope: User config' || { echo "Skipping non-user Claude registration" >&2; status=1; continue; }
        claude mcp remove proof-viewer --scope user || { status=1; continue; }
    else
        codex mcp remove proof-viewer || { status=1; continue; }
    fi
    if ! register "$server"; then
        echo "Registration failed. Restoring previous launcher." >&2
        register "$cmd" "$legacy"
        status=1
    fi
done
exit "$status"
