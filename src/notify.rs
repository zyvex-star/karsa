//! Notifikasi saat agent selesai atau menunggu izin.
use std::{
    io::Write,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

fn run(program: &str, args: &[&str]) -> Result<(), String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| e.to_string())?;
    // termux-notification menggantung bila aplikasi Termux:API belum terpasang.
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => return Ok(()),
            Ok(Some(s)) => return Err(s.to_string()),
            Ok(None) if start.elapsed() < Duration::from_secs(10) => std::thread::sleep(Duration::from_millis(100)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("tidak merespons".into());
            }
        }
    }
}

/// Kirim notifikasi sistem. Bila gagal, bunyikan bel terminal dan jelaskan sebabnya.
pub fn send(message: &str) -> Result<(), String> {
    let termux = std::env::var_os("TERMUX_VERSION").is_some();
    let result = if termux {
        let args = ["--id", "karsa", "--title", "Karsa", "--content", message, "--sound"];
        run("termux-notification", &args)
            .map_err(|e| format!("{e}. Pasang aplikasi Termux:API lalu jalankan: pkg install termux-api"))
    } else if cfg!(target_os = "macos") {
        // `message` selalu teks tetap dari Karsa, bukan isi percakapan.
        let script = format!("display notification \"{message}\" with title \"Karsa\"");
        run("osascript", &["-e", &script])
    } else if cfg!(windows) {
        Err("notifikasi sistem belum didukung di Windows".into())
    } else {
        run("notify-send", &["Karsa", message])
    };
    if result.is_err() {
        let mut out = std::io::stdout();
        let _ = out.write_all(b"\x07").and_then(|_| out.flush());
    }
    result
}
