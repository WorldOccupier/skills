use serde_json::Value;
use std::{
    fs::File,
    io::{self, BufRead, BufReader},
    path::Path,
};

#[derive(PartialEq, Eq, Clone, Copy)]
pub enum Role {
    User,
    Agent,
    Summary,
    Tool,
}
use Role::*;

pub struct Entry {
    pub role: Role,
    pub text: String,
    pub file: Option<String>,
}

// A live transcript can end with a partially written record.
pub fn records(path: &Path) -> io::Result<impl Iterator<Item = io::Result<Value>>> {
    Ok(BufReader::new(File::open(path)?)
        .split(b'\n')
        .filter_map(|line| match line {
            Ok(bytes) => serde_json::from_str(&String::from_utf8_lossy(&bytes))
                .ok()
                .map(Ok),
            Err(err) => Some(Err(err)),
        }))
}

fn tag<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    s.split_once(&format!("<{name}>"))?
        .1
        .split_once(&format!("</{name}>"))
        .map(|(value, _)| value)
}

fn message(role: Role, raw: &str) -> Option<Entry> {
    let text = raw.trim();
    if text.is_empty() {
        return None;
    }
    let text = if role == User && text.starts_with("<command-message>") {
        format!(
            "{} {}",
            tag(text, "command-name")?,
            tag(text, "command-args").unwrap_or("")
        )
        .trim()
        .to_owned()
    } else if text.starts_with('<') {
        return None;
    } else {
        text.to_owned()
    };
    Some(Entry {
        role,
        text,
        file: None,
    })
}

fn tool(name: &str, args: &Value) -> Entry {
    let detail = [
        "file_path",
        "notebook_path",
        "path",
        "description",
        "command",
        "pattern",
        "query",
        "url",
    ]
    .iter()
    .find_map(|key| args[*key].as_str().filter(|v| !v.is_empty()))
    .unwrap_or("");
    let detail: String = detail
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(100)
        .collect();
    let file = match name {
        "Edit" | "Write" | "MultiEdit" | "NotebookEdit" => ["file_path", "notebook_path"]
            .iter()
            .find_map(|k| args[*k].as_str().filter(|p| !p.is_empty()))
            .map(str::to_owned),
        _ => None,
    };
    Entry {
        role: Tool,
        text: format!("{name} {detail}").trim().to_owned(),
        file,
    }
}

fn blocks(value: &Value) -> &[Value] {
    value.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn content(value: &Value, kinds: &[&str]) -> String {
    if let Some(s) = value.as_str() {
        return s.to_owned();
    }
    blocks(value)
        .iter()
        .filter(|b| kinds.contains(&b["type"].as_str().unwrap_or("")))
        .filter_map(|b| b["text"].as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn entries(record: &Value) -> Vec<Entry> {
    let payload = &record["payload"];
    let body = &record["message"]["content"];
    let entry = match record["type"].as_str() {
        Some("compacted") => message(Summary, payload["message"].as_str().unwrap_or("")),
        // Only visible messages and tool names. Never include reasoning or tool results.
        Some("response_item") => match payload["type"].as_str() {
            Some("message") => {
                let role = match payload["role"].as_str() {
                    Some("user") => User,
                    Some("assistant") => Agent,
                    _ => return vec![],
                };
                message(
                    role,
                    &content(&payload["content"], &["input_text", "output_text"]),
                )
            }
            Some("function_call" | "custom_tool_call") => Some(tool(
                payload["name"].as_str().unwrap_or("tool"),
                &Value::Null,
            )),
            _ => None,
        },
        _ if record["isCompactSummary"] == true => Some(Entry {
            role: Summary,
            text: content(body, &["text"]),
            file: None,
        }),
        _ if record["isMeta"] == true || record["isSidechain"] == true => None,
        Some("user") => message(User, &content(body, &["text"])),
        Some("assistant") => {
            return blocks(body)
                .iter()
                .filter_map(|block| match block["type"].as_str() {
                    Some("text") => message(Agent, block["text"].as_str()?),
                    Some("tool_use") => Some(tool(block["name"].as_str()?, &block["input"])),
                    _ => None,
                })
                .collect();
        }
        _ => None,
    };
    entry.into_iter().collect()
}
