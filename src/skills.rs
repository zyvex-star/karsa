use anyhow::Result;
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicUsize, Ordering},
};

#[derive(Clone)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub path: PathBuf,
}

fn roots(cwd: &Path) -> Vec<PathBuf> {
    vec![cwd.join(".karsa").join("skills"), crate::config::home().join("skills")]
}

pub fn list(cwd: &Path) -> Vec<Skill> {
    let mut out: Vec<Skill> = Vec::new();
    for root in roots(cwd) {
        let Ok(rd) = fs::read_dir(root) else { continue };
        for entry in rd.filter_map(|e| e.ok()) {
            let p = entry.path().join("SKILL.md");
            if let Ok(text) = fs::read_to_string(&p) {
                let name = entry.file_name().to_string_lossy().to_string();
                if out.iter().any(|s| s.name == name) {
                    continue;
                }
                let description = meta(&text, "description")
                    .or_else(|| {
                        body(&text)
                            .lines()
                            .map(str::trim)
                            .find(|l| !l.is_empty() && !l.starts_with('#'))
                            .map(str::to_string)
                    })
                    .unwrap_or_else(|| "Skill Karsa".into());
                out.push(Skill {
                    name,
                    description,
                    path: p,
                });
            }
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// Isi skill beserta skill terpasang lain yang disuruh dipanggil olehnya.
pub fn with_references(name: &str, skills: &[Skill]) -> Vec<(String, String)> {
    let mut queue = vec![name.to_string()];
    let mut out: Vec<(String, String)> = Vec::new();
    let mut next = 0;
    while next < queue.len() && out.len() < 5 {
        let current = queue[next].clone();
        next += 1;
        let Some(text) = skills
            .iter()
            .find(|s| s.name == current)
            .and_then(|s| fs::read_to_string(&s.path).ok())
        else {
            continue;
        };
        let content = body(&text);
        let calls_tool = content.contains("Skill tool");
        for other in skills {
            let slash = format!("/{}", other.name);
            let by_slash = content
                .split(|c: char| c.is_whitespace() || matches!(c, '`' | '(' | ')' | ',' | '.'))
                .any(|word| word == slash);
            let by_name = calls_tool && content.contains(&format!("\"{}\"", other.name));
            if (by_slash || by_name) && !queue.contains(&other.name) {
                queue.push(other.name.clone());
            }
        }
        out.push((current, text));
    }
    out
}

/// Isi SKILL.md tanpa blok frontmatter `---`.
fn body(text: &str) -> &str {
    text.strip_prefix("---")
        .and_then(|rest| rest.find("\n---").map(|i| &rest[i + 4..]))
        .unwrap_or(text)
}

/// Ambil satu field frontmatter (termasuk bentuk blok `>` / `|`).
fn meta(text: &str, key: &str) -> Option<String> {
    let rest = text.strip_prefix("---")?;
    let front = &rest[..rest.find("\n---")?];
    let mut lines = front.lines().peekable();
    while let Some(line) = lines.next() {
        let Some(v) = line.strip_prefix(key).and_then(|v| v.strip_prefix(':')) else {
            continue;
        };
        let mut v = v.trim().to_string();
        if v.is_empty() || v.starts_with('>') || v.starts_with('|') {
            let mut parts = Vec::new();
            while let Some(next) = lines.peek().filter(|l| l.starts_with(char::is_whitespace)) {
                parts.push(next.trim());
                lines.next();
            }
            v = parts.join(" ");
        }
        let v = v.trim_matches(|c| c == '"' || c == '\'').to_string();
        return (!v.is_empty()).then_some(v);
    }
    None
}

#[derive(Debug, PartialEq)]
enum Source {
    Local(PathBuf),
    RawFile(String),
    Git {
        url: String,
        reference: Option<String>,
        subdir: String,
    },
}

fn parse_source(input: &str, cwd: &Path) -> Result<Source> {
    let s = input
        .trim()
        .trim_matches(|c| c == '"' || c == '\'' || c == '<' || c == '>');
    if s.is_empty() || s.starts_with('-') {
        anyhow::bail!("sumber skill tidak valid");
    }
    let expanded = match s.strip_prefix("~/") {
        Some(rest) => dirs::home_dir().unwrap_or_default().join(rest),
        None => cwd.join(s),
    };
    if expanded.exists() {
        return Ok(Source::Local(expanded));
    }
    let web = s
        .strip_prefix("https://")
        .or_else(|| s.strip_prefix("http://"))
        .unwrap_or(s);
    let web = web.strip_prefix("www.").unwrap_or(web);
    let github = web.strip_prefix("github.com/");
    let shorthand = !s.contains(':')
        && !s.starts_with(['.', '/', '~'])
        && s.split('/').count() >= 2
        && !s.split('/').next().unwrap_or("").contains('.');
    if let Some(path) = github.or(shorthand.then_some(s)) {
        let path = path.split(['?', '#']).next().unwrap_or("");
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        if parts.len() < 2 || parts.contains(&"..") {
            anyhow::bail!("format GitHub: user/repo atau https://github.com/user/repo");
        }
        let url = format!(
            "https://github.com/{}/{}.git",
            parts[0],
            parts[1].trim_end_matches(".git")
        );
        let (reference, mut sub) = match parts.get(2) {
            Some(&"tree") | Some(&"blob") if parts.len() > 3 => (Some(parts[3].to_string()), parts[4..].to_vec()),
            _ => (None, parts[2..].to_vec()),
        };
        if sub.last() == Some(&"SKILL.md") {
            sub.pop();
        }
        return Ok(Source::Git {
            url,
            reference,
            subdir: sub.join("/"),
        });
    }
    if s.starts_with("http") && s.ends_with(".md") {
        return Ok(Source::RawFile(s.to_string()));
    }
    if s.contains("://") || s.starts_with("git@") {
        return Ok(Source::Git {
            url: s.to_string(),
            reference: None,
            subdir: String::new(),
        });
    }
    anyhow::bail!("folder tidak ditemukan: {}", expanded.display())
}

/// Jalankan program tanpa menyentuh terminal TUI; stderr dikembalikan bila gagal.
fn run(program: &str, args: &[&str]) -> Result<()> {
    let out = Command::new(program)
        .args(args)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .output()
        .map_err(|e| anyhow::anyhow!("{program} tidak bisa dijalankan ({e}). Pasang {program} dulu"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        if err.contains("could not read Username") || err.contains("Repository not found") {
            anyhow::bail!("repo tidak ditemukan atau privat");
        }
        let lines: Vec<&str> = err.lines().filter(|l| !l.trim().is_empty()).collect();
        anyhow::bail!(
            "{program} gagal: {}",
            lines[lines.len().saturating_sub(3)..].join(" | ")
        );
    }
    Ok(())
}

struct TempDir(PathBuf);
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn find_skills(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if dir.join("SKILL.md").is_file() {
        out.push(dir.to_path_buf());
        return;
    }
    if depth == 0 {
        return;
    }
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.filter_map(|e| e.ok()) {
        let name = e.file_name();
        let skip = name == ".git" || name == "node_modules" || name == "target";
        if !skip && e.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            find_skills(&e.path(), depth - 1, out);
        }
    }
}

fn clean_name(raw: &str) -> String {
    raw.trim()
        .chars()
        .map(|c| if c == ' ' { '-' } else { c })
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect()
}

/// Folder pemasangan: global (semua folder dan sesi), atau khusus proyek bila `local`.
pub fn install_root(cwd: &Path, local: bool) -> PathBuf {
    if local {
        cwd.join(".karsa").join("skills")
    } else {
        crate::config::home().join("skills")
    }
}

pub fn install(source: &str, cwd: &Path, dest_root: &Path) -> Result<String> {
    static COUNTER: AtomicUsize = AtomicUsize::new(0);
    let tmp = TempDir(std::env::temp_dir().join(format!(
        "karsa-skill-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    )));
    let _ = fs::remove_dir_all(&tmp.0);
    let tmp_str = tmp.0.display().to_string();
    let (root, fallback) = match parse_source(source, cwd)? {
        Source::Local(p) => {
            let p = if p.is_file() {
                p.parent().unwrap_or(cwd).to_path_buf()
            } else {
                p
            };
            let p = p.canonicalize()?;
            let name = p.file_name().unwrap_or_default().to_string_lossy().to_string();
            (p, name)
        }
        Source::RawFile(url) => {
            fs::create_dir_all(&tmp.0)?;
            let file = tmp.0.join("SKILL.md");
            run(
                "curl",
                &["-fsSL", "--max-time", "60", &url, "-o", &file.display().to_string()],
            )?;
            let parent = url.rsplit('/').nth(1).unwrap_or("skill").to_string();
            (tmp.0.clone(), parent)
        }
        Source::Git { url, reference, subdir } => {
            let mut args = vec!["clone", "--depth", "1"];
            if let Some(r) = &reference {
                args.extend(["--branch", r.as_str()]);
            }
            args.extend(["--", url.as_str(), tmp_str.as_str()]);
            run("git", &args)?;
            let repo = url
                .trim_end_matches(".git")
                .rsplit(['/', ':'])
                .next()
                .unwrap_or("skill")
                .to_string();
            let root = tmp.0.join(&subdir);
            if !root.is_dir() || !root.canonicalize()?.starts_with(tmp.0.canonicalize()?) {
                anyhow::bail!("folder '{subdir}' tidak ada di repo");
            }
            let name = subdir.rsplit('/').find(|p| !p.is_empty()).map(str::to_string);
            (root, name.unwrap_or(repo))
        }
    };

    let mut candidates = Vec::new();
    find_skills(&root, 5, &mut candidates);
    if candidates.is_empty() {
        anyhow::bail!("SKILL.md tidak ditemukan di sumber");
    }
    candidates.sort();
    fs::create_dir_all(dest_root)?;
    let mut installed: Vec<String> = Vec::new();
    for dir in candidates {
        let text = fs::read_to_string(dir.join("SKILL.md")).unwrap_or_default();
        let dir_name = if dir == root {
            fallback.clone()
        } else {
            dir.file_name().unwrap_or_default().to_string_lossy().to_string()
        };
        let mut name = clean_name(&meta(&text, "name").unwrap_or_default());
        if name.is_empty() {
            name = clean_name(&dir_name);
        }
        if name.is_empty() || installed.contains(&name) {
            continue;
        }
        let dest = dest_root.join(&name);
        // Sumber yang sudah berada di tujuan tidak boleh dihapus lalu disalin.
        if dest.canonicalize().ok() != dir.canonicalize().ok() {
            if dest.exists() {
                fs::remove_dir_all(&dest)?;
            }
            copy_dir(&dir, &dest)?;
        }
        installed.push(name);
    }
    if installed.is_empty() {
        anyhow::bail!("nama skill tidak valid");
    }
    Ok(installed.join(", "))
}

fn copy_dir(src: &Path, dst: &Path) -> Result<()> {
    fs::create_dir_all(dst)?;
    for e in fs::read_dir(src)? {
        let e = e?;
        // Symlink dilewati agar skill asing tidak bisa menyalin file di luar foldernya.
        if e.file_name() == ".git" || e.file_type()?.is_symlink() {
            continue;
        }
        if e.path().is_dir() {
            copy_dir(&e.path(), &dst.join(e.file_name()))?;
        } else {
            fs::copy(e.path(), dst.join(e.file_name()))?;
        }
    }
    Ok(())
}

pub fn remove(name: &str, cwd: &Path) -> Result<bool> {
    if name.is_empty() || clean_name(name) != name {
        return Ok(false);
    }
    let mut removed = false;
    for root in roots(cwd) {
        let p = root.join(name);
        if p.is_dir() {
            fs::remove_dir_all(p)?;
            removed = true;
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch() -> PathBuf {
        let d = std::env::temp_dir().join(format!("karsa-skills-test-{}", crate::sessions::new_id()));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn parses_github_forms() {
        let cwd = scratch();
        let git = |r: Option<&str>, sub: &str| Source::Git {
            url: "https://github.com/a/b.git".into(),
            reference: r.map(str::to_string),
            subdir: sub.into(),
        };
        assert_eq!(parse_source("a/b", &cwd).unwrap(), git(None, ""));
        assert_eq!(parse_source("a/b/skills/pdf", &cwd).unwrap(), git(None, "skills/pdf"));
        assert_eq!(
            parse_source("https://github.com/a/b/tree/main/skills/pdf", &cwd).unwrap(),
            git(Some("main"), "skills/pdf")
        );
        assert_eq!(
            parse_source("https://github.com/a/b/blob/main/x/SKILL.md", &cwd).unwrap(),
            git(Some("main"), "x")
        );
        assert!(parse_source("./tidak-ada", &cwd).is_err());
        assert!(parse_source("--upload-pack=x", &cwd).is_err());
    }

    #[test]
    fn installs_nested_skills_from_relative_path_with_spaces() {
        let cwd = scratch();
        let deep = cwd.join("my repo/skills/review");
        fs::create_dir_all(&deep).unwrap();
        fs::write(
            deep.join("SKILL.md"),
            "---\nname: review\ndescription: >\n  Cek kode\n  dengan teliti\n---\n# R\n",
        )
        .unwrap();
        assert_eq!(
            install("\"my repo\"", &cwd, &install_root(&cwd, true)).unwrap(),
            "review"
        );
        let found = list(&cwd);
        let skill = found.iter().find(|s| s.name == "review").unwrap();
        assert_eq!(skill.description, "Cek kode dengan teliti");
        // pasang ulang dari folder tujuan tidak menghapus skill
        assert_eq!(
            install(".karsa/skills/review", &cwd, &install_root(&cwd, true)).unwrap(),
            "review"
        );
        assert!(skill.path.is_file());
        assert!(!remove("../..", &cwd).unwrap());
    }

    #[test]
    fn global_skill_is_visible_from_any_folder() {
        let (home, project, other) = (scratch(), scratch(), scratch());
        let _env = crate::config::TestEnv::new(home);
        let src = project.join("catatan");
        fs::create_dir_all(&src).unwrap();
        fs::write(src.join("SKILL.md"), "Buat catatan").unwrap();
        install("catatan", &project, &install_root(&project, false)).unwrap();
        assert!(list(&other).iter().any(|s| s.name == "catatan"));
    }

    #[test]
    fn referenced_skills_are_included() {
        let cwd = scratch();
        let make = |name: &str, text: &str| {
            let dir = cwd.join(name);
            fs::create_dir_all(&dir).unwrap();
            let path = dir.join("SKILL.md");
            fs::write(&path, text).unwrap();
            Skill {
                name: name.into(),
                description: String::new(),
                path,
            }
        };
        let skills = [
            make("grill-me", "Call the Skill tool with \"grilling\"."),
            make("grilling", "Interview the user."),
            make("lain", "Tidak dirujuk."),
        ];
        let names: Vec<String> = with_references("grill-me", &skills).into_iter().map(|s| s.0).collect();
        assert_eq!(names, ["grill-me", "grilling"]);
    }
}
