use crate::app::AppEvent;
use anyhow::{anyhow, Result};
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::{Arc, Mutex},
};
use tokio::sync::mpsc;

const PY_FILES: &[(&str, &str)] = &[
    ("__init__.py", include_str!("../python/karsa_agent/__init__.py")),
    ("__main__.py", include_str!("../python/karsa_agent/__main__.py")),
    ("agent.py", include_str!("../python/karsa_agent/agent.py")),
];

pub struct AgentHandle {
    stdin: Arc<Mutex<ChildStdin>>,
    child: Arc<Mutex<Child>>,
}

fn python_runtime_dir() -> Result<PathBuf> {
    let root = crate::config::home().join("runtime").join(env!("CARGO_PKG_VERSION"));
    let pkg = root.join("karsa_agent");
    std::fs::create_dir_all(&pkg)?;
    for (name, body) in PY_FILES {
        let p = pkg.join(name);
        if std::fs::read_to_string(&p).ok().as_deref() != Some(*body) {
            std::fs::write(p, body)?;
        }
    }
    Ok(root)
}

fn find_python() -> Result<String> {
    if let Ok(p) = std::env::var("KARSA_PYTHON") {
        if !p.trim().is_empty() {
            return Ok(p);
        }
    }
    for candidate in ["python3", "python"] {
        if Command::new(candidate)
            .arg("-c")
            .arg("import sys;sys.exit(0 if sys.version_info>=(3,9) else 1)")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return Ok(candidate.to_string());
        }
    }
    Err(anyhow!(
        "Python 3.9+ tidak ditemukan; pasang python3 atau set KARSA_PYTHON"
    ))
}

impl AgentHandle {
    pub fn spawn(cwd: &Path, tx: mpsc::UnboundedSender<AppEvent>) -> Result<Self> {
        let py = find_python()?;
        let runtime = python_runtime_dir()?;
        let pythonpath = match std::env::var("PYTHONPATH") {
            Ok(old) if !old.is_empty() => {
                format!("{}{}{}", runtime.display(), if cfg!(windows) { ";" } else { ":" }, old)
            }
            _ => runtime.display().to_string(),
        };
        let mut child = Command::new(py)
            .args(["-u", "-m", "karsa_agent"])
            .current_dir(cwd)
            .env("PYTHONPATH", pythonpath)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        let mut stderr = BufReader::new(child.stderr.take().unwrap());
        let stdin = child.stdin.take().unwrap();
        let tx_out = tx.clone();
        std::thread::spawn(move || {
            let mut line = String::new();
            loop {
                line.clear();
                match stdout.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {
                        if let Ok(v) = serde_json::from_str::<Value>(&line) {
                            let _ = tx_out.send(AppEvent::Agent(v));
                        }
                    }
                }
            }
            let _ = tx_out.send(AppEvent::AgentExit);
        });
        std::thread::spawn(move || {
            let mut line = String::new();
            loop {
                line.clear();
                match stderr.read_line(&mut line) {
                    Ok(0) | Err(_) => break,
                    Ok(_) => {}
                }
            }
        });
        let handle = Self {
            stdin: Arc::new(Mutex::new(stdin)),
            child: Arc::new(Mutex::new(child)),
        };
        if !handle.send(serde_json::json!({"type":"ping"})) {
            return Err(anyhow!("gagal membuka kanal ke agent Python"));
        }
        Ok(handle)
    }

    pub fn send(&self, value: Value) -> bool {
        let Ok(mut stdin) = self.stdin.lock() else { return false };
        if serde_json::to_writer(&mut *stdin, &value).is_err() {
            return false;
        }
        stdin.write_all(b"\n").is_ok() && stdin.flush().is_ok()
    }

    pub fn shutdown(&self) {
        let _ = self.send(serde_json::json!({"type":"shutdown"}));
        if let Ok(mut child) = self.child.lock() {
            let _ = child.kill();
        }
    }
}
