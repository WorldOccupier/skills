use serde_json::{Value, json};
use std::{fs, path::Path, process::Command};

fn write(path: &Path, rows: &[Value]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut data = rows
        .iter()
        .map(Value::to_string)
        .collect::<Vec<_>>()
        .join("\n");
    data.push_str("\n{"); // Partial trailing record in a live transcript.
    fs::write(path, data).unwrap();
}

fn run(home: &Path, args: &[&str]) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_catchup"))
        .env("HOME", home)
        .env("CODEX_HOME", home.join("codex"))
        .env("CLAUDE_CODE_SESSION_ID", "live")
        .env("CODEX_THREAD_ID", "live")
        .current_dir(home)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{:?}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn user(text: &str) -> Value {
    json!({"type":"user","message":{"content":text}})
}

#[test]
fn claude_commands_and_tool_runs() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let dir = home.join(".claude/projects/-some-project");
    write(&dir.join("live.jsonl"), &[user("hidden")]);
    let tools: Vec<_> = ["a", "b", "a", "c", "d", "e", "f", "g"]
        .iter()
        .map(|file| json!({"type":"tool_use","name":"Edit","input":{"file_path":file}}))
        .collect();
    write(
        &dir.join("previous.jsonl"),
        &[
            user("<command-name>/clear</command-name>"),
            user(
                "<command-message>how</command-message><command-name>/how</command-name><command-args>does X work</command-args>",
            ),
            json!({"type":"assistant","message":{"content":tools}}),
            json!({"type":"assistant","message":{"content":[{"type":"tool_use","name":"Read","input":{"file_path":"untouched"}}]}}),
        ],
    );
    let out = run(home, &["--cwd", "/some.project"]);
    assert!(out.contains("USER: /how does X work"));
    assert!(out.contains("Edit a; Edit b; Edit a; Edit c; Edit d; Edit e; +3 more"));
    assert!(out.ends_with("- b\n- a\n- c\n- d\n- e\n- f\n- g\n"));
    assert!(!out.contains("hidden") && !out.contains("clear"));
}

#[test]
fn codex_filters_and_preview() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    for id in ["live", "other", "child", "past"] {
        let cwd = if id == "other" {
            "/"
        } else {
            home.to_str().unwrap()
        };
        let source = if id == "child" {
            json!({"subagent":"review"})
        } else {
            json!("cli")
        };
        write(
            &home.join(format!("codex/sessions/2026/12/19/rollout-{id}.jsonl")),
            &[
                json!({"type":"session_meta","payload":{"session_id":id,"cwd":cwd,"source":source}}),
                json!({"type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"hello\nthere"}]}}),
                json!({"type":"response_item","payload":{"type":"reasoning","text":"hidden"}}),
                json!({"type":"response_item","payload":{"type":"function_call","name":"exec","arguments":"hidden"}}),
                json!({"type":"response_item","payload":{"type":"function_call_output","output":"hidden"}}),
                json!({"type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"ready"}]}}),
            ],
        );
    }
    let list = run(home, &["--source=codex", "--list"]);
    assert!(list.ends_with("rollout-past.jsonl\n   last prompt: hello there\n"));
    assert_eq!(list.lines().count(), 2);
    let out = run(home, &["--source", "codex", "--pick", "1"]);
    assert!(out.ends_with("USER: hello\nthere\n\n  (tools: exec)\n\nAGENT: ready\n"));
    assert!(!out.contains("hidden"));
}

#[test]
fn compaction_prompts_and_unicode_budget() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    write(
        &home.join("s.jsonl"),
        &[
            user("old"),
            json!({"type":"compacted","payload":{"message":"summary"}}),
            user("second"),
            user("🌱🌱🌱"),
        ],
    );
    let read = |args: &[&str]| run(home, &[&["--session", "s.jsonl"][..], args].concat());
    let all = read(&[]);
    assert!(all.contains("2 of 3 user prompts since the latest compaction summary"));
    assert!(all.contains("EARLIER SUMMARY: summary"));
    assert!(!all.contains("USER: old"));
    assert!(!read(&["--prompts", "1"]).contains("second"));
    assert!(read(&["--chars", "4"]).contains("second"));
    assert!(!read(&["--chars", "3"]).contains("second"));
}

#[test]
fn missing_live_id_skips_recent_session() {
    let temp = tempfile::tempdir().unwrap();
    let home = temp.path();
    let dir = home.join(".claude/projects/-project");
    write(&dir.join("past.jsonl"), &[user("previous")]);
    fs::File::open(dir.join("past.jsonl"))
        .unwrap()
        .set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(86400))
        .unwrap();
    write(&dir.join("new.jsonl"), &[user("current")]);
    let out = Command::new(env!("CARGO_BIN_EXE_catchup"))
        .env("HOME", home)
        .env_remove("CLAUDE_CODE_SESSION_ID")
        .args(["--cwd", "/project", "--list"])
        .output()
        .unwrap();
    let list = String::from_utf8(out.stdout).unwrap();
    assert!(list.contains("previous") && !list.contains("current"));
}
