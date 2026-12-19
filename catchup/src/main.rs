mod sessions;
mod tail;
mod transcript;
use anyhow::{Context, Result, bail, ensure};
use sessions::Session;
use std::{env, path::PathBuf};

const HELP: &str = "Usage: catchup [OPTIONS]
Print the end of a previous session for this directory.

  --source claude|codex  Transcript source (default claude)
  --cwd PATH             Project directory (default current directory)
  --list                 List up to ten previous sessions
  --pick N               Select the Nth most recent session (default 1)
  --session PATH         Read a JSONL transcript directly
  --prompts N            Last user prompts to show (default 3)
  --chars N              Approximate character budget (default 12000)
  -h, --help             Show help";

fn main() -> Result<()> {
    let mut cwd = env::current_dir()?.to_string_lossy().into_owned();
    let mut source = String::from("claude");
    let mut list = false;
    let mut session = None;
    let (mut pick, mut prompts, mut chars) = (1usize, 3usize, 12000usize);
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        let (key, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(k, v)| (k, Some(v.to_owned())));
        let value = || {
            inline
                .or_else(|| args.next())
                .with_context(|| format!("missing value for {key}"))
        };
        match key {
            "-h" | "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            "--list" if arg == "--list" => list = true,
            "--source" => source = value()?,
            "--cwd" => cwd = value()?,
            "--session" => session = Some(PathBuf::from(value()?)),
            "--pick" => pick = value()?.parse().context("invalid --pick")?,
            "--prompts" => prompts = value()?.parse().context("invalid --prompts")?,
            "--chars" => chars = value()?.parse().context("invalid --chars")?,
            _ => bail!("Unknown argument {arg}\n{HELP}"),
        }
    }
    ensure!(
        matches!(source.as_str(), "claude" | "codex"),
        "--source must be claude or codex"
    );
    let home = env::home_dir().context("Home directory unavailable")?;
    let selected = if let Some(path) = session {
        let path = path.strip_prefix("~").map(|p| home.join(p)).unwrap_or(path);
        Session::new(path)?
    } else {
        let mut sessions = sessions::discover(&home, &cwd, source == "codex");
        ensure!(!sessions.is_empty(), "No past sessions found for {cwd}");
        if list {
            for (i, s) in sessions.iter().take(10).enumerate() {
                println!(
                    "{}. {}  {}\n   last prompt: {}",
                    i + 1,
                    s.stamp(),
                    s.path.display(),
                    tail::preview(&s.path)?
                );
            }
            return Ok(());
        }
        ensure!(
            (1..=sessions.len()).contains(&pick),
            "--pick must be between 1 and {}",
            sessions.len()
        );
        sessions.swap_remove(pick - 1)
    };
    let tail = tail::Tail::read(&selected.path, prompts, chars)?;
    println!(
        "Session: {}  (last active {})",
        selected.path.display(),
        selected.stamp()
    );
    tail.print();
    Ok(())
}
