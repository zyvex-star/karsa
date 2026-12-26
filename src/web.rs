//! `karsa run`: antarmuka web lokal di atas mesin `App` yang sama dengan TUI.
use crate::{
    app::{App, AppEvent, EntryKind},
    bubble, commands,
    config::Config,
    mention,
    sessions::Session,
    update,
};
use anyhow::{Context, Result};
use ratatui::{
    crossterm::event::{KeyCode, KeyEvent, KeyModifiers},
    style::Color,
};
use serde_json::{json, Value};
use std::{
    collections::hash_map::DefaultHasher,
    hash::{BuildHasher, Hash, Hasher},
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    sync::{mpsc, oneshot},
};

const PAGE: &str = include_str!("web/index.html");
const LOGO: &[u8] = include_bytes!("web/logo.webp");
const MAX_BODY: usize = 30 * 1024 * 1024;
const MAX_IMAGE: usize = 7 * 1024 * 1024;

struct Request {
    method: String,
    path: String,
    body: Value,
    reply: oneshot::Sender<Value>,
}

/// Token acak per sesi. Server ini bisa menjalankan shell, jadi wajib dikunci.
fn new_token() -> String {
    let mut bytes = [0u8; 16];
    let filled = std::fs::File::open("/dev/urandom")
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut bytes))
        .is_ok();
    if !filled {
        // Windows: kunci RandomState berasal dari sumber acak sistem operasi.
        for chunk in bytes.chunks_mut(8) {
            let h = std::collections::hash_map::RandomState::new().hash_one(std::time::SystemTime::now());
            chunk.copy_from_slice(&h.to_le_bytes());
        }
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hex(color: Color) -> String {
    match color {
        Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
        _ => "#888888".into(),
    }
}

/// Gambar harus berupa data URL base64 dengan jenis yang didukung model.
pub fn valid_image(url: &str) -> bool {
    let Some((head, data)) = url.split_once(";base64,") else {
        return false;
    };
    matches!(
        head,
        "data:image/png" | "data:image/jpeg" | "data:image/webp" | "data:image/gif"
    ) && !data.is_empty()
        && data.len() <= MAX_IMAGE
        && data
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'='))
}

fn press(app: &mut App, code: KeyCode, mods: KeyModifiers) {
    app.on_event(AppEvent::Key(KeyEvent::new(code, mods)));
}

fn snapshot(app: &App) -> Value {
    let t = app.theme();
    let skip = app.entries.len().saturating_sub(200);
    let entries: Vec<Value> = app
        .entries
        .iter()
        .skip(skip)
        .map(|e| {
            let kind = match e.kind {
                EntryKind::User => "user",
                EntryKind::Assistant => "assistant",
                EntryKind::System => "system",
                EntryKind::Tool => "tool",
                EntryKind::Error => "error",
            };
            json!({"kind": kind, "title": e.title, "text": e.text})
        })
        .collect();
    let look = app.look();
    let picker = app.picker.as_ref().map(|p| {
        let items: Vec<Value> = p
            .items
            .iter()
            .map(|i| json!({"label": i.label, "detail": i.detail, "value": i.value, "group": i.group}))
            .collect();
        json!({"title": p.title, "items": items})
    });
    json!({
        "entries": entries,
        "busy": app.busy,
        "seconds": app.busy_since.map(|s| s.elapsed().as_secs()),
        "plan": app.plan,
        "provider": app.provider_name(),
        "model": app.cfg.model,
        "picker": picker,
        "permission": app.permission.as_ref().map(|p| json!({"name": p.name, "summary": p.summary})),
        "keyFor": app.key_input.as_ref().map(|k| k.preset.name),
        "theme": {"accent": hex(t.accent), "second": hex(t.second), "bg": hex(t.bg), "panel": hex(t.panel), "text": hex(t.text_color())},
        "bubble": {"edge": bubble::EDGES[look.template / bubble::STYLES.len()].name, "style": bubble::STYLES[look.template % bubble::STYLES.len()], "user": look.user, "ai": look.ai},
    })
}

fn submit(app: &mut App, body: &Value) -> Value {
    let text = body["text"].as_str().unwrap_or("").trim().to_string();
    let images: Vec<String> = body["images"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    if app.picker.is_some() || app.permission.is_some() || app.key_input.is_some() {
        return json!({"error": "selesaikan dialog yang terbuka dulu"});
    }
    if images.len() > 4 || !images.iter().all(|i| valid_image(i)) {
        return json!({"error": "foto harus PNG/JPEG/WebP/GIF, maksimal 4"});
    }
    if !images.is_empty() && (app.busy || text.starts_with('/') || text.starts_with('!')) {
        return json!({"error": "foto hanya bisa dikirim bersama pesan chat saat agent tidak sibuk"});
    }
    if text.is_empty() && images.is_empty() {
        return json!({"ok": true});
    }
    app.pending_images = images;
    app.input = if text.is_empty() {
        "Jelaskan foto ini.".into()
    } else {
        text
    };
    app.cursor = app.input.chars().count();
    app.mention = None;
    press(app, KeyCode::Enter, KeyModifiers::NONE);
    app.pending_images.clear();
    json!({"ok": true})
}

fn handle(app: &mut App, method: &str, path: &str, body: &Value) -> Value {
    match (method, path) {
        ("GET", "/api/state") => snapshot(app),
        ("GET", "/api/meta") => {
            let cmds: Vec<Value> = commands::CMDS
                .iter()
                .map(|c| json!({"name": c.name, "desc": c.desc, "needsArgs": commands::needs_args(c.name)}))
                .collect();
            let skills: Vec<&str> = app.skills.iter().map(|s| s.name.as_str()).collect();
            json!({"commands": cmds, "skills": skills, "files": mention::scan_files(&app.cwd), "cwd": app.cwd.display().to_string()})
        }
        ("POST", "/api/send") => submit(app, body),
        ("POST", "/api/pick") => {
            let value = body["value"].as_str().unwrap_or("");
            let index = app.picker.as_mut().and_then(|p| {
                p.filter.clear();
                p.items.iter().position(|i| i.value == value)
            });
            if let (Some(index), Some(p)) = (index, app.picker.as_mut()) {
                p.selected = index;
                press(app, KeyCode::Enter, KeyModifiers::NONE);
            }
            json!({"ok": index.is_some()})
        }
        ("POST", "/api/permission") => {
            let answer = match body["answer"].as_str() {
                Some("yes") => 'y',
                Some("always") => 'a',
                _ => 'n',
            };
            if app.permission.is_some() {
                press(app, KeyCode::Char(answer), KeyModifiers::NONE);
            }
            json!({"ok": true})
        }
        ("POST", "/api/key") => {
            let value = body["value"].as_str().unwrap_or("").trim().to_string();
            if let Some(k) = app.key_input.as_mut() {
                k.value = value;
                press(app, KeyCode::Enter, KeyModifiers::NONE);
            }
            json!({"ok": true})
        }
        ("POST", "/api/close") => {
            if app.picker.is_some() || app.key_input.is_some() {
                press(app, KeyCode::Esc, KeyModifiers::NONE);
            }
            json!({"ok": true})
        }
        ("POST", "/api/stop") => {
            // Ctrl+C saat diam berarti keluar, jadi hanya dikirim bila sedang sibuk.
            if app.busy || app.permission.is_some() {
                press(app, KeyCode::Char('c'), KeyModifiers::CONTROL);
            }
            json!({"ok": true})
        }
        _ => json!({"error": "tidak ditemukan"}),
    }
}

async fn respond(mut s: TcpStream, status: &str, kind: &str, body: &[u8]) {
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n\
         Content-Security-Policy: default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self'; frame-ancestors 'none'\r\n\r\n",
        body.len()
    );
    let _ = s.write_all(head.as_bytes()).await;
    let _ = s.write_all(body).await;
    let _ = s.shutdown().await;
}

async fn serve(mut s: TcpStream, port: u16, token: String, tx: mpsc::UnboundedSender<Request>) -> Option<()> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    let head_end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i + 4;
        }
        let n = s.read(&mut chunk).await.ok()?;
        if n == 0 || buf.len() > 16 * 1024 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let mut lines = head.lines();
    let mut first = lines.next()?.split_whitespace();
    let (method, path) = (first.next()?.to_string(), first.next()?.to_string());
    let header = |name: &str| {
        head.lines()
            .filter_map(|l| l.split_once(':'))
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.trim().to_string())
    };
    // Cek Host mencegah situs lain menjangkau server ini lewat DNS rebinding.
    let host = header("host").unwrap_or_default();
    if host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}") {
        respond(s, "403 Forbidden", "text/plain", b"host ditolak").await;
        return None;
    }
    if method == "GET" && path == "/" {
        respond(s, "200 OK", "text/html; charset=utf-8", PAGE.as_bytes()).await;
        return Some(());
    }
    if method == "GET" && path == "/logo.webp" {
        respond(s, "200 OK", "image/webp", LOGO).await;
        return Some(());
    }
    if header("x-karsa-token").as_deref() != Some(token.as_str()) {
        respond(s, "401 Unauthorized", "text/plain", b"token salah").await;
        return None;
    }
    let length: usize = header("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    if length > MAX_BODY {
        respond(s, "413 Payload Too Large", "text/plain", b"terlalu besar").await;
        return None;
    }
    let mut body = buf[head_end..].to_vec();
    while body.len() < length {
        let n = s.read(&mut chunk).await.ok()?;
        if n == 0 {
            return None;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    let (reply, answer) = oneshot::channel();
    let body = serde_json::from_slice(&body).unwrap_or(Value::Null);
    tx.send(Request {
        method,
        path,
        body,
        reply,
    })
    .ok()?;
    let out = answer.await.ok()?.to_string();
    respond(s, "200 OK", "application/json", out.as_bytes()).await;
    Some(())
}

fn banner(url: &str) {
    let (gold, cyan, dim, off) = ("\x1b[38;5;214m", "\x1b[38;5;80m", "\x1b[2m", "\x1b[0m");
    println!();
    for line in [
        r" _  __   _   ___  ___   _   ",
        r"| |/ /  /_\ | _ \/ __| /_\  ",
        r"| ' <  / _ \|   /\__ \/ _ \ ",
        r"|_|\_\/_/ \_\_|_\|___/_/ \_\",
    ] {
        println!("  {gold}{line}{off}");
        std::thread::sleep(Duration::from_millis(80));
    }
    println!("  {cyan}✦ Karsa Web {}{off}\n", env!("CARGO_PKG_VERSION"));
    println!("  Salin link ini ke Chrome:\n\n  {cyan}{url}{off}\n");
    println!("  {dim}Jangan bagikan link ini: siapa pun yang memegangnya bisa mengendalikan Karsa.");
    println!("  Ctrl+C untuk berhenti.{off}");
}

pub async fn run(cfg: Config, resume: Option<Session>, port: u16) -> Result<Option<update::UpdateRequest>> {
    let listener = match TcpListener::bind(("127.0.0.1", port)).await {
        Ok(l) => l,
        Err(_) => TcpListener::bind(("127.0.0.1", 0))
            .await
            .context("tidak bisa membuka port lokal")?,
    };
    let port = listener.local_addr()?.port();
    let token = new_token();
    let cwd = std::env::current_dir()?;
    let (tx, mut events) = mpsc::unbounded_channel::<AppEvent>();
    let (agent, err) = match crate::agent::AgentHandle::spawn(&cwd, tx.clone()) {
        Ok(a) => (Some(a), None),
        Err(e) => (None, Some(format!("agent gagal dimulai: {e}"))),
    };
    let resumed = resume.is_some();
    let mut app = App::new(cfg, cwd, agent, tx.clone(), resume, err);
    if resumed {
        app.restore_agent_session();
    }

    let (web_tx, mut requests) = mpsc::unbounded_channel::<Request>();
    let accept_token = token.clone();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let (token, tx) = (accept_token.clone(), web_tx.clone());
            tokio::spawn(tokio::time::timeout(
                Duration::from_secs(60),
                serve(stream, port, token, tx),
            ));
        }
    });

    banner(&format!("http://127.0.0.1:{port}/#{token}"));
    let mut tick = tokio::time::interval(Duration::from_millis(200));
    let mut saved = 0u64;
    let interrupt = tokio::signal::ctrl_c();
    tokio::pin!(interrupt);
    while !app.should_quit {
        tokio::select! {
            _ = &mut interrupt => break,
            _ = tick.tick() => app.on_event(AppEvent::Tick),
            Some(ev) = events.recv() => app.on_event(ev),
            Some(r) = requests.recv() => {
                let _ = r.reply.send(handle(&mut app, &r.method, &r.path, &r.body));
            }
        }
        // Android bisa mematikan Termux kapan saja, jadi simpan setiap percakapan berubah.
        if !app.busy {
            let mut h = DefaultHasher::new();
            (app.entries.len(), &app.session_id).hash(&mut h);
            if h.finish() != saved {
                saved = h.finish();
                app.save_session();
            }
        }
    }
    // Beri kesempatan balasan terakhir terkirim.
    tokio::time::sleep(Duration::from_millis(200)).await;
    app.close();
    println!("\nKarsa Web berhenti.");
    Ok(app.update_request)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_base64_images_are_accepted_and_tokens_differ() {
        assert!(valid_image("data:image/png;base64,iVBORw0KGgo="));
        for bad in [
            "data:image/svg+xml;base64,AAAA",
            "http://x/y.png",
            "data:image/png;base64,",
            "data:image/png;base64,<script>",
        ] {
            assert!(!valid_image(bad), "{bad}");
        }
        assert_ne!(new_token(), new_token());
        assert_eq!(new_token().len(), 32);
    }
}
