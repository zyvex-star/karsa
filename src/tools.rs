use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Risk {
    Auto,
    Edit,
    Shell,
    Denied,
}

fn str_arg<'a>(args: &'a Value, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or("")
}

fn resolve(cwd: &Path, p: &str) -> PathBuf {
    let p = Path::new(p);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        cwd.join(p)
    }
}

fn safe_git(words: &[&str]) -> bool {
    matches!(
        words.get(1).copied().unwrap_or(""),
        "status" | "diff" | "log" | "show" | "branch" | "rev-parse" | "ls-files"
    )
}

pub fn classify(name: &str, args: &Value) -> Risk {
    match name {
        "read_file" | "list_files" | "search_files" => Risk::Auto,
        "write_file" | "edit_file" => Risk::Edit,
        "bash" => {
            let cmd = str_arg(args, "command");
            let low = cmd.to_lowercase();
            let bad = [
                "rm -rf /",
                "rm -fr /",
                "mkfs",
                "dd if=",
                ":(){",
                "shutdown",
                "poweroff",
                "format c:",
                "del /s /q c:\\",
            ];
            if bad.iter().any(|b| low.contains(b)) {
                return Risk::Denied;
            }
            if low.contains('>') || low.contains("&&") || low.contains(';') || low.contains(" | ") {
                return Risk::Shell;
            }
            let words: Vec<&str> = low.split_whitespace().collect();
            let first = words.first().copied().unwrap_or("");
            if matches!(
                first,
                "ls" | "pwd" | "echo" | "cat" | "head" | "tail" | "find" | "grep" | "rg" | "whoami" | "uname"
            ) || (first == "git" && safe_git(&words))
            {
                Risk::Auto
            } else {
                Risk::Shell
            }
        }
        _ => Risk::Denied,
    }
}

pub fn summary(name: &str, args: &Value) -> String {
    match name {
        "bash" => str_arg(args, "command").to_string(),
        "write_file" | "edit_file" | "read_file" => str_arg(args, "path").to_string(),
        _ => args.to_string().chars().take(180).collect(),
    }
}

pub async fn execute(name: String, args: Value, cwd: PathBuf) -> (String, bool) {
    if name == "bash" {
        return run_bash(&args, &cwd).await;
    }
    let n = name.clone();
    tokio::task::spawn_blocking(move || execute_file(&n, &args, &cwd))
        .await
        .unwrap_or_else(|e| (format!("task gagal: {e}"), false))
}

fn execute_file(name: &str, args: &Value, cwd: &Path) -> (String, bool) {
    match name {
        "read_file" => {
            let p = resolve(cwd, str_arg(args, "path"));
            match fs::read_to_string(&p) {
                Ok(s) => {
                    let start = args.get("offset").and_then(Value::as_u64).unwrap_or(1).max(1) as usize;
                    let limit = args.get("limit").and_then(Value::as_u64).unwrap_or(300).clamp(1, 2000) as usize;
                    let lines: Vec<String> = s
                        .lines()
                        .enumerate()
                        .skip(start - 1)
                        .take(limit)
                        .map(|(i, l)| format!("{:>4} | {}", i + 1, l))
                        .collect();
                    (format!("file: {}\n{}", p.display(), lines.join("\n")), true)
                }
                Err(e) => (format!("gagal membaca {}: {e}", p.display()), false),
            }
        }
        "write_file" => {
            let p = resolve(cwd, str_arg(args, "path"));
            let content = str_arg(args, "content");
            if let Some(parent) = p.parent() {
                let _ = fs::create_dir_all(parent);
            }
            match fs::write(&p, content) {
                Ok(()) => (format!("tertulis: {} ({} byte)", p.display(), content.len()), true),
                Err(e) => (format!("gagal menulis {}: {e}", p.display()), false),
            }
        }
        "edit_file" => {
            let p = resolve(cwd, str_arg(args, "path"));
            let old = str_arg(args, "old");
            let new = str_arg(args, "new");
            match fs::read_to_string(&p) {
                Ok(s) => {
                    let count = s.matches(old).count();
                    if old.is_empty() || count != 1 {
                        return (
                            format!("edit ditolak: teks harus unik, ditemukan {count} kemunculan"),
                            false,
                        );
                    }
                    match fs::write(&p, s.replacen(old, new, 1)) {
                        Ok(()) => (format!("diedit: {}", p.display()), true),
                        Err(e) => (format!("gagal menyimpan: {e}"), false),
                    }
                }
                Err(e) => (format!("gagal membaca file: {e}"), false),
            }
        }
        "list_files" => {
            let p = resolve(
                cwd,
                if str_arg(args, "path").is_empty() {
                    "."
                } else {
                    str_arg(args, "path")
                },
            );
            let recursive = args.get("recursive").and_then(Value::as_bool).unwrap_or(false);
            let mut lines = Vec::new();
            list_walk(&p, &p, recursive, &mut lines);
            (format!("folder: {}\n{}", p.display(), lines.join("\n")), true)
        }
        "search_files" => {
            let q = str_arg(args, "query").to_lowercase();
            let root = resolve(
                cwd,
                if str_arg(args, "path").is_empty() {
                    "."
                } else {
                    str_arg(args, "path")
                },
            );
            let mut files = Vec::new();
            list_walk_paths(&root, true, &mut files, 3000);
            let mut hits = Vec::new();
            for f in files {
                if hits.len() >= 100 {
                    break;
                }
                if let Ok(text) = fs::read_to_string(&f) {
                    for (i, line) in text.lines().enumerate() {
                        if line.to_lowercase().contains(&q) {
                            hits.push(format!(
                                "{}:{}: {}",
                                f.strip_prefix(cwd).unwrap_or(&f).display(),
                                i + 1,
                                line.chars().take(200).collect::<String>()
                            ));
                            if hits.len() >= 100 {
                                break;
                            }
                        }
                    }
                }
            }
            (
                if hits.is_empty() {
                    "tidak ada hasil".into()
                } else {
                    hits.join("\n")
                },
                true,
            )
        }
        _ => (format!("tool tidak dikenal: {name}"), false),
    }
}

fn ignored(name: &str) -> bool {
    matches!(name, ".git" | "target" | "node_modules" | "__pycache__" | ".venv")
}

fn list_walk(root: &Path, current: &Path, recursive: bool, out: &mut Vec<String>) {
    if out.len() >= 300 {
        return;
    }
    let Ok(rd) = fs::read_dir(current) else { return };
    for e in rd.filter_map(|e| e.ok()) {
        let name = e.file_name().to_string_lossy().to_string();
        if ignored(&name) {
            continue;
        }
        let p = e.path();
        let is_dir = p.is_dir();
        let rel = p.strip_prefix(root).unwrap_or(&p).display();
        out.push(format!("{}{}", rel, if is_dir { "/" } else { "" }));
        if is_dir && recursive {
            list_walk(root, &p, true, out);
        }
        if out.len() >= 300 {
            break;
        }
    }
}

fn list_walk_paths(current: &Path, recursive: bool, out: &mut Vec<PathBuf>, max: usize) {
    if out.len() >= max {
        return;
    }
    let Ok(rd) = fs::read_dir(current) else { return };
    for e in rd.filter_map(|e| e.ok()) {
        let name = e.file_name().to_string_lossy().to_string();
        if ignored(&name) {
            continue;
        }
        let p = e.path();
        if p.is_dir() {
            if recursive {
                list_walk_paths(&p, true, out, max);
            }
        } else {
            out.push(p);
        }
        if out.len() >= max {
            return;
        }
    }
}

async fn run_bash(args: &Value, cwd: &Path) -> (String, bool) {
    let cmdline = str_arg(args, "command");
    if cmdline.trim().is_empty() {
        return ("perintah kosong".into(), false);
    }
    let timeout_s = args.get("timeout").and_then(Value::as_u64).unwrap_or(60).clamp(1, 300);
    let mut cmd = if cfg!(windows) {
        let mut c = tokio::process::Command::new("powershell");
        c.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", cmdline]);
        c
    } else {
        let mut c = tokio::process::Command::new("sh");
        c.args(["-c", cmdline]);
        c
    };
    cmd.current_dir(cwd).kill_on_drop(true);
    match tokio::time::timeout(Duration::from_secs(timeout_s), cmd.output()).await {
        Ok(Ok(out)) => {
            let mut text = String::from_utf8_lossy(&out.stdout).to_string();
            let err = String::from_utf8_lossy(&out.stderr);
            if !err.trim().is_empty() {
                text.push_str("\n[stderr]\n");
                text.push_str(&err);
            }
            if text.len() > 50000 {
                text.truncate(50000);
                text.push_str("\n[output dipotong]");
            }
            text.push_str(&format!("\n[exit: {}]", out.status.code().unwrap_or(-1)));
            (text, out.status.success())
        }
        Ok(Err(e)) => (format!("gagal menjalankan shell: {e}"), false),
        Err(_) => (format!("timeout setelah {timeout_s} detik"), false),
    }
}

pub fn git_diff_filtered(cwd: &Path, query: &str) -> String {
    let mut cmd = std::process::Command::new("git");
    if query.trim().is_empty() {
        cmd.args(["diff", "--no-color"]);
    } else if query.trim() == "staged" || query.trim() == "--cached" {
        cmd.args(["diff", "--cached", "--no-color"]);
    } else {
        cmd.args(["diff", "--no-color", "--", query.trim()]);
    }
    let out = cmd.current_dir(cwd).output();
    match out {
        Ok(o) if o.status.success() => {
            let mut s = String::from_utf8_lossy(&o.stdout).to_string();
            if s.trim().is_empty() {
                s = if query.is_empty() {
                    "Tidak ada perubahan tracked pada perubahan biasa.".into()
                } else {
                    format!("Tidak ada diff untuk '{query}'.")
                };
            }
            if query.trim().is_empty() {
                if let Ok(st) = std::process::Command::new("git")
                    .args(["status", "--short"])
                    .current_dir(cwd)
                    .output()
                {
                    s.push_str("\n[git status]\n");
                    s.push_str(&String::from_utf8_lossy(&st.stdout));
                }
            }
            if s.len() > 30000 {
                let mut cut = 30000;
                while !s.is_char_boundary(cut) {
                    cut -= 1;
                }
                s.truncate(cut);
                s.push_str("\n[dipendekkan]");
            }
            s
        }
        _ => "Folder ini bukan repository git atau git tidak tersedia.".into(),
    }
}

pub async fn run_git(args: Vec<String>, cwd: PathBuf) -> (String, bool) {
    let mut cmd = tokio::process::Command::new("git");
    cmd.args(&args).current_dir(&cwd).kill_on_drop(true);
    match tokio::time::timeout(Duration::from_secs(60), cmd.output()).await {
        Ok(Ok(out)) => {
            let mut text = String::from_utf8_lossy(&out.stdout).to_string();
            let err = String::from_utf8_lossy(&out.stderr);
            if !err.trim().is_empty() {
                text.push('\n');
                text.push_str(&err);
            }
            if text.trim().is_empty() {
                text = "(berhasil, tanpa output)".into();
            }
            (text.chars().take(40000).collect(), out.status.success())
        }
        Ok(Err(e)) => (format!("gagal menjalankan git: {e}"), false),
        Err(_) => ("git timeout setelah 60 detik".into(), false),
    }
}

pub async fn run_explicit(command: String, cwd: PathBuf) -> (String, bool) {
    run_bash(&serde_json::json!({"command": command, "timeout": 180}), &cwd).await
}

pub fn move_to_trash(raw: &str, cwd: &Path) -> (String, bool) {
    let target = resolve(cwd, raw);
    let Ok(canon) = target.canonicalize() else {
        return (format!("path tidak ditemukan: {}", target.display()), false);
    };
    if canon == cwd || canon.parent().is_none() {
        return (
            "path root/repository proyek tidak boleh dipindahkan ke trash".into(),
            false,
        );
    }
    let home_root = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    if canon == home_root || canon == Path::new("/") {
        return ("path sistem/home tidak boleh dipindahkan ke trash".into(), false);
    }
    let trash_dir = crate::config::home().join("trash");
    if fs::create_dir_all(&trash_dir).is_err() {
        return ("gagal membuat folder trash".into(), false);
    }
    let name = canon.file_name().unwrap_or_default().to_string_lossy();
    let dest = trash_dir.join(format!("{}-{}", crate::sessions::now(), name));
    match fs::rename(&canon, &dest) {
        Ok(()) => (format!("dipindahkan ke trash: {}", dest.display()), true),
        Err(e) => (format!("gagal memindahkan ke trash: {e}"), false),
    }
}

pub fn copy_clipboard(text: &str) -> anyhow::Result<String> {
    use std::io::Write;
    let candidates: Vec<(&str, Vec<&str>)> = if cfg!(target_os = "macos") {
        vec![("pbcopy", vec![])]
    } else if cfg!(windows) {
        vec![("clip", vec![])]
    } else {
        vec![
            ("wl-copy", vec![]),
            ("xclip", vec!["-selection", "clipboard"]),
            ("xsel", vec!["--clipboard", "--input"]),
        ]
    };
    for (program, args) in candidates {
        let spawned = std::process::Command::new(program)
            .args(&args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
        if let Ok(mut child) = spawned {
            if let Some(mut stdin) = child.stdin.take() {
                stdin.write_all(text.as_bytes())?;
            }
            if child.wait().map(|s| s.success()).unwrap_or(false) {
                return Ok(program.into());
            }
        }
    }
    anyhow::bail!("utilitas clipboard tidak ditemukan (butuh wl-copy, xclip, xsel, pbcopy, atau clip)")
}

pub fn project_stats(root: &Path) -> String {
    use std::collections::BTreeMap;
    let mut files = Vec::new();
    list_walk_paths(root, true, &mut files, 5000);
    let mut by_ext: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    let (mut lines_total, mut counted) = (0usize, 0usize);
    for f in &files {
        if let Ok(s) = fs::read_to_string(f) {
            let ext = f
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("(tanpa ekstensi)")
                .to_lowercase();
            let lines = s.lines().count();
            let entry = by_ext.entry(ext).or_default();
            entry.0 += 1;
            entry.1 += lines;
            lines_total += lines;
            counted += 1;
        }
    }
    let mut rows: Vec<_> = by_ext.into_iter().collect();
    rows.sort_by_key(|(_, v)| std::cmp::Reverse(v.0));
    let body: Vec<String> = rows
        .into_iter()
        .take(20)
        .map(|(ext, (n, l))| format!("  {ext:<16} {n:>4} file  {l:>7} baris"))
        .collect();
    format!(
        "Statistik folder: {} (maks {} file)\nTotal: {} file terbaca sebagai teks, {lines_total} baris\n\n{}",
        root.display(),
        files.len(),
        counted,
        body.join("\n")
    )
}

pub fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut i, mut j, mut star, mut mark) = (0usize, 0usize, None, 0usize);
    while j < t.len() {
        if i < p.len() && (p[i] == '?' || p[i] == t[j]) {
            i += 1;
            j += 1;
        } else if i < p.len() && p[i] == '*' {
            star = Some(i);
            i += 1;
            mark = j;
        } else if let Some(s) = star {
            i = s + 1;
            mark += 1;
            j = mark;
        } else {
            return false;
        }
    }
    while i < p.len() && p[i] == '*' {
        i += 1;
    }
    i == p.len()
}

pub fn rule_matches(rule: &str, name: &str, args: &Value) -> bool {
    let r = rule.trim().to_lowercase();
    if r.is_empty() {
        return false;
    }
    let target = if name == "bash" {
        format!("bash {}", str_arg(args, "command"))
    } else if !str_arg(args, "path").is_empty() {
        format!("{name} {}", str_arg(args, "path"))
    } else {
        format!("{name} {args}")
    }
    .to_lowercase();
    if !r.contains(char::is_whitespace) {
        return r == name.to_lowercase();
    }
    wildcard_match(&r, &target)
}

#[cfg(test)]
mod rule_tests {
    #[test]
    fn wildcard_and_tool_rules_match_expected() {
        assert!(super::rule_matches(
            "bash cargo test*",
            "bash",
            &serde_json::json!({"command":"cargo test --all"})
        ));
        assert!(!super::rule_matches(
            "bash cargo test*",
            "bash",
            &serde_json::json!({"command":"cargo build"})
        ));
        assert!(super::rule_matches(
            "write_file",
            "write_file",
            &serde_json::json!({"path":"src/a.rs"})
        ));
        assert!(super::rule_matches(
            "write_file src/*",
            "write_file",
            &serde_json::json!({"path":"src/a.rs"})
        ));
        assert!(!super::rule_matches(
            "write_file src/*",
            "write_file",
            &serde_json::json!({"path":"README.md"})
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn risk_policy_respects_safe_and_mutating_commands() {
        assert_eq!(classify("read_file", &serde_json::json!({"path":"a"})), Risk::Auto);
        assert_eq!(classify("write_file", &serde_json::json!({"path":"a"})), Risk::Edit);
        assert_eq!(
            classify("bash", &serde_json::json!({"command":"git status"})),
            Risk::Auto
        );
        assert_eq!(
            classify("bash", &serde_json::json!({"command":"cargo test"})),
            Risk::Shell
        );
        assert_eq!(
            classify("bash", &serde_json::json!({"command":"rm -rf /"})),
            Risk::Denied
        );
    }

    #[tokio::test]
    async fn write_edit_and_read_roundtrip() {
        let dir = std::env::temp_dir().join(format!("karsa-tool-test-{}", crate::sessions::new_id()));
        fs::create_dir_all(&dir).unwrap();
        let (out, ok) = execute(
            "write_file".into(),
            serde_json::json!({"path":"a.txt","content":"halo dunia"}),
            dir.clone(),
        )
        .await;
        assert!(ok, "{out}");
        let (_, ok) = execute(
            "edit_file".into(),
            serde_json::json!({"path":"a.txt","old":"dunia","new":"karsa"}),
            dir.clone(),
        )
        .await;
        assert!(ok);
        assert_eq!(fs::read_to_string(dir.join("a.txt")).unwrap(), "halo karsa");
        let (out, ok) = execute("read_file".into(), serde_json::json!({"path":"a.txt"}), dir.clone()).await;
        assert!(ok && out.contains("halo karsa"));
        fs::remove_dir_all(dir).unwrap();
    }
}
