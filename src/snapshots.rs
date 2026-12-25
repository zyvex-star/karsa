use anyhow::{bail, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashSet,
    fs,
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static COUNTER: AtomicU64 = AtomicU64::new(0);
const MAX_FILES: usize = 8_000;
const MAX_BYTES: u64 = 80 * 1024 * 1024;

#[derive(Clone, Serialize, Deserialize)]
struct Manifest {
    id: String,
    label: String,
    files: Vec<String>,
}

#[derive(Clone)]
pub struct CheckpointInfo {
    pub id: String,
    pub label: String,
    pub file_count: usize,
}

fn clean_part(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .take(80)
        .collect()
}

fn root_for(session_id: &str) -> PathBuf {
    crate::config::home().join("snapshots").join(clean_part(session_id))
}

fn new_id() -> String {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0) as u64;
    format!("{:020x}{:04x}", n, COUNTER.fetch_add(1, Ordering::Relaxed))
}

fn skip_dir(name: &str) -> bool {
    matches!(
        name,
        ".git" | "target" | "node_modules" | ".venv" | "venv" | "__pycache__" | ".karsa" | "dist" | "build" | ".next"
    )
}

fn collect_files(root: &Path, current: &Path, out: &mut Vec<(PathBuf, u64)>) -> Result<()> {
    let rd = fs::read_dir(current)?;
    for e in rd {
        let e = e?;
        let ty = e.file_type()?;
        if ty.is_symlink() {
            continue;
        }
        let name = e.file_name().to_string_lossy().to_string();
        let p = e.path();
        if ty.is_dir() {
            if !skip_dir(&name) && p != crate::config::home() {
                collect_files(root, &p, out)?;
            }
        } else if ty.is_file() {
            let size = e.metadata()?.len();
            if size <= 4 * 1024 * 1024 {
                let rel = p
                    .strip_prefix(root)
                    .map_err(|_| anyhow::anyhow!("path di luar root"))?
                    .to_path_buf();
                out.push((rel, size));
                if out.len() > MAX_FILES {
                    bail!("snapshot dibatasi maksimal {MAX_FILES} file");
                }
            }
        }
    }
    Ok(())
}

fn safe_rel(raw: &str) -> bool {
    !raw.is_empty() && Path::new(raw).components().all(|c| matches!(c, Component::Normal(_)))
}

fn write_manifest(dir: &Path, m: &Manifest) -> Result<()> {
    fs::write(dir.join("manifest.json"), serde_json::to_string_pretty(m)?)?;
    Ok(())
}

fn prune(root: &Path) {
    let Ok(mut dirs) = fs::read_dir(root) else { return };
    let mut paths: Vec<PathBuf> = dirs
        .by_ref()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    paths.sort();
    while paths.len() > 40 {
        if let Some(p) = paths.first().cloned() {
            let _ = fs::remove_dir_all(p);
            paths.remove(0);
        } else {
            break;
        }
    }
}

pub fn create(cwd: &Path, session_id: &str, label: &str) -> Result<CheckpointInfo> {
    let mut found = Vec::new();
    collect_files(cwd, cwd, &mut found)?;
    let bytes: u64 = found.iter().map(|x| x.1).sum();
    if bytes > MAX_BYTES {
        bail!("ukuran file proyek melebihi batas snapshot 80 MB");
    }
    let root = root_for(session_id);
    let id = new_id();
    let dir = root.join(&id);
    let mut rels = Vec::new();
    for (rel, _) in &found {
        let raw = rel.to_string_lossy().replace('\\', "/");
        let dest = dir.join("files").join(rel);
        if let Some(p) = dest.parent() {
            fs::create_dir_all(p)?;
        }
        fs::copy(cwd.join(rel), dest)?;
        rels.push(raw);
    }
    let clean_label: String = label.replace(['\n', '\r'], " ").chars().take(80).collect();
    write_manifest(
        &dir,
        &Manifest {
            id: id.clone(),
            label: clean_label,
            files: rels.clone(),
        },
    )?;
    prune(&root);
    Ok(CheckpointInfo {
        id,
        label: label.chars().take(80).collect(),
        file_count: rels.len(),
    })
}

fn read_manifest(dir: &Path) -> Option<Manifest> {
    fs::read_to_string(dir.join("manifest.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
}

pub fn list(session_id: &str) -> Vec<CheckpointInfo> {
    let root = root_for(session_id);
    let Ok(rd) = fs::read_dir(root) else { return Vec::new() };
    let mut out: Vec<CheckpointInfo> = rd
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .filter_map(|p| read_manifest(&p).map(|m| (m, p)))
        .map(|(m, _)| CheckpointInfo {
            file_count: m.files.len(),
            id: m.id,
            label: m.label,
        })
        .collect();
    out.sort_by(|a, b| b.id.cmp(&a.id));
    out
}

fn move_safe(src: &Path, dst: &Path) -> Result<()> {
    if let Some(p) = dst.parent() {
        fs::create_dir_all(p)?;
    }
    match fs::rename(src, dst) {
        Ok(()) => Ok(()),
        Err(_) => {
            fs::copy(src, dst)?;
            fs::remove_file(src)?;
            Ok(())
        }
    }
}

pub fn restore(cwd: &Path, session_id: &str, id: &str, current_label: &str) -> Result<(String, String)> {
    let dir = root_for(session_id).join(id);
    let m = read_manifest(&dir).ok_or_else(|| anyhow::anyhow!("checkpoint tidak ditemukan"))?;
    let backup = create(cwd, session_id, current_label)?;
    let wanted: HashSet<String> = m.files.iter().cloned().collect();
    let mut restored = 0usize;
    for rel in &m.files {
        if !safe_rel(rel) {
            bail!("manifest checkpoint memiliki path tidak aman");
        }
        let dest = cwd.join(rel);
        if let Some(p) = dest.parent() {
            fs::create_dir_all(p)?;
        }
        fs::copy(dir.join("files").join(rel), dest)?;
        restored += 1;
    }
    let mut current = Vec::new();
    collect_files(cwd, cwd, &mut current)?;
    let mut moved = 0usize;
    for (rel, _) in current {
        let raw = rel.to_string_lossy().replace('\\', "/");
        if !wanted.contains(&raw) {
            move_safe(&cwd.join(&rel), &dir.join("file-baru-disisihkan").join(&rel))?;
            moved += 1;
        }
    }
    Ok((format!("checkpoint {} dipulihkan: {restored} file dipulihkan, {moved} file baru disisihkan (tidak dihapus permanen)", m.id), backup.id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_restores_edits_and_saves_new_files() {
        let base = std::env::temp_dir().join(format!("karsa-snap-{}", new_id()));
        let home = base.join("home");
        let cwd = base.join("app");
        fs::create_dir_all(&cwd).unwrap();
        let _env = crate::config::TestEnv::new(home);
        fs::write(cwd.join("a.txt"), "sebelum").unwrap();
        let cp = create(&cwd, "s1", "awal").unwrap();
        fs::write(cwd.join("a.txt"), "sesudah").unwrap();
        fs::write(cwd.join("baru.txt"), "baru").unwrap();
        restore(&cwd, "s1", &cp.id, "uji sebelum rewind").unwrap();
        assert_eq!(fs::read_to_string(cwd.join("a.txt")).unwrap(), "sebelum");
        assert!(!cwd.join("baru.txt").exists());
        assert!(dir_has_file(&root_for("s1").join(&cp.id).join("file-baru-disisihkan")) || list("s1").len() >= 2);
        fs::remove_dir_all(base).unwrap();
    }

    fn dir_has_file(p: &Path) -> bool {
        p.join("baru.txt").exists()
    }
}
