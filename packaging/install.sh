#!/bin/sh
# Run from the extracted archive in its permanent location.
set -eu
root=$(cd "$(dirname "$0")" && pwd -P)
command -v ffmpeg >/dev/null || { echo "Install FFmpeg first (brew install ffmpeg)." >&2; exit 1; }
command -v codex >/dev/null || command -v claude >/dev/null || { echo "Install Codex CLI or Claude Code first." >&2; exit 1; }
"$root/catchup/scripts/catchup" --help >/dev/null
"$root/prove-it-works-on-screen/target/release/proof-viewer" </dev/null
for action in check link; do
    for base in "$HOME/.agents/skills" "$HOME/.claude/skills"; do
        for skill in catchup prove-it-works prove-it-works-on-screen; do
            link="$base/$skill"
            if [ -e "$link" ] || [ -L "$link" ]; then
                if [ ! "$link" -ef "$root/$skill" ]; then
                    echo "Existing skill at $link. Leaving it untouched." >&2
                    exit 1
                fi
            elif [ "$action" = link ]; then
                mkdir -p "$base"
                ln -s "$root/$skill" "$link"
            fi
        done
    done
done
"$root/prove-it-works-on-screen/install.sh"
echo "Restart your CLI to load the skills."
