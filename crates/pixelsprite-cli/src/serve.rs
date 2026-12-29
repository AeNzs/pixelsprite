use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{bail, Context, Result};

use crate::dynamic_gallery::{render_dynamic_gallery_html, scan_assets_json};

fn content_type_for(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("html" | "htm") => "text/html; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "application/javascript; charset=utf-8",
        Some("svg") => "image/svg+xml",
        _ => "application/octet-stream",
    }
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(10 + (b - b'a')),
        b'A'..=b'F' => Some(10 + (b - b'A')),
        _ => None,
    }
}

fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            let decoded = (hi << 4) | lo;
            if decoded == 0 {
                return None;
            }
            out.push(decoded);
            i += 3;
        } else {
            if bytes[i] == 0 {
                return None;
            }
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn sanitize_rel_path(raw_target: &str) -> Option<PathBuf> {
    let without_query = raw_target.split('?').next().unwrap_or(raw_target);
    let without_frag = without_query.split('#').next().unwrap_or(without_query);
    let decoded = percent_decode(without_frag)?;
    if decoded.contains('\\') || decoded.contains(':') {
        return None;
    }
    let trimmed = decoded.trim_start_matches('/');
    let rel = if trimmed.is_empty() {
        "index.html"
    } else {
        trimmed
    };

    let mut clean = PathBuf::new();
    for comp in Path::new(rel).components() {
        match comp {
            Component::Normal(seg) => clean.push(seg),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if clean.as_os_str().is_empty() {
        clean.push("index.html");
    }
    Some(clean)
}

fn write_http_response(
    stream: &mut TcpStream,
    status: &str,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let header = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

fn handle_client(mut stream: TcpStream, root: &Path) -> std::io::Result<()> {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));

    let mut buf = [0u8; 4096];
    let n = match stream.read(&mut buf) {
        Ok(0) => return Ok(()),
        Ok(n) => n,
        Err(err)
            if matches!(
                err.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
            ) =>
        {
            return Ok(());
        }
        Err(err) => return Err(err),
    };

    let req = String::from_utf8_lossy(&buf[..n]);
    let first_line = req.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("");
    let target = parts.next().unwrap_or("/");

    if method != "GET" && method != "HEAD" {
        return write_http_response(
            &mut stream,
            "405 Method Not Allowed",
            "text/plain; charset=utf-8",
            b"Method Not Allowed",
        );
    }

    let raw_path = target.split('?').next().unwrap_or(target);
    let raw_path = raw_path.split('#').next().unwrap_or(raw_path);
    if raw_path == "/api/assets" {
        let json = serde_json::to_vec(&scan_assets_json(root))
            .unwrap_or_else(|_| b"{\"assets\":[]}".to_vec());
        let body = if method == "HEAD" { &[][..] } else { &json };
        return write_http_response(
            &mut stream,
            "200 OK",
            "application/json; charset=utf-8",
            body,
        );
    }
    if raw_path == "/bestiarium" {
        let html = render_dynamic_gallery_html().as_bytes();
        let body = if method == "HEAD" { &[][..] } else { html };
        return write_http_response(&mut stream, "200 OK", "text/html; charset=utf-8", body);
    }

    let Some(rel) = sanitize_rel_path(target) else {
        return write_http_response(
            &mut stream,
            "403 Forbidden",
            "text/plain; charset=utf-8",
            b"Forbidden",
        );
    };

    let mut candidate = root.join(&rel);
    if candidate.is_dir() {
        candidate = candidate.join("index.html");
    }

    if raw_path == "/" && !candidate.is_file() {
        let html = render_dynamic_gallery_html().as_bytes();
        let body = if method == "HEAD" { &[][..] } else { html };
        return write_http_response(&mut stream, "200 OK", "text/html; charset=utf-8", body);
    }

    let Ok(canonical) = fs::canonicalize(&candidate) else {
        return write_http_response(
            &mut stream,
            "404 Not Found",
            "text/plain; charset=utf-8",
            b"Not Found",
        );
    };
    if !canonical.starts_with(root) {
        return write_http_response(
            &mut stream,
            "403 Forbidden",
            "text/plain; charset=utf-8",
            b"Forbidden",
        );
    }

    let Ok(bytes) = fs::read(&canonical) else {
        return write_http_response(
            &mut stream,
            "404 Not Found",
            "text/plain; charset=utf-8",
            b"Not Found",
        );
    };

    let body = if method == "HEAD" { &[][..] } else { &bytes };
    write_http_response(&mut stream, "200 OK", content_type_for(&canonical), body)
}

pub(crate) fn run_serve(dir: &Path, port: u16) -> Result<()> {
    if !dir.is_dir() {
        bail!("directory '{}' does not exist", dir.display());
    }
    let root = Arc::new(
        fs::canonicalize(dir)
            .with_context(|| format!("failed to canonicalize '{}'", dir.display()))?,
    );
    let addr = format!("127.0.0.1:{port}");
    let listener =
        TcpListener::bind(&addr).with_context(|| format!("failed to bind http://{addr}"))?;
    println!("serving {} at http://{addr}/", root.display());

    for stream_res in listener.incoming() {
        match stream_res {
            Ok(stream) => {
                let root_ref = Arc::clone(&root);
                std::thread::spawn(move || {
                    if let Err(err) = handle_client(stream, &root_ref) {
                        eprintln!("http error: {err}");
                    }
                });
            }
            Err(err) => {
                eprintln!("accept error: {err}");
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn http_get(addr: std::net::SocketAddr, path: &str) -> String {
        let mut s = TcpStream::connect(addr).expect("connect");
        write!(s, "GET {path} HTTP/1.1\r\nHost: localhost\r\n\r\n").expect("write req");
        s.flush().expect("flush");
        let mut out = String::new();
        s.read_to_string(&mut out).expect("read resp");
        out
    }

    #[test]
    fn percent_decode_and_sanitize_reject_traversal_and_nul() {
        assert_eq!(
            percent_decode("/my%20file.html").as_deref(),
            Some("/my file.html")
        );
        assert_eq!(percent_decode("/bad%00name"), None);
        assert_eq!(percent_decode("/bad%ZZ"), None);
        assert_eq!(percent_decode("/trunc%2"), None);

        assert_eq!(sanitize_rel_path("/"), Some(PathBuf::from("index.html")));
        assert_eq!(
            sanitize_rel_path("/my%20dir/preview.html?v=1"),
            Some(PathBuf::from("my dir").join("preview.html"))
        );
        assert_eq!(sanitize_rel_path("/../secret"), None);
        assert_eq!(sanitize_rel_path("/%2e%2e/secret"), None);
        assert_eq!(sanitize_rel_path("/a\\..\\b"), None);
        assert_eq!(sanitize_rel_path("/C:/windows/win.ini"), None);
    }

    #[test]
    fn server_handles_ok_404_403_and_does_not_block_on_idle_client() {
        let dir =
            std::env::temp_dir().join(format!("pixelsprite_serve_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        fs::write(dir.join("index.html"), "<h1>ok</h1>").expect("write");
        let root = Arc::new(fs::canonicalize(&dir).expect("canon"));

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let root_srv = Arc::clone(&root);
        std::thread::spawn(move || {
            for stream in listener.incoming().take(4).flatten() {
                let r = Arc::clone(&root_srv);
                std::thread::spawn(move || {
                    let _ = handle_client(stream, &r);
                });
            }
        });

        // Open an idle socket that sends nothing; server must still respond to other clients immediately.
        let _idle = TcpStream::connect(addr).expect("idle connect");

        let ok_resp = http_get(addr, "/");
        assert!(ok_resp.starts_with("HTTP/1.1 200 OK"), "{ok_resp}");
        assert!(ok_resp.contains("<h1>ok</h1>"));

        let missing = http_get(addr, "/missing.png");
        assert!(missing.starts_with("HTTP/1.1 404 Not Found"), "{missing}");

        let bad = http_get(addr, "/%2e%2e/secret");
        assert!(bad.starts_with("HTTP/1.1 403 Forbidden"), "{bad}");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn api_assets_discovers_subfolders_and_reflects_new_assets_live() {
        let dir = std::env::temp_dir().join(format!(
            "pixelsprite_api_assets_test_{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);

        let foo_dir = dir.join("group_a").join("foo");
        fs::create_dir_all(&foo_dir).expect("mkdir foo");
        fs::write(
            foo_dir.join("metadata.json"),
            r#"{"asset_id":"foo","sprite_size":{"w":64,"h":64},"atlas_pages":[{"page":0,"w":64,"h":64,"png":"atlas.png","webp":"atlas.webp"}],"palette":{"actual_colors":12},"directions":[],"animations":[],"frames":[]}"#,
        )
        .expect("write foo meta");
        fs::write(
            foo_dir.join("config.json"),
            r#"{"spec":{"archetype":"flying"}}"#,
        )
        .expect("write foo cfg");
        fs::write(
            foo_dir.join("validation.json"),
            r#"{"ok":true,"palette_colors":12,"png_bytes":1000,"webp_bytes":2000,"clipped_frames":0,"disconnected_frames":0,"framing_warning":null,"connectivity_warning":null}"#,
        )
        .expect("write foo val");

        // Dot-prefixed temp directories must be ignored.
        let tmp_dir = dir.join(".tmp_hidden");
        fs::create_dir_all(&tmp_dir).expect("mkdir tmp");
        fs::write(tmp_dir.join("metadata.json"), r#"{"asset_id":"hidden"}"#)
            .expect("write hidden meta");

        let root = Arc::new(fs::canonicalize(&dir).expect("canon"));
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let root_srv = Arc::clone(&root);
        std::thread::spawn(move || {
            for stream in listener.incoming().take(4).flatten() {
                let r = Arc::clone(&root_srv);
                std::thread::spawn(move || {
                    let _ = handle_client(stream, &r);
                });
            }
        });

        let root_fallback = http_get(addr, "/");
        assert!(
            root_fallback.starts_with("HTTP/1.1 200 OK"),
            "{root_fallback}"
        );
        assert!(root_fallback.contains("Bestiarium"));

        let bestiarium = http_get(addr, "/bestiarium");
        assert!(bestiarium.starts_with("HTTP/1.1 200 OK"), "{bestiarium}");
        assert!(bestiarium.contains("/api/assets"));

        let resp1 = http_get(addr, "/api/assets");
        assert!(resp1.starts_with("HTTP/1.1 200 OK"), "{resp1}");
        assert!(resp1.contains(r#""id":"foo""#), "{resp1}");
        assert!(resp1.contains(r#""group":"group_a""#), "{resp1}");
        assert!(resp1.contains(r#""archetype":"flying""#), "{resp1}");
        assert!(!resp1.contains("hidden"), "{resp1}");

        // Add a brand-new asset after startup without restarting server or editing HTML.
        let bar_dir = dir.join("group_b").join("bar");
        fs::create_dir_all(&bar_dir).expect("mkdir bar");
        fs::write(
            bar_dir.join("metadata.json"),
            r#"{"asset_id":"bar","sprite_size":{"w":64,"h":64},"atlas_pages":[],"directions":[],"animations":[],"frames":[]}"#,
        )
        .expect("write bar meta");

        let resp2 = http_get(addr, "/api/assets");
        assert!(resp2.starts_with("HTTP/1.1 200 OK"), "{resp2}");
        assert!(resp2.contains(r#""id":"foo""#), "{resp2}");
        assert!(resp2.contains(r#""id":"bar""#), "{resp2}");
        assert!(resp2.contains(r#""group":"group_b""#), "{resp2}");

        let _ = fs::remove_dir_all(&dir);
    }
}
