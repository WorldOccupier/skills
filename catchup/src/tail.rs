use crate::transcript::{
    Entry,
    Role::{self, *},
    entries, records,
};
use std::{
    collections::{HashMap, VecDeque},
    io,
    path::Path,
};

pub fn preview(path: &Path) -> io::Result<String> {
    let mut last = None;
    for line in records(path)? {
        for entry in entries(&line?) {
            if entry.role == User {
                last = Some(entry.text);
            }
        }
    }
    Ok(last
        .map(|s| {
            s.split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(90)
                .collect()
        })
        .unwrap_or_else(|| "(no prompts)".into()))
}

struct Block {
    role: Role,
    text: String,
    cost: usize,
}

impl From<Entry> for Block {
    fn from(entry: Entry) -> Self {
        let limit = match entry.role {
            User => 2000,
            Agent => 1500,
            Summary => 6000,
            Tool => usize::MAX,
        };
        let len = entry.text.chars().count();
        let text = if len > limit {
            let head: String = entry.text.chars().take(limit).collect();
            format!("{head}\n[... {} more characters cut]", len - limit)
        } else {
            entry.text
        };
        Self {
            role: entry.role,
            text,
            cost: len.min(limit),
        }
    }
}

#[derive(Default)]
pub struct Tail {
    blocks: VecDeque<Block>,
    prompts: usize,
    total: usize,
    chars: usize,
    files: HashMap<String, usize>,
}

impl Tail {
    pub fn read(path: &Path, prompts: usize, chars: usize) -> io::Result<Self> {
        let mut tail = Self::default();
        let mut n = 0;
        for line in records(path)? {
            for mut entry in entries(&line?) {
                if let Some(file) = entry.file.take() {
                    tail.files.insert(file, n);
                    n += 1;
                }
                tail.push(entry, prompts, chars);
            }
        }
        Ok(tail)
    }

    fn push(&mut self, entry: Entry, prompts: usize, chars: usize) {
        self.total += usize::from(entry.role == User);
        if prompts == 0 || chars == 0 {
            return;
        }
        if entry.role == Summary {
            self.blocks.clear();
            self.prompts = 0;
            self.chars = 0;
        }
        let block = Block::from(entry);
        self.prompts += usize::from(block.role == User);
        self.chars += block.cost;
        self.blocks.push_back(block);
        // Keep the shortest suffix reaching either limit, including the crossing entry.
        while let Some(first) = self.blocks.front() {
            let remaining = self.prompts - usize::from(first.role == User);
            if remaining < prompts && self.chars - first.cost < chars {
                break;
            }
            self.prompts = remaining;
            self.chars -= first.cost;
            self.blocks.pop_front();
        }
    }

    fn render(&self) -> String {
        let mut out = vec![];
        let mut iter = self.blocks.iter().peekable();
        while let Some(block) = iter.next() {
            let label = match block.role {
                User => "USER",
                Agent => "AGENT",
                Summary => "EARLIER SUMMARY",
                Tool => {
                    let mut tools = vec![block.text.as_str()];
                    let mut hidden = 0;
                    while let Some(next) = iter.next_if(|b| b.role == Tool) {
                        if tools.len() < 6 {
                            tools.push(&next.text)
                        } else {
                            hidden += 1
                        }
                    }
                    let mut run = tools.join("; ");
                    if hidden > 0 {
                        run.push_str(&format!("; +{hidden} more"))
                    }
                    out.push(format!("  (tools: {run})"));
                    continue;
                }
            };
            out.push(format!("{label}: {}", block.text));
        }
        out.join("\n\n")
    }

    pub fn print(self) {
        let since = if self.blocks.front().is_some_and(|b| b.role == Summary) {
            " since the latest compaction summary"
        } else {
            ""
        };
        println!(
            "Showing the last {} of {} user prompts{since}. Tool output is left out.\n",
            self.prompts, self.total
        );
        println!("{}", self.render());
        if !self.files.is_empty() {
            let mut files: Vec<_> = self.files.into_iter().collect();
            files.sort_by_key(|(_, n)| *n);
            let earlier = files.len().saturating_sub(15);
            println!("\nFiles edited during the session, most recent last:");
            if earlier > 0 {
                println!("(+{earlier} edited earlier)")
            }
            for (name, _) in files.into_iter().skip(earlier) {
                println!("- {name}")
            }
        }
    }
}
