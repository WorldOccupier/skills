# Skills

A collection of [Agent Skills](https://agentskills.io/) for understanding code, making changes and checking the results in Codex, Claude Code and other compatible agents.

## Install

Choose one installation method to avoid duplicate skill folders.

- **[macOS bundle](#precompiled-macos-bundle)** includes `catchup`, `prove-it-works` and `prove-it-works-on-screen`. No Rust or Python required.
- **[Install from source](#install-from-source)** lets you choose from [all 16 skills](#skills-directory).

### Precompiled macOS bundle

1. Install Codex CLI or Claude Code CLI and FFmpeg (`brew install ffmpeg`).
2. From [GitHub Releases](https://github.com/WorldOccupier/skills/releases/latest), download the `.tar.gz` archive and matching `.sha256` file for your Mac. Choose **aarch64** for Apple Silicon or **x86_64** for Intel.
3. In the folder containing both files, run the commands below to verify and install the bundle.

```sh
arch=$(uname -m)
if [ "$arch" = arm64 ]; then arch=aarch64; fi
archive="skills-$arch-apple-darwin.tar.gz"
dest="$HOME/.local/share/worldoccupier"

shasum -a 256 -c "$archive.sha256" &&
  mkdir -p "$dest" &&
  tar -xzf "$archive" -C "$dest" &&
  "$dest/skills/install.sh"
```

**Restart your CLI.** The installer links the skills and registers the proof viewer. Keep the extracted folder in place. Setup stops if a skill link already points elsewhere.

The binaries are not notarized by Apple.

### Install from source

```sh
npx skills add WorldOccupier/skills -g
```

Use `npx skills update -g` to update installed skills.

- **Catchup** builds automatically on first use and after source changes. It requires stable Rust and Cargo.
- **Proof viewer** requires stable Rust, Cargo and FFmpeg. Run `./prove-it-works-on-screen/install.sh` from the repository root, then restart your CLI. Re-run the installer after viewer updates.

## Try it

| Ask your agent | What happens |
| --- | --- |
| “Where did we leave off?” | `catchup` summarizes the previous session in this project. |
| “Show me the navigation fix before and after.” | `prove-it-works-on-screen` captures the change and gives you a comparison page. |

Click **Open comparison** to play the recordings separately or together. The local link works while the viewer is running. Save the HTML file to keep both recordings and watch them offline.

## Skills directory

| Skill | What it does |
| --- | --- |
| [catchup](catchup/SKILL.md) | Resume work from a Claude Code or Codex session. |
| [how](how/SKILL.md) | Explain how a part of the codebase works. |
| [what](what/SKILL.md) | Answer a specific question about the code with a small visual. |
| [implement](implement/SKILL.md) | Apply this repository’s coding practices. |
| [reproduce-and-fix](reproduce-and-fix/SKILL.md) | Reproduce a bug, fix its cause and illustrate the fix. |
| [side-effect](side-effect/SKILL.md) | Identify what could break and who would notice. |
| [review-changes](review-changes/SKILL.md) | Review a change for regressions and test edge cases. |
| [prove-it-works](prove-it-works/SKILL.md) | Verify a change and leave a script to repeat the check. |
| [prove-it-works-on-screen](prove-it-works-on-screen/SKILL.md) | Compare before and after videos or screenshots. |
| [commit-message](commit-message/SKILL.md) | Write concise Git commit messages. |
| [nvim-agent-comments](nvim-agent-comments/SKILL.md) | Act on review comments left in Neovim. |
| [visualize](visualize/SKILL.md) | Explain a topic with diagrams, code sketches or diffs. |
| [explainer-video](explainer-video/SKILL.md) | Create a short animated explainer with fframes. |
| [bro](bro/SKILL.md) | Restate the last message in plain language. |
| [unslop](unslop/SKILL.md) | Edit out generic AI phrasing. |
| [reflect](reflect/SKILL.md) | Spot recurring tasks worth turning into skills. |

<details>
<summary>Command-line examples and troubleshooting</summary>

Run Catchup from your project. Omit `--source codex` for Claude Code.

```sh
~/.agents/skills/catchup/scripts/catchup --source codex --list
~/.agents/skills/catchup/scripts/catchup --source codex --pick 2
```

Check the viewer registration with `codex mcp get proof-viewer` or `claude mcp get proof-viewer`. The command should point to `target/release/proof-viewer` inside the skill folder.

To generate an offline page without MCP, run this from the repository or bundle root with absolute paths to your recordings.

```sh
echo '{"title":"Navigation transition","before":["/tmp/before.mp4"],"after":["/tmp/after.mp4"]}' |
  ./prove-it-works-on-screen/target/release/proof-viewer --once
```

If the browser link is unavailable, open the returned HTML file directly. Claude Code’s terminal also supports clickable thumbnails.

To unregister the viewer, run `codex mcp remove proof-viewer` or `claude mcp remove proof-viewer --scope user`.

</details>

<details>
<summary>Build a macOS release</summary>

Run `./packaging/package.sh` on a Mac with stable Rust to build a native archive in `dist/`. The [macOS workflow](.github/workflows/macos-bundles.yml) builds both architectures. Pushing a `skills-v*` tag also creates a draft release.

</details>
