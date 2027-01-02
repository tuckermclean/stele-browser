//! F06-AC-1..3. Real loopback TLS, with separate observations of process
//! launches, completed handshakes and requests (including any replays).
mod support;

use std::env;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::Command;
use std::time::{Duration, Instant};

use stele::fetch::{http1::Http1Client, Fetch, FetchError, Method, Request, Url};

// Setup generates certs with the system openssl. Only the client
// test sees the shim. Restore PATH before exec so the shim can't call itself.
const WRAPPER: &str = r#"#!/bin/sh
export PATH="$ORIGINAL_PATH"
IFS="$(printf '\t')"
printf '%s\n' "$*" >> launches
if test -f reject; then
    read -r flag < reject
    for arg do
        if test "$arg" = "$flag"; then
            echo "s_client: Unknown option: $flag" >&2
            exit 1
        fi
    done
fi
exec "$REAL_OPENSSL" "$@"
"#;

// Each listener can accept a new connection even if a buggy client has
// retained the old one. Reply files are indexed by *request*, so an extra
// retry consumes a real response and is observable even on the same socket.
const SERVER: &str = r#"
import itertools, os, shutil, socketserver, ssl, subprocess, sys, threading, time
from pathlib import Path

# Run the support helper under the same deadline, before changing PATH.
subprocess.run(sys.argv[1:], check=True, env=dict(os.environ, F06_SETUP='1'))
os.environ['REAL_OPENSSL'] = os.path.abspath(shutil.which('openssl'))
os.rename('shim', 'openssl')
ctx = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
ctx.load_cert_chain('leaf.pem', 'leaf.key')
requests = itertools.count(1)
connections = itertools.count(1)

class Handler(socketserver.BaseRequestHandler):
    def handle(self):
        sock = self.request
        sock.settimeout(6)
        tls = self.server.tls
        if tls:
            try:
                sock = ctx.wrap_socket(sock, server_side=True)
            except OSError:  # client rejected the chain or identity
                return
        ident = next(connections)
        if tls:
            Path(f'handshake{ident}').touch()
        try:
            with sock.makefile('rb') as stream:
                while True:
                    line = stream.readline(8192)
                    if not line:
                        return
                    head = line
                    size = 0
                    while True:
                        line = stream.readline(8192)
                        if not line or len(head) > 65536:
                            return
                        head += line
                        if line == b'\r\n':
                            break
                        if line.lower().startswith(b'content-length:'):
                            size = int(line.split(b':', 1)[1])
                    n = next(requests)
                    Path(f'id{n}').write_text(str(ident))
                    Path(f'request{n}').write_bytes(head + stream.read(size))
                    reply = Path(f'reply{n}')
                    if not reply.exists():
                        return
                    if Path(f'stall{n}').exists():
                        time.sleep(23)
                    sock.sendall(reply.read_bytes())
                    if Path(f'end{n}').exists() or b'connection: close' in head.lower():
                        if tls:
                            sock.settimeout(1)
                            sock.unwrap()  # send close_notify, including for EOF bodies
                        return
        except OSError:
            pass
        finally:
            sock.close()
            Path(f'closed{ident}').touch()

env = os.environ.copy()
for name in ('FIRST', 'SECOND', 'PLAIN'):
    server = socketserver.ThreadingTCPServer(('127.0.0.1', 0), Handler)
    server.daemon_threads = True
    server.tls = name != 'PLAIN'
    env[name] = str(server.server_address[1])
    threading.Thread(target=server.serve_forever, daemon=True).start()
env['ORIGINAL_PATH'] = env['PATH']
env['PATH'] = os.getcwd() + os.pathsep + env['PATH']
sys.exit(subprocess.call(sys.argv[1:], env=env))
"#;

struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn isolated(test: impl FnOnce()) {
    if let Ok(name) = env::var("F06_CASE") {
        if env::var_os("F06_SETUP").is_some() {
            let san = if name.ends_with("wrong_identity") {
                "DNS:wrong.invalid"
            } else {
                "DNS:localhost,IP:127.0.0.1"
            };
            support::tls_certs_with("fixture.invalid", san, &env::var("F06_TAG").unwrap());
        } else {
            test();
        }
        return;
    }
    let thread = std::thread::current();
    let name = thread.name().unwrap();
    let tag = format!("f06-{}-{name}", std::process::id());
    let path = env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(format!("stele-tls-{tag}"));
    fs::create_dir(&path).unwrap();
    let dir = Scratch(path);
    let ca = dir.0.join(if name.ends_with("untrusted") {
        "other-ca.pem"
    } else {
        "ca.pem"
    });
    let shim = dir.0.join("shim");
    fs::write(&shim, WRAPPER).unwrap();
    fs::set_permissions(shim, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(dir.0.join("launches"), "").unwrap();

    // Bound the entire server/client process group, including broken retries.
    let output = Command::new("timeout")
        .args(["-k", "2", "45", "python3", "-I", "-c", SERVER])
        .arg(env::current_exe().unwrap())
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env("F06_CASE", name)
        .env_remove("F06_SETUP")
        .env("F06_TAG", tag)
        .env("TMPDIR", dir.0.parent().unwrap())
        .env("STELE_CA_FILE", ca)
        .current_dir(&dir.0)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{name}: {}\n{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(dir.0.join("checked").exists(), "child ran no checks");
}

fn url(listener: &str, host: &str, path: &str) -> String {
    let scheme = if listener == "PLAIN" { "http" } else { "https" };
    format!("{scheme}://{host}:{}{path}", env::var(listener).unwrap())
}

const IP: &str = "127.0.0.1";
const DNS: &str = "localhost";
const OK: &str = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok";

fn get(path: &str) -> Request {
    Request::get(Url::new(url("FIRST", IP, path)))
}

fn reply(n: usize, wire: &str) {
    fs::write(format!("reply{n}"), wire).unwrap();
}

fn end(n: usize, wire: &str) {
    reply(n, wire);
    fs::write(format!("end{n}"), "").unwrap();
}

fn connection(n: usize) -> String {
    fs::read_to_string(format!("id{n}")).unwrap()
}

fn sent(n: usize) -> String {
    fs::read_to_string(format!("request{n}"))
        .unwrap()
        .to_ascii_lowercase()
}

fn ok(client: &mut Http1Client, req: Request) {
    let response = client.fetch(&req).unwrap();
    assert_eq!(response.status, 200);
    assert_eq!(response.body, b"ok");
}

fn count(prefix: &str) -> usize {
    fs::read_dir(".")
        .unwrap()
        .filter(|entry| {
            entry
                .as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .starts_with(prefix)
        })
        .count()
}

// F06-AC-3 applies to every launch, including a fresh retry. A separate
// capability probe also appears here and breaks the process count.
fn check(requests: usize, handshakes: usize, origins: &[(&str, &str)]) {
    assert_eq!(count("request"), requests, "wire requests");
    assert_eq!(count("handshake"), handshakes, "completed TLS handshakes");
    let log = fs::read_to_string("launches").unwrap();
    assert_eq!(
        log.lines().count(),
        origins.len(),
        "openssl launches: {log}"
    );
    for (line, &(listener, host)) in log.lines().zip(origins) {
        let args: Vec<_> = line.split('\t').collect();
        assert_eq!(args[0], "s_client");
        assert!(
            args.contains(&"-quiet") && args.contains(&"-verify_return_error"),
            "{line}"
        );
        let address = format!("{host}:{}", env::var(listener).unwrap());
        let ca = env::var("STELE_CA_FILE").unwrap();
        let verify = if host == IP {
            "-verify_ip"
        } else {
            "-verify_hostname"
        };
        for (flag, value) in [
            ("-connect", address.as_str()),
            ("-servername", host),
            ("-CAfile", ca.as_str()),
            (verify, host),
        ] {
            assert!(
                args.windows(2).any(|pair| pair == [flag, value]),
                "{flag} {value} missing in {line}"
            );
        }
    }
    fs::write("checked", "").unwrap();
}

const FIRST: (&str, &str) = ("FIRST", IP);
const LOCAL: (&str, &str) = ("FIRST", DNS);

#[test]
fn f06_ac1_page_and_four_assets() {
    isolated(|| {
        let mut client = Http1Client::new();
        for n in 1..=5 {
            reply(
                n,
                &format!("HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\n{n}"),
            );
            let response = client.fetch(&get(&format!("/{n}"))).unwrap();
            assert_eq!(response.body, n.to_string().as_bytes());
            assert!(sent(n).starts_with(&format!("get /{n} http/1.1\r\n")));
            assert!(!sent(n).contains("connection: close"));
        }
        check(5, 1, &[FIRST]);
        drop(client);
        let deadline = Instant::now() + Duration::from_secs(2);
        while count("closed") == 0 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(count("closed"), 1, "client drop left the TLS socket open");
    });
}

#[test]
fn f06_ac2_chunks_trailers_and_cookie_scope_across_redirects() {
    isolated(|| {
        reply(1, "HTTP/1.1 302 Found\r\nLocation: /sub/a\r\nSet-Cookie: id=one; Path=/sub\r\nContent-Length: 0\r\n\r\n");
        reply(2, "HTTP/1.1 200 OK\r\nSet-Cookie: id=two; Path=/sub\r\nTransfer-Encoding: chunked\r\n\r\n1\r\no\r\n1\r\nk\r\n0\r\nX-One: a\r\nX-Two: b\r\n\r\n");
        reply(3, OK);
        reply(4, OK);
        let mut client = Http1Client::new();
        ok(&mut client, get("/start"));
        ok(&mut client, get("/sub/b"));
        ok(&mut client, get("/outside"));
        assert!(sent(2).starts_with("get /sub/a "));
        assert!(sent(2).contains("\r\ncookie: id=one\r\n"));
        assert!(sent(3).contains("\r\ncookie: id=two\r\n"));
        assert!(!sent(4).contains("cookie:"));
        check(4, 1, &[FIRST]);
    });
}

#[test]
fn f06_ac2_discard_nonpersistent_responses() {
    isolated(|| {
        let mut client = Http1Client::new();
        // Keep the server willing to read again even after advertising close.
        // A client which ignores a close token will actually reuse the socket.
        reply(1, "HTTP/1.1 200 OK\r\nConnection: keep-alive\r\ncOnNeCtIoN: foo, ClOsE, bar\r\nContent-Length: 2\r\n\r\nok");
        reply(2, "HTTP/1.1 200 OK\r\nConnection: close\r\nConnection: keep-alive\r\nContent-Length: 2\r\n\r\nok");
        reply(
            3,
            "HTTP/1.0 200 OK\r\nConnection: keep-alive\r\nContent-Length: 2\r\n\r\nok",
        );
        reply(4, "HTTP/1.1 200 OK\r\nConnection: Upgrade\r\nUpgrade: other\r\nContent-Length: 2\r\n\r\nok");
        end(5, "HTTP/1.1 200 OK\r\n\r\nok");
        reply(
            6,
            "HTTP/1.1 101 Switching Protocols\r\nConnection: Upgrade\r\nUpgrade: other\r\n\r\n",
        );
        reply(7, OK);
        for _ in 1..=5 {
            ok(&mut client, get("/"));
        }
        let switched = client.fetch(&get("/upgrade")).unwrap();
        assert_eq!(switched.status, 101);
        ok(&mut client, get("/after"));
        check(7, 7, &[FIRST; 7]);
    });
}

#[test]
fn f06_ac2_origin_changes_and_plain_http_retire_idle_child() {
    isolated(|| {
        let mut client = Http1Client::new();
        let next = url("SECOND", IP, "/next");
        reply(
            1,
            &format!("HTTP/1.1 302 Found\r\nLocation: {next}\r\nSet-Cookie: local=yes; Path=/\r\nContent-Length: 0\r\n\r\n"),
        );
        for n in 2..=7 {
            reply(n, OK);
        }
        ok(&mut client, get("/"));
        assert!(sent(2).starts_with("get /next "));
        assert!(sent(2).contains("cookie: local=yes"));
        assert!(sent(2).contains(&format!("host: {IP}:{}", env::var("SECOND").unwrap())));
        ok(&mut client, get("/"));
        ok(&mut client, Request::get(Url::new(url("FIRST", DNS, "/"))));
        assert!(!sent(4).contains("cookie:"));
        for n in 5..=6 {
            ok(&mut client, Request::get(Url::new(url("PLAIN", DNS, "/"))));
            assert!(sent(n).contains("connection: close"));
        }
        ok(&mut client, Request::get(Url::new(url("FIRST", DNS, "/"))));
        assert_ne!(connection(5), connection(6));
        check(7, 5, &[FIRST, ("SECOND", IP), FIRST, LOCAL, LOCAL]);
    });
}

#[test]
fn f06_ac2_stale_reused_get_retries_once_on_fresh_tls() {
    isolated(|| {
        reply(1, OK);
        // Accept the second GET, then close without a single response byte.
        // Closing before it arrives would allow a proactive liveness check.
        end(2, "");
        reply(3, OK);
        reply(4, OK);
        let mut client = Http1Client::new();
        ok(&mut client, get("/warm"));
        ok(&mut client, get("/asset"));
        ok(&mut client, get("/next"));
        assert!(sent(2).starts_with("get /asset "));
        assert_eq!(connection(1), connection(2));
        assert_ne!(connection(2), connection(3));
        assert_eq!(sent(2), sent(3));
        assert_eq!(connection(3), connection(4));
        check(4, 2, &[FIRST; 2]);
    });
}

#[test]
fn f06_ac2_retry_budget_and_fresh_failure() {
    isolated(|| {
        reply(1, OK);
        end(2, "");
        end(3, "");
        reply(4, OK);
        let mut client = Http1Client::new();
        ok(&mut client, get("/warm"));
        assert!(client.fetch(&get("/stale")).is_err());
        assert_eq!(count("request"), 3);
        assert_eq!(connection(1), connection(2));
        assert_ne!(connection(2), connection(3));
        assert_eq!(sent(2), sent(3));
        ok(&mut client, get("/recovery"));

        end(5, "");
        reply(6, OK);
        drop(client);
        let mut fresh = Http1Client::new();
        assert!(fresh.fetch(&get("/fresh")).is_err());
        assert_eq!(count("request"), 5);
        check(5, 4, &[FIRST; 4]);
    });
}

#[test]
fn f06_ac2_partial_response_never_replayed() {
    isolated(|| {
        let mut client = Http1Client::new();
        reply(1, OK);
        ok(&mut client, get("/warm"));
        for (i, wire) in [
            "H",
            "HTTP/1.1 200 OK\r\nContent-Len",
            "HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nok",
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nok\r\n0\r\nX: incomplete\r\n",
        ].iter().enumerate() {
            let n = 2 + 2 * i;
            end(n, wire);
            reply(n + 1, OK);
            assert!(client.fetch(&get("/partial")).is_err(), "{wire:?}");
            assert_eq!(count("request"), n, "replayed after {wire:?}");
            ok(&mut client, get("/recover"));
        }
        check(9, 5, &[FIRST; 5]);
    });
}

#[test]
fn f06_ac2_ambiguous_lengths_and_broken_chunk_boundaries() {
    isolated(|| {
        let mut client = Http1Client::new();
        reply(1, OK);
        ok(&mut client, get("/warm"));
        let bad = [
            "Content-Length: 2\r\ncontent-length: 3\r\n\r\nok!",
            "Content-Length: 2\r\nContent-Length: 2\r\n\r\nok",
            "Content-Length: 2, 2\r\n\r\nok",
            "Content-Length: +2\r\n\r\nok",
            "Content-Length: -1\r\n\r\nok",
            "Content-Length: 18446744073709551616\r\n\r\nok",
            "Content-Length: 2\r\nTransfer-Encoding: chunked\r\n\r\n2\r\nok\r\n0\r\n\r\n",
            "Transfer-Encoding: notchunked\r\n\r\n2\r\nok\r\n0\r\n\r\n",
            "Transfer-Encoding: chunked, gzip\r\n\r\n2\r\nok\r\n0\r\n\r\n",
            "Transfer-Encoding: chunked\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n",
            "Transfer-Encoding: chunked\r\n\r\nZ\r\nok\r\n0\r\n\r\n",
            "Transfer-Encoding: chunked\r\n\r\n2\r\nokXX0\r\n\r\n",
            "Transfer-Encoding: chunked\r\n\r\n2\r\nok\r\n",
            "Transfer-Encoding: chunked\r\n\r\n0\r\n",
        ];
        for (i, boundary) in bad.iter().enumerate() {
            let n = 2 + 2 * i;
            end(n, &format!("HTTP/1.1 200 OK\r\n{boundary}"));
            reply(n + 1, OK);
            assert!(client.fetch(&get("/bad")).is_err(), "accepted {boundary:?}");
            assert_eq!(count("request"), n, "replayed {boundary:?}");
            ok(&mut client, get("/recover"));
        }
        check(
            1 + 2 * bad.len(),
            1 + bad.len(),
            &vec![FIRST; 1 + bad.len()],
        );
    });
}

#[test]
fn f06_ac2_post_and_custom_requests_isolated() {
    isolated(|| {
        let mut client = Http1Client::new();
        for n in 1..=7 {
            reply(n, OK);
        }
        ok(&mut client, get("/warm"));
        let mut post = get("/submit");
        post.method = Method::Post;
        post.body = b"x=1".to_vec();
        ok(&mut client, post.clone());
        assert!(sent(2).starts_with("post /submit "));
        assert!(sent(2).ends_with("\r\n\r\nx=1"));
        assert!(sent(2).contains("connection: close"));
        ok(&mut client, get("/after"));
        let mut custom = get("/custom");
        custom.headers.push(("X-Test".into(), "yes".into()));
        ok(&mut client, custom);
        assert!(sent(4).contains("x-test: yes"));
        ok(&mut client, get("/after"));
        let mut body = get("/body");
        body.body = b"payload".to_vec();
        // A bodyful GET may be refused outright. If sent it must be isolated.
        let sent_body = client.fetch(&body).is_ok();
        ok(&mut client, get("/after"));
        let n = if sent_body { 8 } else { 7 };
        end(n, "");
        reply(n + 1, OK);
        assert!(client.fetch(&post).is_err(), "replayed failed submission");
        assert!(sent(n).starts_with("post /submit "));
        assert!(sent(n).ends_with("\r\n\r\nx=1"));
        check(n, n, &vec![FIRST; n]);
    });
}

#[test]
fn f06_ac2_control_characters_rejected_before_transmission() {
    isolated(|| {
        let mut client = Http1Client::new();
        reply(1, OK);
        reply(2, OK);
        ok(&mut client, get("/warm"));
        for target in ["/a\r\nX: bad", "/x?q=a\0b", "/x\x7fy"] {
            assert!(client.fetch(&get(target)).is_err(), "{target:?}");
        }
        for (key, value) in [("X\nBad", "a"), ("X", "a\r\nb"), ("X", "a\x01b")] {
            let mut req = get("/");
            req.headers.push((key.into(), value.into()));
            assert!(client.fetch(&req).is_err(), "{key:?} {value:?}");
        }
        assert_eq!(count("request"), 1);
        ok(&mut client, get("/after"));
        check(2, 2, &[FIRST; 2]);
    });
}

#[test]
fn f06_ac2_timeout_discards_connection() {
    isolated(|| {
        reply(1, OK);
        reply(2, OK);
        fs::write("stall2", "").unwrap();
        reply(3, OK);
        let mut client = Http1Client::new();
        ok(&mut client, get("/warm"));
        let start = Instant::now();
        assert!(client.fetch(&get("/stall")).is_err());
        assert!(
            (14..21).contains(&start.elapsed().as_secs()),
            "expected 15s timeout, got {:?}",
            start.elapsed()
        );
        ok(&mut client, get("/after"));
        check(3, 2, &[FIRST; 2]);
    });
}

#[test]
fn f06_ac3_unsupported_verification_options_fail_closed() {
    isolated(|| {
        reply(1, OK);
        let mut client = Http1Client::new();
        for (flag, host) in [
            ("-verify_ip", IP),
            ("-verify_hostname", DNS),
            ("-verify_return_error", IP),
        ] {
            fs::write("reject", format!("{flag}\n")).unwrap();
            let req = Request::get(Url::new(url("FIRST", host, "/")));
            match client.fetch(&req) {
                Err(FetchError::Tls(message)) => {
                    assert!(
                        message.contains(flag),
                        "missing diagnostic for {flag}: {message}"
                    );
                }
                result => panic!("unsupported {flag}: {result:?}"),
            }
        }
        check(0, 0, &[FIRST, LOCAL, FIRST]);
    });
}

fn refused() {
    reply(1, OK);
    let mut client = Http1Client::new();
    for host in [DNS, IP] {
        let req = Request::get(Url::new(url("FIRST", host, "/")));
        let result = client.fetch(&req);
        assert!(
            matches!(result, Err(FetchError::Tls(_))),
            "{host}: {result:?}"
        );
    }
    check(0, 0, &[LOCAL, FIRST]);
}

#[test]
fn f06_ac3_wrong_identity() {
    isolated(refused);
}

#[test]
fn f06_ac3_untrusted() {
    isolated(refused);
}

// F06-AC-2: the final response can already be buffered with the interim one.
#[test]
fn f06_ac2_early_hints_then_final_response() {
    isolated(|| {
        reply(
            1,
            &format!("HTTP/1.1 103 Early Hints\r\nLink: </a>; rel=preload\r\n\r\n{OK}"),
        );
        reply(2, OK);
        let mut client = Http1Client::new();
        ok(&mut client, get("/page"));
        ok(&mut client, get("/a"));
        check(2, 1, &[FIRST]);
    });
}

#[test]
fn f06_ac2_chunk_extension_whitespace() {
    isolated(|| {
        reply(
            1,
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n2 ;\tfoo = bar\r\nok\r\n0\r\n\r\n",
        );
        reply(2, OK);
        let mut client = Http1Client::new();
        ok(&mut client, get("/chunked"));
        ok(&mut client, get("/after"));
        check(2, 1, &[FIRST]);
    });
}

// F06-AC-2: reuse the fixture's request accounting and TLS setup. Run its
// listener loop with a second write only for this case, inside isolated's
// existing timeout and scratch directory. The shim is already installed.
#[test]
fn f06_ac2_queued_idle_plaintext_requires_fresh_connection() {
    isolated(|| {
        if env::var_os("F06_DELAYED").is_none() {
            let (_, listener) = SERVER.split_once("ctx = ssl.SSLContext").unwrap();
            let script = format!(
                "{}ctx = ssl.SSLContext{}",
                SERVER.split_once("# Run the support helper").unwrap().0,
                listener
            )
            .replace(
                "sock.sendall(reply.read_bytes())",
                r#"sock.sendall(reply.read_bytes())
                    if n == 1:
                        while not Path('idle').exists():
                            time.sleep(0.01)
                        time.sleep(0.05)
                        sock.sendall(b'HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nstale')
                        Path('sent').touch()"#,
            )
            .replace("env['ORIGINAL_PATH'] = env['PATH']", "");
            let status = Command::new("python3")
                .args(["-I", "-c", &script])
                .arg(env::current_exe().unwrap())
                .arg("--exact")
                .arg(env::var("F06_CASE").unwrap())
                .args(["--nocapture", "--test-threads=1"])
                .env("F06_DELAYED", "1")
                .status()
                .unwrap();
            assert!(status.success());
            return;
        }

        reply(1, OK);
        reply(2, OK);
        let mut client = Http1Client::new();
        ok(&mut client, get("/warm"));
        fs::write("idle", "").unwrap();
        let deadline = Instant::now() + Duration::from_secs(2);
        while !std::path::Path::new("sent").exists() {
            assert!(Instant::now() < deadline, "missing second TLS record");
            std::thread::sleep(Duration::from_millis(10));
        }
        // Allow s_client to decrypt the record and queue it on stdout.
        std::thread::sleep(Duration::from_millis(150));
        ok(&mut client, get("/asset"));
        assert!(sent(2).starts_with("get /asset "));
        assert_ne!(connection(1), connection(2));
        check(2, 2, &[FIRST; 2]);
    });
}

#[test]
fn f06_ac2_tab_in_reason_phrase_allows_reuse() {
    isolated(|| {
        reply(1, "HTTP/1.1 200 All\tGood\r\nContent-Length: 2\r\n\r\nok");
        reply(2, OK);
        let mut client = Http1Client::new();
        ok(&mut client, get("/page"));
        ok(&mut client, get("/after"));
        assert_eq!(connection(1), connection(2));
        check(2, 1, &[FIRST]);
    });
}

#[test]
fn f06_ac2_get_form_retires_idle_connection_and_never_replays() {
    use lodestone::Submission;
    use stele::lodestone_host::submit;

    isolated(|| {
        let mut client = Http1Client::new();
        for (n, encoded, target) in [(1, "q=word+pair", "/find?q=word+pair"), (3, "", "/find")] {
            reply(n, OK);
            end(n + 1, "");
            reply(n + 2, OK); // A replay would succeed. Check counts before warming again.
            let warm = get("/warm");
            let form = submit(
                warm.url.as_str(),
                Submission {
                    post: false,
                    action: "/find?old=1".into(),
                    encoded: encoded.as_bytes().to_vec(),
                },
            )
            .unwrap();
            ok(&mut client, warm);
            assert!(!sent(n).contains("connection: close"));
            let result = client.fetch(&form);
            check(n + 1, n + 1, &vec![FIRST; n + 1]);
            assert!(result.is_err(), "zero-byte reply for {target} must fail");
            let request = sent(n + 1);
            assert!(request.starts_with(&format!("get {target} http/1.1\r\n")));
            assert!(request.contains(&format!("\r\nhost: {IP}:{}\r\n", env::var("FIRST").unwrap())));
            assert!(request.contains("\r\nconnection: close\r\n"));
            assert_ne!(connection(n), connection(n + 1));

            // Observe retirement while the client is still alive.
            let closed = PathBuf::from(format!("closed{}", connection(n)));
            let deadline = Instant::now() + Duration::from_secs(2);
            while !closed.exists() && Instant::now() < deadline {
                std::thread::sleep(Duration::from_millis(10));
            }
            assert!(closed.exists(), "GET form left the warm connection idle");
        }
    });
}

#[test]
fn f06_ac2_get_form_stays_isolated_across_http_to_https_redirects() {
    use lodestone::Submission;
    use stele::lodestone_host::submit;

    isolated(|| {
        let form = submit(
            &url("PLAIN", IP, "/form"),
            Submission {
                post: false,
                action: "/find".into(),
                encoded: b"q=word+pair".to_vec(),
            },
        )
        .unwrap();
        for (n, path) in [(1, "/first"), (2, "/next")] {
            let next = url("FIRST", IP, path);
            reply(
                n,
                &format!("HTTP/1.1 307 Temporary Redirect\r\nLocation: {next}\r\nContent-Length: 0\r\n\r\n"),
            );
        }
        end(3, "");
        reply(4, OK); // A replay of the last hop would succeed.

        let mut client = Http1Client::new();
        let result = client.fetch(&form);
        check(3, 2, &[FIRST, FIRST]);
        assert!(result.is_err(), "zero-byte reply must fail without replay");
        for (n, listener, target) in [
            (1, "PLAIN", "/find?q=word+pair"),
            (2, "FIRST", "/first"),
            (3, "FIRST", "/next"),
        ] {
            let request = sent(n);
            assert!(request.starts_with(&format!("get {target} http/1.1\r\n")));
            assert!(request.contains(&format!("\r\nhost: {IP}:{}\r\n", env::var(listener).unwrap())));
            assert!(request.contains("\r\nconnection: close\r\n"), "hop {n}");
        }
        assert_ne!(connection(2), connection(3));
    });
}

#[test]
fn f06_ac2_dom_get_submission_never_replays_on_empty_reply() {
    isolated(|| {
        let dom = stele::dom::parser::parse(
            r#"<form method="get" action="/find"><input name="q" value="word"></form>"#,
        );
        let form = (0..dom.len())
            .find(|&id| dom.node(id).element().is_some_and(|el| el.name.as_str() == "form"))
            .unwrap();
        let warm = get("/warm");
        let submit = stele::form::serialize_submit(&dom, form, &warm.url, None);
        reply(1, OK);
        end(2, "");
        reply(3, OK); // A replay would succeed.

        let mut client = Http1Client::new();
        ok(&mut client, warm);
        let result = client.fetch(&submit);
        check(2, 2, &[FIRST; 2]);
        assert!(sent(2).starts_with("get /find?q=word http/1.1\r\n"));
        assert!(result.is_err());
    });
}
