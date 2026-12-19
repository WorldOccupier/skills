//! The only accessible resources are exact, unguessable comparison URLs.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use std::{
    collections::HashMap,
    fs::File,
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};

type Pages = Arc<Mutex<HashMap<String, PathBuf>>>;

#[derive(Default)]
pub struct Server {
    authority: Option<String>,
    pages: Pages,
}

impl Server {
    fn listen(&self) -> io::Result<String> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let host = listener.local_addr()?.to_string();
        // A bounded number of workers lets a browser preconnect without blocking other tabs.
        let listener = Arc::new(listener);
        for _ in 0..4 {
            let listener = listener.clone();
            let host = host.clone();
            let pages = self.pages.clone();
            thread::spawn(move || {
                for stream in listener.incoming().flatten() {
                    let _ = handle(stream, &host, &pages);
                }
            });
        }
        Ok(host)
    }

    pub fn publish(&mut self, page: PathBuf) -> Option<String> {
        if self.authority.is_none() {
            self.authority = self.listen().ok();
        }
        let host = self.authority.as_ref()?;
        let mut key = [0u8; 24];
        getrandom::fill(&mut key).ok()?;
        let path = format!("/view/{}", URL_SAFE_NO_PAD.encode(key));
        self.pages.lock().ok()?.insert(path.clone(), page);
        Some(format!("http://{host}{path}"))
    }
}

fn handle(mut stream: TcpStream, host: &str, pages: &Pages) -> io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    stream.set_write_timeout(Some(Duration::from_secs(15)))?;
    let mut buf = [0; 16384];
    let mut used = 0;
    while used < buf.len() {
        let count = stream.read(&mut buf[used..])?;
        if count == 0 {
            return Ok(());
        }
        used += count;
        if buf[..used].windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }
    reply(&buf[..used], host, pages, &mut stream)
}

fn reply(input: &[u8], host: &str, pages: &Pages, out: &mut impl Write) -> io::Result<()> {
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut req = httparse::Request::new(&mut headers);
    let valid = matches!(req.parse(input), Ok(httparse::Status::Complete(_)))
        && matches!(req.method, Some("GET" | "HEAD"))
        && req
            .headers
            .iter()
            .filter(|h| h.name.eq_ignore_ascii_case("host"))
            .map(|h| h.value)
            .eq([host.as_bytes()]);
    let page = if valid {
        pages
            .lock()
            .unwrap()
            .get(req.path.unwrap_or_default())
            .cloned()
    } else {
        None
    };
    let Some(mut file) = page.and_then(|p| File::open(p).ok()) else {
        return out.write_all(
            b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
    };
    write!(
        out,
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'; img-src data:; media-src data:; style-src 'unsafe-inline'; script-src 'unsafe-inline'; frame-ancestors 'none'\r\n\r\n",
        file.metadata()?.len()
    )?;
    if req.method == Some("GET") {
        io::copy(&mut file, out)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_registered_pages() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(b"comparison").unwrap();
        let pages = Pages::default();
        pages
            .lock()
            .unwrap()
            .insert("/view/test".into(), file.path().into());
        let request = |method: &str, path: &str, host: &str| {
            let mut out = Vec::new();
            reply(
                format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes(),
                "127.0.0.1:8888",
                &pages,
                &mut out,
            )
            .unwrap();
            String::from_utf8(out).unwrap()
        };
        let local = "127.0.0.1:8888";
        assert!(request("GET", "/view/test", local).ends_with("\r\n\r\ncomparison"));
        assert!(request("HEAD", "/view/test", local).ends_with("\r\n\r\n"));
        for response in [
            request("GET", "/", local),
            request("GET", "/view/test", "other"),
            request("POST", "/view/test", local),
            request("GET", "/view/test/../index.html", local),
        ] {
            assert!(response.starts_with("HTTP/1.1 404"));
        }
    }
}
