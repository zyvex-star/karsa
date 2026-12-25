use anyhow::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EntryData {
    pub kind: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub title: String,
    pub cwd: String,
    pub created: u64,
    pub updated: u64,
    pub provider: String,
    pub model: String,
    pub plan: bool,
    pub entries: Vec<EntryData>,
    pub messages: Vec<Value>,
    #[serde(default)]
    pub usage_input: u64,
    #[serde(default)]
    pub usage_output: u64,
    #[serde(default)]
    pub usage_requests: u64,
}

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

pub fn new_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{nanos:x}{:04x}", std::process::id() & 0xffff)
}

fn clean_id(id: &str) -> String {
    id.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect()
}

fn dir() -> PathBuf {
    crate::config::home().join("sessions")
}

fn path(id: &str) -> PathBuf {
    dir().join(format!("{}.json", clean_id(id)))
}

pub fn save(s: &Session) -> Result<()> {
    fs::create_dir_all(dir())?;
    fs::write(path(&s.id), serde_json::to_string_pretty(s)?)?;
    Ok(())
}

pub fn load(id_or_prefix: &str) -> Result<Session> {
    let clean = clean_id(id_or_prefix);
    let direct = path(&clean);
    if direct.is_file() {
        return Ok(serde_json::from_str(&fs::read_to_string(direct)?)?);
    }
    let matches: Vec<Session> = list().into_iter().filter(|s| s.id.starts_with(&clean)).collect();
    if matches.len() == 1 {
        Ok(matches[0].clone())
    } else {
        anyhow::bail!("sesi '{}' tidak ditemukan atau tidak unik", id_or_prefix)
    }
}

pub fn list() -> Vec<Session> {
    let Ok(rd) = fs::read_dir(dir()) else { return Vec::new() };
    let mut out: Vec<Session> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| fs::read_to_string(e.path()).ok())
        .filter_map(|s| serde_json::from_str(&s).ok())
        .collect();
    out.sort_by_key(|s| std::cmp::Reverse(s.updated));
    out
}

fn same_folder(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => false,
    }
}

pub fn last_for(cwd: &str) -> Option<Session> {
    list().into_iter().find(|s| same_folder(&s.cwd, cwd))
}

pub fn delete(id: &str) -> Result<()> {
    let p = path(&clean_id(id));
    if p.exists() {
        fs::remove_file(p)?;
    }
    Ok(())
}
