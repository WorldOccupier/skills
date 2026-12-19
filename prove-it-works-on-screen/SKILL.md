---
name: prove-it-works-on-screen
description: Prove a change works with short before/after videos (or screenshots when a video adds nothing), shown to the user. Use after any change with a visible result, e.g. a UI fix, a layout or styling change, a new screen or flow, CLI or TUI output, a rendered chart, or when the user asks for a video, screenshots, a before/after, a GIF, or a demo of the change working.
---

Follow the prove-it-works skill first. This skill adds recordings: what the change looked like before, what it looks like after, and both shown to the user.

## Plan the shots

- Decide what the user needs to see to believe the change works. Name it in one line, e.g. "the Save button no longer overlaps the footer at 375px".
- Prefer a short video over a screenshot. A video shows the change being reached and used (the page loading, the click, the hover, the resize), which is harder to fake and easier to believe than one frame.
- Use a screenshot only when no recording tool works, or when the change is one static frame and a video would show nothing more, e.g. a copy change.
- Record only an after video for a new feature, since nothing existed before.
- Use the same page, viewport size, data, theme, and steps for both sides, so the only difference is the change.

## Capture the before

- Record the before state before you edit anything. For a bug, the before video is the reproduction.
- If you already made the change, record the before state from the base commit in a separate worktree (`git worktree add /tmp/before HEAD`) and run it on another port. Don't stash or revert the user's working tree to do this.
- Remove the worktree when you are done.

## Capture the after

- Make the change, then record the same steps again.
- Check both sides yourself before showing them. For video, pull frames out with `ffmpeg -i after.mp4 -vf fps=2 /tmp/proof/<slug>/check/%03d.png` and read those. Check that the after video really shows the fix and that nothing else on screen broke. Note the frame on each side that shows the problem or the fix most clearly; its time in seconds is its number minus 1, divided by 2 (frame `007.png` is at 3 seconds).

## How to capture

Save everything under `/tmp/proof/<short-slug>/` with absolute paths: `before.mp4` and `after.mp4` for videos, `before.png` and `after.png` for stills.

- Web app: record a short Playwright script with `recordVideo: { dir, size: { width: 1280, height: 800 } }` on the browser context and a matching viewport. Do the steps that show the change with small waits between them so they can be followed, then close the context to save the video. Playwright writes WebM; convert it with the command under "Keep videos small". If Claude in Chrome is connected, its `gif_creator` can record the flow as a GIF instead.
- Screen recording on macOS: `screencapture -v -V <seconds> out.mov` for the whole screen, or add `-R x,y,w,h` to record a region.
- CLI or TUI: record the steps with `vhs` (a tape file with `Output after.mp4`). If `vhs` isn't installed, render a still with `freeze` (`freeze --execute "<command>" -o after.png`), and if that isn't installed either, show the before and after output as text.
- Stills, when a video adds nothing: `npx -y playwright screenshot --viewport-size=1280,800 <url> after.png` for a web page, `screencapture -x -l <window-id> after.png` for one macOS window. Keep each PNG under 2 MB and at most about 1600px wide: `ffmpeg -y -i in.png -vf "scale='min(1600,iw)':-1" out.png`.

### Keep videos small

- Aim for 3 to 10 seconds that show only the change: start just before it and stop once it has happened. Cut dead time at the start with `-ss` and limit the length with `-t`.
- Convert every recording to a small MP4: at most 1280px wide, 15 fps, no audio, a few MB at most.

  ```sh
  ffmpeg -y -i raw.webm -ss 0.5 -t 10 -vf "scale='min(1280,iw)':-2,fps=15" -c:v libx264 -crf 28 -preset veryfast -pix_fmt yuv420p -an -movflags +faststart after.mp4
  ```

## Show the result

### All harnesses

Generate one portable comparison page with the `proof-viewer` MCP server. It embeds the original recordings. Keep the HTML local unless the user asks to share it. Discover its `show_proof` tool (Claude calls it `mcp__proof-viewer__show_proof`). Pass a short `title`, and `before` and `after` arrays of absolute paths. Each side accepts one video, GIF, PNG, or ordered PNG frames. Omit `before` for a new feature. Set `before_at` and `after_at` in seconds for the clearest frames. Otherwise the last frame is used.

Check the returned images. Lead the reply with the exact `[Open comparison](http://127.0.0.1:…)` Markdown link returned by the tool. Never invent a URL. Let the user click to open it. Do not launch a browser automatically. The link works on the MCP host while the server is running. In Codex CLI, keep the HTML path as plain code for later use. Only label an HTTP URL “Open comparison”. Local file links open the preview pane.

When the tool returns no browser URL (for example, in a restricted sandbox or with `--once`), show the macOS `open` command with the actual HTML path in a code block on Mac. Elsewhere give the path as plain code. If the tool returns only a path without the macOS command on Mac, the running server may predate browser links. Restart the client before retrying. In Codex CLI, link the PNGs separately for side-pane previews. Keep video links separate from images. Claude Code's optional terminal renderer provides clickable thumbnails.

If the binary is missing, build it with `cargo build --release --locked` from this skill’s directory. If the server isn't registered, run the same viewer directly with JSON on stdin, for example:

```sh
printf '%s\n' '{"title":"Save stays visible","before":["/tmp/proof/save/before.mp4"],"after":["/tmp/proof/save/after.mp4"]}' | "<skill directory>/target/release/proof-viewer" --once
```

Use actual paths. Mention the one-time setup in `install.sh` when registration is missing. If preparation fails, correct the inputs or report the error and supply the original files.

### Codex desktop and Claude Code desktop

Present evidence directly in the reply. Embed labeled before and after images with Markdown image syntax and absolute paths. For motion, attach or embed playable videos when supported, otherwise link each recording beside its still. If attachments or local images cannot render, give direct file links or absolute paths. Include the comparison page alongside the direct previews. Skip terminal-specific plugin instructions. For an ambiguous client, include the images and links.

## Report

- Say in one line what the videos show, and give their paths.
- Give the verification script from prove-it-works. Videos and screenshots don't replace it.
- If a recording doesn't match what you expected, treat it as a failed verification: fix the change and record again.
