#!/bin/sh
# Build one relocatable bundle. The default target is the build host.
set -eu
cd "$(dirname "$0")/.."
target=${1:-$(rustc -vV | sed -n 's/^host: //p')}
case "$target" in
    aarch64-apple-darwin|x86_64-apple-darwin) ;;
    *) echo "Unsupported macOS target: $target" >&2; exit 1 ;;
esac
mkdir -p dist
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
bundle="$stage/skills"
for skill in catchup prove-it-works-on-screen; do
    bin=catchup
    if [ "$skill" = prove-it-works-on-screen ]; then bin=proof-viewer; fi
    cargo build --release --locked --target "$target" --manifest-path "$skill/Cargo.toml" --target-dir "$skill/target"
    mkdir -p "$bundle/$skill/target/release"
    cp "$skill/target/$target/release/$bin" "$bundle/$skill/target/release/"
done
mkdir -p "$bundle/catchup/scripts" "$bundle/prove-it-works-on-screen/.claude-plugin" "$bundle/prove-it-works"
cp catchup/scripts/catchup "$bundle/catchup/scripts/"
cp prove-it-works-on-screen/.claude-plugin/plugin.json "$bundle/prove-it-works-on-screen/.claude-plugin/"
cp -R prove-it-works-on-screen/hooks prove-it-works-on-screen/install.sh "$bundle/prove-it-works-on-screen/"
for skill in catchup prove-it-works-on-screen prove-it-works; do
    cp "$skill/SKILL.md" "$bundle/$skill/"
done
cp packaging/install.sh "$bundle/"
archive="skills-$target.tar.gz"
COPYFILE_DISABLE=1 tar -czf "dist/$archive" -C "$stage" skills
(cd dist && shasum -a 256 "$archive" > "$archive.sha256")
echo "Created dist/$archive"
