//! H06: a loopback-only HTTP server with a fixed route table that counts
//! requests per path (G01's folder). Binds `127.0.0.1:0`; never touches the
//! external network. Counts requests, not connections (one response per
//! connection, `Connection: close`, so keep-alive cannot hide a request).

#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::thread;

/// One route: the status line code, the Content-Type and the body.
#[derive(Clone)]
pub struct Route {
    pub status: u16,
    pub content_type: &'static str,
    pub body: Vec<u8>,
}

impl Route {
    pub fn ok(content_type: &'static str, body: impl Into<Vec<u8>>) -> Self {
        Route { status: 200, content_type, body: body.into() }
    }
}

pub struct CountingServer {
    pub addr: SocketAddr,
    counts: Arc<Mutex<HashMap<String, usize>>>,
}

impl CountingServer {
    /// Start serving `routes` (path -> route). A path not in the table is a 404
    /// (and is counted).
    pub fn start(routes: Vec<(&str, Route)>) -> Self {
        let table: Arc<HashMap<String, Route>> =
            Arc::new(routes.into_iter().map(|(p, r)| (p.to_string(), r)).collect());
        let counts: Arc<Mutex<HashMap<String, usize>>> = Arc::new(Mutex::new(HashMap::new()));
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind counting server");
        let addr = listener.local_addr().expect("local_addr");
        let c = counts.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let table = table.clone();
                let counts = c.clone();
                thread::spawn(move || {
                    let _ = handle(stream, &table, &counts);
                });
            }
        });
        CountingServer { addr, counts }
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://{}{}", self.addr, path)
    }

    /// Requests received so far for `path` (query string excluded).
    pub fn count(&self, path: &str) -> usize {
        *self.counts.lock().unwrap().get(path).unwrap_or(&0)
    }

    /// Requests received so far, all paths.
    pub fn total(&self) -> usize {
        self.counts.lock().unwrap().values().sum()
    }
}

fn handle(
    mut stream: TcpStream,
    table: &HashMap<String, Route>,
    counts: &Mutex<HashMap<String, usize>>,
) -> std::io::Result<()> {
    stream.set_read_timeout(Some(std::time::Duration::from_secs(5)))?;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 1024];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            return Ok(());
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let head = String::from_utf8_lossy(&buf).into_owned();
    let target = head.split_whitespace().nth(1).unwrap_or("/");
    let path = target.split('?').next().unwrap_or("/").to_string();
    *counts.lock().unwrap().entry(path.clone()).or_insert(0) += 1;
    let (status, ctype, body) = match table.get(&path) {
        Some(r) => (r.status, r.content_type, r.body.clone()),
        None => (404, "text/plain", b"not found".to_vec()),
    };
    let reason = if status == 200 { "OK" } else { "Error" };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(&body)?;
    stream.flush()
}
