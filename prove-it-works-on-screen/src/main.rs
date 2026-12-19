mod links;
mod proof;

use anyhow::Result;
use serde_json::{Value, json};
use std::io::{self, BufRead, Write};

fn tool() -> Value {
    let paths = json!({"type":"array","minItems":1,"items":{"type":"string"},
        "description":"Absolute paths to ordered PNG frames or one video or GIF."});
    let seconds = json!({"type":"number","minimum":0,"description":"Preview time in seconds. Defaults to the last frame."});
    json!({"name":"show_proof",
        "description":"Preview local before/after evidence and return portable HTML. Include the returned Open comparison URL in your reply when available.",
        "inputSchema":{"type":"object","required":["after"],"additionalProperties":false,
            "properties":{"title":{"type":"string"},"before":paths,"after":paths,
                          "before_at":seconds,"after_at":seconds}}})
}

fn respond(request: Value, server: &mut links::Server) -> Option<Value> {
    let id = request.get("id")?;
    let params = &request["params"];
    let result = match request["method"].as_str() {
        Some("initialize") => {
            let versions = ["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"];
            let version = params["protocolVersion"]
                .as_str()
                .filter(|v| versions.contains(v))
                .unwrap_or("2025-11-25");
            json!({"protocolVersion":version,"capabilities":{"tools":{}},
                "serverInfo":{"name":"proof-viewer","version":env!("CARGO_PKG_VERSION")}})
        }
        Some("ping") => json!({}),
        Some("tools/list") => json!({"tools":[tool()]}),
        Some("tools/call") if params["name"] == "show_proof" => {
            match proof::render(&params["arguments"], Some(server)) {
                Ok(content) => json!({"content":content}),
                Err(e) => {
                    json!({"isError":true,"content":[{"type":"text","text":format!("{e:#}")}]})
                }
            }
        }
        _ => {
            return Some(
                json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Unknown method or tool"}}),
            );
        }
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}

fn main() -> Result<()> {
    let input = io::stdin().lock();
    if std::env::args().nth(1).as_deref() == Some("--once") {
        for block in proof::render(&serde_json::from_reader(input)?, None)? {
            if let Some(text) = block["text"].as_str() {
                println!("{text}")
            }
        }
        return Ok(());
    }
    let mut server = links::Server::default();
    let mut output = io::stdout().lock();
    for line in input.lines() {
        let response = match serde_json::from_str(&line?) {
            Ok(request) => respond(request, &mut server),
            Err(_) => Some(
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"Parse error"}}),
            ),
        };
        if let Some(value) = response {
            serde_json::to_writer(&mut output, &value)?;
            writeln!(output)?;
            output.flush()?;
        }
    }
    Ok(())
}
