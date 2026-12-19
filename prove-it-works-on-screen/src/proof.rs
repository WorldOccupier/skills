use crate::links::Server;
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD, write::EncoderWriter};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{self, BufWriter, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const LIMIT: u64 = 2 * 1024 * 1024;
const TEMPLATE: &str = include_str!("../viewer.html");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    title: Option<String>,
    before: Option<Vec<PathBuf>>,
    after: Vec<PathBuf>,
    before_at: Option<f64>,
    after_at: Option<f64>,
}

fn extension(path: &Path) -> String {
    path.extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase()
}

fn convert(source: &Path, target: &Path, options: &[&str]) -> Result<()> {
    let format = match extension(source).as_str() {
        "png" => "png_pipe",
        "gif" => "gif",
        "mkv" | "webm" => "matroska",
        "mp4" | "mov" | "m4v" => "mov",
        _ => bail!("Pass PNG frames or one GIF or video"),
    };
    // Keep FFmpeg output out of the MCP transport and avoid a full stderr pipe.
    let log = tempfile::tempfile()?;
    let mut child = Command::new("ffmpeg")
        .args([
            "-nostdin",
            "-v",
            "error",
            "-protocol_whitelist",
            "file",
            "-f",
            format,
            "-i",
        ])
        .arg(source)
        .arg("-an")
        .args(options)
        .arg(target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(log.try_clone()?)
        .spawn()
        .context("Cannot start ffmpeg")?;
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            if status.success() && target.is_file() {
                return Ok(());
            }
            use io::{Read, Seek};
            let mut log = log;
            log.rewind()?;
            let mut bytes = Vec::new();
            log.take(500).read_to_end(&mut bytes)?;
            let reason = String::from_utf8_lossy(&bytes);
            bail!(
                "{}: {}",
                source.display(),
                if reason.is_empty() {
                    "No frame at requested time"
                } else {
                    reason.trim()
                }
            )
        }
        if start.elapsed() > Duration::from_secs(120) {
            let _ = child.kill();
            child.wait()?;
            bail!("FFmpeg timed out")
        }
        thread::sleep(Duration::from_millis(15));
    }
}

fn prepare(
    folder: &Path,
    side: &str,
    paths: &[PathBuf],
    at: Option<f64>,
) -> Result<(PathBuf, Option<PathBuf>)> {
    let source = paths.last().context("At least one path is required")?;
    for path in paths {
        ensure!(path.is_absolute(), "Pass absolute paths");
        ensure!(path.is_file(), "{}: no such file", path.display());
        ensure!(
            paths.len() == 1 || extension(path) == "png",
            "Only PNG frames can be combined"
        );
    }
    ensure!(at.is_none_or(|n| n >= 0.), "{side}_at must be nonnegative");
    let preview = folder.join(format!("{side}.png"));
    let recording = match extension(source).as_str() {
        "png" => {
            ensure!(
                source.metadata()?.len() <= LIMIT,
                "Downscale PNGs to 2 MiB or less"
            );
            convert(source, &preview, &["-frames:v", "1"])?;
            None
        }
        ext => {
            let movie = if ext == "mp4" {
                source.clone()
            } else {
                let mp4 = folder.join(format!("{side}.mp4"));
                convert(
                    source,
                    &mp4,
                    &[
                        "-vf",
                        "pad=ceil(iw/2)*2:ceil(ih/2)*2",
                        "-c:v",
                        "libx264",
                        "-pix_fmt",
                        "yuv420p",
                        "-movflags",
                        "+faststart",
                    ],
                )?;
                mp4
            };
            let mut args = vec!["-vf", r"scale=min(1280\,iw):-2"];
            let seconds;
            if let Some(time) = at {
                seconds = time.to_string();
                args.extend(["-ss", &seconds, "-frames:v", "1"]);
            } else {
                args.extend(["-update", "1"])
            }
            convert(source, &preview, &args)?;
            Some(movie)
        }
    };
    ensure!(
        preview.metadata()?.len() <= LIMIT,
        "Preview exceeds 2 MiB. Reduce capture resolution."
    );
    Ok((preview, recording))
}

pub fn render(args: &Value, server: Option<&mut Server>) -> Result<Vec<Value>> {
    ensure!(args.is_object(), "Expected proof arguments");
    let input: Input = serde_json::from_value(args.clone())?;
    let title = input.title.as_deref().unwrap_or("Visual proof");
    let escaped = title
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let folder = tempfile::Builder::new().prefix("proof-viewer-").tempdir()?;
    let page = folder.path().join("index.html");
    let mut output = BufWriter::new(File::create(&page)?);
    let (head, tail) = TEMPLATE
        .split_once("{{panels}}")
        .context("Missing panels slot")?;
    output.write_all(head.replace("{{title}}", &escaped).as_bytes())?;
    let mut blocks = vec![Value::Null];
    for (label, paths, at) in [
        ("Before", input.before, input.before_at),
        ("After", Some(input.after), input.after_at),
    ] {
        let Some(paths) = paths else { continue };
        let side = label.to_lowercase();
        let (preview, movie) = prepare(folder.path(), &side, &paths, at)?;
        let data = STANDARD.encode(fs::read(&preview)?);
        let mut caption = format!("{label}: {}", preview.display());
        write!(
            output,
            r#"<section class="{side}"><div class="meta"><h2>{label}</h2><small></small></div><div class="card"><div class="screen">"#
        )?;
        if let Some(video) = movie {
            caption.push_str(&format!("\n{label} video: {}", video.display()));
            write!(
                output,
                r#"<video controls playsinline preload="metadata" aria-label="{label}" poster="data:image/png;base64,{data}" src="data:video/mp4;base64,"#
            )?;
            let mut encoder = EncoderWriter::new(&mut output, &STANDARD);
            io::copy(&mut File::open(video)?, &mut encoder)?;
            encoder.finish()?;
            drop(encoder);
            write!(output, r#""></video>"#)?;
        } else {
            write!(
                output,
                r#"<img src="data:image/png;base64,{data}" alt="{label}">"#
            )?;
        }
        write!(output, "</div></div></section>")?;
        blocks.push(json!({"type":"text","text":caption}));
        blocks.push(json!({"type":"image","mimeType":"image/png","data":data}));
    }
    output.write_all(tail.as_bytes())?;
    output.flush()?;
    // Retain successful artifacts after the CLI exits, clean up failed jobs automatically.
    let _ = folder.keep();
    let mut summary = format!("{title}\nComparison: {}", page.display());
    if cfg!(target_os = "macos") {
        summary.push_str(&format!(
            "\nOpen in browser from Terminal: open '{}'",
            page.display().to_string().replace("'", "'\\''")
        ));
    }
    if let Some(url) = server.and_then(|s| s.publish(page)) {
        summary.push_str(&format!(
            "\n[Open comparison]({url}) (local to this MCP session)"
        ));
    }
    blocks[0] = json!({"type":"text","text":summary});
    Ok(blocks)
}
