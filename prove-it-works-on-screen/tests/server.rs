use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

const BIN: &str = env!("CARGO_BIN_EXE_proof-viewer");

fn fixture(root: &Path, name: &str, color: &str) -> PathBuf {
    let file = root.join(name);
    assert!(
        Command::new("ffmpeg")
            .args([
                "-v",
                "error",
                "-f",
                "lavfi",
                "-i",
                &format!("color={color}:size=160x90:duration=0.5"),
                "-frames:v",
                if name.ends_with(".png") { "1" } else { "5" }
            ])
            .arg(&file)
            .status()
            .unwrap()
            .success()
    );
    file
}

fn session(root: &Path, args: Vec<Value>) -> Vec<Value> {
    let mut child = Command::new(BIN)
        .env("TMPDIR", root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut send = |method: &str, params: Value| {
        writeln!(
            input,
            "{}",
            json!({"jsonrpc":"2.0","id":1,"method":method,"params":params})
        )
        .unwrap();
        let reply: Value = serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap();
        reply["result"].clone()
    };
    assert_eq!(
        send("initialize", json!({"protocolVersion":"2025-06-18"}))["protocolVersion"],
        "2025-06-18"
    );
    assert_eq!(
        send("tools/list", json!({}))["tools"][0]["name"],
        "show_proof"
    );
    let replies = args
        .into_iter()
        .map(|arguments| {
            send(
                "tools/call",
                json!({"name":"show_proof","arguments":arguments}),
            )
        })
        .collect();
    drop(input);
    assert!(child.wait().unwrap().success());
    replies
}

fn page(result: &Value) -> PathBuf {
    result["content"][0]["text"]
        .as_str()
        .unwrap()
        .lines()
        .find_map(|s| s.strip_prefix("Comparison: "))
        .unwrap()
        .into()
}

#[test]
fn preview_and_gif() {
    let d = tempfile::tempdir().unwrap();
    let first = fixture(d.path(), "one.png", "red");
    let last = fixture(d.path(), "two.png", "blue");
    let gif = fixture(d.path(), "demo flow.gif", "green");
    let results = session(
        d.path(),
        vec![
            json!({"title":"<b>test</b>","before":[first,last],"after":[gif],"after_at":0}),
            json!({"after":[last]}),
        ],
    );
    let path = page(&results[0]);
    let html = fs::read_to_string(&path).unwrap();
    assert!(html.contains("&lt;b&gt;test&lt;/b&gt;"));
    assert!(html.contains("aria-label=\"After\""));
    assert!(path.with_file_name("after.mp4").is_file());
    let blocks = &results[0]["content"];
    assert_eq!(blocks.as_array().unwrap().len(), 5);
    assert_eq!(blocks[2]["data"], results[1]["content"][2]["data"]);
    assert!(
        STANDARD
            .decode(blocks[4]["data"].as_str().unwrap())
            .unwrap()
            .starts_with(b"\x89PNG")
    );
}

#[test]
fn portable_videos() {
    let d = tempfile::tempdir().unwrap();
    let before = fixture(d.path(), "one.mp4", "red");
    let after = fixture(d.path(), "two.mp4", "green");
    let result = session(d.path(), vec![json!({"before":[before],"after":[after]})]);
    let html = fs::read_to_string(page(&result[0])).unwrap();
    let clips: Vec<_> = html.split("data:video/mp4;base64,").skip(1).collect();
    assert_eq!(clips.len(), 2);
    for (part, file) in clips.iter().zip([before, after]) {
        assert_eq!(
            STANDARD.decode(part.split('"').next().unwrap()).unwrap(),
            fs::read(&file).unwrap()
        );
        assert!(!html.contains(file.to_str().unwrap()));
    }
}

#[test]
fn errors_do_not_break_next_call() {
    let d = tempfile::tempdir().unwrap();
    let video = fixture(d.path(), "demo.mp4", "blue");
    let broken = d.path().join("broken.gif");
    fs::write(&broken, b"invalid").unwrap();
    let mut requests = vec![];
    for paths in [
        json!([]),
        json!(["relative.png"]),
        json!(["/missing.png"]),
        json!([BIN]),
        json!([broken]),
        json!([video, video]),
    ] {
        requests.push(json!({"after":paths}));
    }
    for at in [-1, 99] {
        requests.push(json!({"after":[video],"after_at":at}));
    }
    requests.push(json!({"after":[video]}));
    let results = session(d.path(), requests);
    let (last, errors) = results.split_last().unwrap();
    assert!(errors.iter().all(|r| r["isError"] == true));
    assert_eq!(last["content"][2]["type"], "image");
}
