//! Saran `@` untuk skill terpasang dan file di folder kerja.
use crate::skills::Skill;
use std::{cell::Cell, fs, path::Path};

const MAX_FILES: usize = 5000;
const MAX_VISITED: usize = 20000;
const MAX_ITEMS: usize = 60;

pub struct Item {
    pub skill: bool,
    pub value: String,
    pub detail: String,
}

pub struct Mention {
    /// Posisi karakter `@` di input.
    pub start: usize,
    pub query: String,
    pub items: Vec<Item>,
    pub selected: usize,
    pub offset: Cell<usize>,
}

/// Token `@...` yang sedang diketik tepat sebelum kursor.
pub fn token(input: &str, cursor: usize) -> Option<(usize, String)> {
    if input.starts_with('!') {
        return None;
    }
    let before: Vec<char> = input.chars().take(cursor).collect();
    let start = before.iter().rposition(|c| c.is_whitespace()).map_or(0, |i| i + 1);
    (before.get(start) == Some(&'@')).then(|| (start, before[start + 1..].iter().collect()))
}

/// File yang lazim berisi rahasia tidak ditawarkan agar tidak ikut terkirim ke model.
fn secret(name: &str) -> bool {
    let n = name.to_lowercase();
    (n.starts_with(".env") && !n.ends_with(".example"))
        || n.ends_with(".pem")
        || n.ends_with(".key")
        || n.starts_with("id_rsa")
        || n.starts_with("id_ed25519")
        || n == "auth.json"
}

pub fn scan_files(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    let mut visited = 0;
    // Melebar dulu, supaya file di folder atas tidak kalah oleh folder yang dalam.
    let mut queue = std::collections::VecDeque::from([(root.to_path_buf(), 0)]);
    while let Some((dir, depth)) = queue.pop_front() {
        let Ok(rd) = fs::read_dir(dir) else { continue };
        for e in rd.filter_map(|e| e.ok()) {
            visited += 1;
            if visited > MAX_VISITED || files.len() >= MAX_FILES {
                return files;
            }
            let name = e.file_name().to_string_lossy().to_string();
            let Ok(kind) = e.file_type() else { continue };
            if kind.is_dir() {
                let skip = (name.starts_with('.') && name != ".github")
                    || matches!(name.as_str(), "node_modules" | "target" | "venv" | "__pycache__");
                if !skip && depth < 8 {
                    queue.push_back((e.path(), depth + 1));
                }
            } else if kind.is_file() && !secret(&name) {
                if let Ok(rel) = e.path().strip_prefix(root) {
                    let rel = rel.to_string_lossy().replace('\\', "/");
                    // Pesan dipisah per spasi, jadi path berspasi tidak bisa dirujuk.
                    if !rel.contains(char::is_whitespace) {
                        files.push(rel);
                    }
                }
            }
        }
    }
    files
}

pub fn matches(query: &str, skills: &[Skill], files: &[String]) -> Vec<Item> {
    let q = query.to_lowercase();
    let mut out: Vec<Item> = skills
        .iter()
        .filter(|s| s.name.to_lowercase().contains(&q))
        .map(|s| Item {
            skill: true,
            value: s.name.clone(),
            detail: s.description.clone(),
        })
        .collect();
    let mut found: Vec<&String> = files.iter().filter(|f| f.to_lowercase().contains(&q)).collect();
    found.sort_by_cached_key(|f| {
        let base = f.rsplit('/').next().unwrap_or(f).to_lowercase();
        (!base.starts_with(&q), f.matches('/').count(), f.to_lowercase())
    });
    for f in found.into_iter().take(MAX_ITEMS) {
        // Nama yang sama dengan skill diberi ./ agar tetap merujuk file.
        let value = if skills.iter().any(|s| &s.name == f) {
            format!("./{f}")
        } else {
            f.clone()
        };
        out.push(Item {
            skill: false,
            value,
            detail: String::new(),
        });
    }
    out
}
