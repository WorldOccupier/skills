### Skills

This repo contains a bunch of skills that I have found myself using frequently. Each folder holds one skill as a `SKILL.md` file, following the Agent Skills format, so they work with Claude Code, Codex, Cursor, pi, and other agents that support it.

### Precompiled macOS bundle

The bundle includes `catchup`, `prove-it-works` and `prove-it-works-on-screen`. Install FFmpeg and at least one of Codex CLI or Claude Code CLI. You can install the bundle without Rust or Python.

Use the archive and matching `.sha256` file from the same build. For published bundles see [GitHub Releases](https://github.com/WorldOccupier/skills/releases). Choose `aarch64` for Apple Silicon or `x86_64` for Intel. From the directory containing both files, run:

```sh
arch=$(uname -m)
if [ "$arch" = arm64 ]; then arch=aarch64; fi
archive="skills-$arch-apple-darwin.tar.gz"
mkdir -p "$HOME/.local/share/worldoccupier"
shasum -a 256 -c "$archive.sha256" &&
  tar -xzf "$archive" -C "$HOME/.local/share/worldoccupier" &&
  "$HOME/.local/share/worldoccupier/skills/install.sh"
```

Keep the extracted folder in place. Setup links the skills into both discovery folders and registers the viewer in each installed CLI. It stops if another skill already occupies a link. Restart the clients after setup. The binaries are not notarized by Apple.

### Build a release

Run `./packaging/package.sh` on a Mac with stable Rust to create the native archive in `dist/`. The macOS skill bundles workflow builds both architectures on manual runs. Pushing a `skills-v*` tag also prepares a draft GitHub release for review.

### Install from source

```sh
npx skills add WorldOccupier/skills -g
```

To update later:

```sh
npx skills update -g
```

### Catchup

Run `~/.agents/skills/catchup/scripts/catchup --source codex` from your project, or omit `--source codex` for Claude Code. The launcher builds the local Rust binary with stable Cargo on first use and after updates. Use `--list` to preview sessions and `--pick 2` to read the second most recent one.

### Shared proof viewer

With Rust (stable Cargo), FFmpeg and your preferred CLI installed, run this once from the repository root:

```sh
./prove-it-works-on-screen/install.sh
```

Restart both CLIs. Check `codex mcp get proof-viewer` and `claude mcp get proof-viewer`. Both should point to the same native Rust binary `target/release/proof-viewer`. Each CLI launches its own stdio process. Keep the checkout in place. The installer migrates user registrations for this checkout’s old Python server and leaves unrelated servers intact. Re-run it after changes to the Rust code or embedded HTML. To unregister, run `codex mcp remove proof-viewer` and `claude mcp remove proof-viewer --scope user`.

Click **Open comparison** to view the page in your browser. The MCP serves that page on a private loopback URL until the server exits. Nothing opens automatically. If local listening is blocked or you use `--once`, open the returned HTML file instead.

The tool returns PNG previews and a self-contained, offline HTML comparison. The HTML file includes the full recordings, so it can be moved independently. Copy it out of the temporary folder to keep it. It opens in dark mode with a light mode switch. Each side has separate play, seek, speed and fullscreen controls. Use Play both to resume both videos from their own positions, or reset first to compare from the beginning.

Any harness with the compiled binary and FFmpeg can generate the same page without MCP. From the repository root, substitute absolute paths to your own recordings.

```sh
echo '{"title":"Navigation transition","before":["/tmp/before.mp4"],"after":["/tmp/after.mp4"]}' | prove-it-works-on-screen/target/release/proof-viewer --once
```

Claude Code's terminal hooks add clickable thumbnails. Desktop clients use images and video attachments or links directly.

### What's inside

| Skill | What it does |
| --- | --- |
| `bro` | Restates the last message in plain language, with no jargon. |
| `catchup` | Reads just the end of the last session's transcript to pick up where you left off, instead of compacting. |
| `explainer-video` | Makes a short motion-graphics explainer video in code with fframes. |
| `how` | Explains how something in the codebase works, starting with an overview and going deeper on request. |
| `implement` | My coding practices for writing and changing code. |
| `nvim-agent-comments` | Reads and acts on comments left with the nvim-agent-comments Neovim plugin. |
| `prove-it-works` | Verifies a change works before calling it done, and leaves a script you can run to check it yourself. |
| `prove-it-works-on-screen` | Does `prove-it-works`, plus short before/after videos (or screenshots when a video adds nothing) for Codex and Claude Code. |
| `reflect` | Reviews the session and lists what could be automated with new skills. |
| `reproduce-and-fix` | Reproduces a bug, fixes the root cause, and explains the fix visually. |
| `review-changes` | Reviews changes against the `implement` practices, checks them for breaking changes with `side-effect`, and tries to break them. |
| `side-effect` | Finds what a change would break, how users would notice, and gives a verdict on whether it is safe. |
| `unslop` | Cuts AI tells from writing. |
| `visualize` | Explains the current topic with diagrams, code sketches, and focused diffs. |
| `what` | Gives a short, checked answer to a "what" question about the codebase, with a minimal visual. |
