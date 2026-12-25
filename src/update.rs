use crate::config::Config;
use anyhow::{bail, Result};
use std::{
    path::Path,
    process::{Command, Stdio},
};

#[derive(Clone, Debug)]
pub struct UpdateRequest {
    pub repo: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Method {
    Binary,
    Npm,
    Pipx,
    Pip,
    Cargo,
}

fn method_of(exe: &Path) -> Method {
    let p = exe.to_string_lossy().replace('\\', "/").to_lowercase();
    if p.contains("/node_modules/") {
        Method::Npm
    } else if p.contains("/pipx/") {
        Method::Pipx
    } else if exe
        .parent()
        .and_then(Path::parent)
        .map(|r| r.join("pyvenv.cfg").is_file())
        .unwrap_or(false)
    {
        Method::Pip
    } else if p.contains("/.cargo/bin/") {
        Method::Cargo
    } else {
        Method::Binary
    }
}

fn repo_name(cfg_repo: Option<&str>) -> Option<String> {
    let valid = |r: &str| {
        !r.starts_with("OWNER/")
            && r.matches('/').count() == 1
            && r.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '/'))
    };
    // Kandidat pertama yang valid dipakai. Alamat repo di Cargo.toml selalu ikut
    // tertanam, jadi /update jalan di mana pun tanpa setelan tambahan.
    [
        cfg_repo.map(str::to_string),
        std::env::var("KARSA_REPO").ok(),
        option_env!("KARSA_DEFAULT_REPO").map(str::to_string),
        env!("CARGO_PKG_REPOSITORY")
            .strip_prefix("https://github.com/")
            .map(str::to_string),
    ]
    .into_iter()
    .flatten()
    .find(|r| valid(r))
}

/// Di Termux tidak ada binary siap pakai, jadi update lewat installer yang
/// membangun dari source dengan setelan hemat RAM.
fn update_method(m: Method, termux: bool) -> Method {
    if termux && m == Method::Cargo {
        Method::Binary
    } else {
        m
    }
}

pub fn validate(cfg: &Config) -> Result<()> {
    let exe = std::env::current_exe()?;
    let m = method_of(&exe);
    if matches!(m, Method::Binary | Method::Cargo) && repo_name(cfg.update_repo.as_deref()).is_none() {
        bail!(
            "repo rilis belum disetel. Isi `update_repo = \"user/karsa\"` di {} atau set KARSA_REPO",
            crate::config::home().join("config.toml").display()
        );
    }
    Ok(())
}

/// Versi rilis terbaru di GitHub; `None` bila tidak bisa dicek.
pub fn latest_version(cfg_repo: Option<&str>) -> Option<String> {
    let repo = repo_name(cfg_repo)?;
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let out = Command::new(if cfg!(windows) { "curl.exe" } else { "curl" })
        .args(["-fsSLI", "--max-time", "10", "-o", null, "-w", "%{url_effective}"])
        .arg(format!("https://github.com/{repo}/releases/latest"))
        .stdin(Stdio::null())
        .output()
        .ok()?;
    let url = String::from_utf8(out.stdout).ok()?;
    let (_, tag) = url.trim().split_once("/releases/tag/")?;
    Some(tag.trim_start_matches('v').to_string())
}

pub fn is_newer(latest: &str, current: &str) -> bool {
    let parts = |v: &str| -> Vec<u64> {
        v.split(['.', '-', '+'])
            .take(3)
            .map(|x| x.parse().unwrap_or(0))
            .collect()
    };
    parts(latest) > parts(current)
}

type CommandSpec = (String, Vec<String>, Vec<(String, String)>);

fn command_for(m: Method, exe: &Path, cfg: &Config) -> Result<CommandSpec> {
    let plain = |p: &str, a: &[&str]| (p.to_string(), a.iter().map(|s| s.to_string()).collect(), Vec::new());
    match m {
        Method::Npm => Ok(plain("npm", &["install", "-g", "karsa-cli@latest"])),
        Method::Pipx => Ok(plain("pipx", &["upgrade", "karsa-cli"])),
        Method::Pip => Ok(plain(
            if cfg!(windows) { "python" } else { "python3" },
            &["-m", "pip", "install", "--upgrade", "karsa-cli"],
        )),
        Method::Cargo => {
            let r = repo_name(cfg.update_repo.as_deref()).unwrap();
            let mut spec: CommandSpec = plain(
                "cargo",
                &[
                    "install",
                    "--locked",
                    "--force",
                    "--git",
                    &format!("https://github.com/{r}"),
                    "karsa",
                ],
            );
            spec.2.push(("KARSA_DEFAULT_REPO".into(), r));
            Ok(spec)
        }
        Method::Binary => {
            let r = repo_name(cfg.update_repo.as_deref()).unwrap();
            let mut env = vec![
                ("KARSA_VERSION".into(), "latest".into()),
                // Tanpa ini installer memakai placeholder OWNER/karsa dan update gagal.
                ("KARSA_REPO".into(), r.clone()),
            ];
            if let Some(d) = exe.parent() {
                env.push(("KARSA_INSTALL_DIR".into(), d.display().to_string()));
            }
            if cfg!(windows) {
                let url = format!("https://raw.githubusercontent.com/{r}/main/install.ps1");
                let script = format!("$ErrorActionPreference='Stop'; $p=Join-Path $env:TEMP 'karsa-install.ps1'; Invoke-WebRequest -UseBasicParsing '{url}' -OutFile $p; & $p; Remove-Item $p -Force");
                Ok((
                    "powershell".into(),
                    vec![
                        "-NoLogo".into(),
                        "-NoProfile".into(),
                        "-ExecutionPolicy".into(),
                        "Bypass".into(),
                        "-Command".into(),
                        script,
                    ],
                    env,
                ))
            } else {
                let url = format!("https://raw.githubusercontent.com/{r}/main/install.sh");
                let script = format!(
                    "t=$(mktemp) || exit 1; trap 'rm -f \"$t\"' EXIT; curl -fsSL '{url}' -o \"$t\" && sh \"$t\""
                );
                Ok(("sh".into(), vec!["-c".into(), script], env))
            }
        }
    }
}

pub fn run_after_exit(req: UpdateRequest) -> Result<()> {
    let cfg = Config {
        update_repo: req.repo,
        ..Config::load()?
    };
    let exe = std::env::current_exe()?;
    let termux = std::env::var_os("TERMUX_VERSION").is_some();
    let method = update_method(method_of(&exe), termux);
    let (program, args, env) = command_for(method, &exe, &cfg)?;
    println!("\nMemperbarui Karsa…\nUpdater mulai setelah proses Karsa keluar.");
    #[cfg(unix)]
    {
        let mut c = Command::new("sh");
        c.arg("-c")
            .arg("p=\"$1\"; shift; while kill -0 \"$p\" 2>/dev/null; do sleep 0.2; done; \"$@\"; s=$?; if [ $s -eq 0 ]; then echo 'Update Karsa selesai. Jalankan karsa.'; else echo \"Update gagal ($s).\" >&2; fi; exit $s")
            .arg("karsa-update").arg(std::process::id().to_string()).arg(program).args(args)
            .stdin(Stdio::null()).stdout(Stdio::inherit()).stderr(Stdio::inherit());
        for (k, v) in env {
            c.env(k, v);
        }
        c.spawn()?;
    }
    #[cfg(windows)]
    {
        let q = |s: &str| format!("'{}'", s.replace('\'', "''"));
        let list = args.iter().map(|a| q(a)).collect::<Vec<_>>().join(",");
        let path: std::path::PathBuf = std::env::temp_dir().join(format!("karsa-update-{}.ps1", std::process::id()));
        let body = format!("$ErrorActionPreference='Continue'\ntry {{ Wait-Process -Id {} -ErrorAction SilentlyContinue }} catch {{}}\n& {} @({})\n$s=$LASTEXITCODE\nif($s -eq 0){{Write-Host 'Update Karsa selesai. Jalankan karsa.'}}else{{Write-Host \"Update gagal $s\"}}\nRemove-Item $PSCommandPath -Force -ErrorAction SilentlyContinue\nexit $s\n", std::process::id(), q(&program), list);
        std::fs::write(&path, body)?;
        let mut c = Command::new("powershell");
        c.args(["-NoLogo", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&path)
            .stdin(Stdio::null())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit());
        for (k, v) in env {
            c.env(k, v);
        }
        c.spawn()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_versions() {
        assert!(is_newer("0.10.0", "0.9.9"));
        assert!(!is_newer("0.4.0", "0.4.0"));
        assert!(!is_newer("0.3.0", "0.4.0"));
    }

    #[test]
    fn binary_update_passes_repo_to_installer() {
        let cfg = Config {
            update_repo: Some("user/karsa".into()),
            ..Config::default()
        };
        let (_, _, env) = command_for(Method::Binary, Path::new("/x/karsa"), &cfg).unwrap();
        assert!(env.contains(&("KARSA_REPO".into(), "user/karsa".into())));
        assert_ne!(repo_name(Some("OWNER/karsa")).as_deref(), Some("OWNER/karsa"));
    }

    #[test]
    fn repo_is_always_known_and_termux_updates_through_installer() {
        let fallback = env!("CARGO_PKG_REPOSITORY").strip_prefix("https://github.com/");
        if option_env!("KARSA_DEFAULT_REPO").is_none() && std::env::var("KARSA_REPO").is_err() {
            assert_eq!(repo_name(None).as_deref(), fallback);
            assert_eq!(repo_name(Some("OWNER/karsa")).as_deref(), fallback);
        }
        assert_eq!(update_method(Method::Cargo, true), Method::Binary);
        assert_eq!(update_method(Method::Cargo, false), Method::Cargo);
    }

    #[test]
    fn detects_known_install_methods() {
        assert_eq!(method_of(Path::new("/usr/local/bin/karsa")), Method::Binary);
        assert_eq!(
            method_of(Path::new("/usr/lib/node_modules/karsa-cli/x/karsa")),
            Method::Npm
        );
        assert_eq!(
            method_of(Path::new("/home/a/.local/pipx/venvs/karsa/bin/karsa")),
            Method::Pipx
        );
    }
}
