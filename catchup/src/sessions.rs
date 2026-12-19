use crate::transcript::records;
use std::{
    env, fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

pub struct Session {
    pub path: PathBuf,
    pub modified: SystemTime,
}

impl Session {
    pub fn new(path: PathBuf) -> std::io::Result<Self> {
        Ok(Self {
            modified: path.metadata()?.modified()?,
            path,
        })
    }

    pub fn stamp(&self) -> String {
        let seconds = self
            .modified
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as libc::time_t;
        let mut tm = std::mem::MaybeUninit::<libc::tm>::uninit();
        // SAFETY: localtime_r writes a complete tm to our private buffer on success.
        let time = unsafe {
            if libc::localtime_r(&seconds, tm.as_mut_ptr()).is_null() {
                return "unknown".into();
            }
            tm.assume_init()
        };
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}",
            time.tm_year + 1900,
            time.tm_mon + 1,
            time.tm_mday,
            time.tm_hour,
            time.tm_min
        )
    }
}

fn resolved(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_owned())
}

fn codex_match(path: &Path, project: &Path, current: Option<&str>) -> bool {
    let Some(Ok(header)) = records(path).ok().and_then(|mut lines| lines.next()) else {
        return false;
    };
    let meta = &header["payload"];
    header["type"] == "session_meta"
        && meta["source"].get("subagent").is_none()
        && current.is_none_or(|id| meta["id"] != id && meta["session_id"] != id)
        && meta["cwd"]
            .as_str()
            .is_some_and(|cwd| !cwd.is_empty() && resolved(Path::new(cwd)) == project)
}

pub fn discover(home: &Path, cwd: &str, codex: bool) -> Vec<Session> {
    let (root, id_var) = if codex {
        let base = env::var_os("CODEX_HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".codex"));
        (base.join("sessions"), "CODEX_THREAD_ID")
    } else {
        let key: String = cwd
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
            .collect();
        (
            home.join(".claude/projects").join(key),
            "CLAUDE_CODE_SESSION_ID",
        )
    };
    let current = env::var(id_var).ok().filter(|s| !s.is_empty());
    let project = resolved(Path::new(cwd));
    let mut dirs = vec![root];
    let mut sessions = Vec::new();
    while let Some(dir) = dirs.pop() {
        let Ok(files) = fs::read_dir(dir) else {
            continue;
        };
        for item in files.flatten() {
            let Ok(kind) = item.file_type() else { continue };
            let path = item.path();
            if codex && kind.is_dir() {
                dirs.push(path);
                continue;
            }
            if !kind.is_file() || path.extension().is_none_or(|e| e != "jsonl") {
                continue;
            }
            let include = if codex {
                item.file_name().to_string_lossy().starts_with("rollout-")
                    && codex_match(&path, &project, current.as_deref())
            } else {
                current
                    .as_ref()
                    .is_none_or(|id| path.file_stem() != Some(id.as_ref()))
            };
            if include && let Ok(session) = Session::new(path) {
                sessions.push(session)
            }
        }
    }
    sessions.sort_by_key(|s| std::cmp::Reverse(s.modified));
    if current.is_none()
        && sessions
            .first()
            .is_some_and(|s| s.modified.elapsed().unwrap_or_default().as_secs() < 120)
    {
        sessions.remove(0);
    }
    sessions
}
