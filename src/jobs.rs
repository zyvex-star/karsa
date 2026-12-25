use std::{
    collections::BTreeMap,
    io::{BufRead, BufReader},
    path::Path,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
};

struct Job {
    id: u64,
    command: String,
    pid: u32,
    status: Arc<Mutex<String>>,
    output: Arc<Mutex<String>>,
}

#[derive(Clone, Default)]
pub struct JobManager {
    jobs: Arc<Mutex<BTreeMap<u64, Job>>>,
    next: Arc<AtomicU64>,
}

fn push_output(buf: &Arc<Mutex<String>>, line: &str) {
    if let Ok(mut s) = buf.lock() {
        s.push_str(line);
        s.push('\n');
        if s.len() > 200_000 {
            let mut cut = s.len() - 150_000;
            while !s.is_char_boundary(cut) {
                cut += 1;
            }
            s.drain(..cut);
        }
    }
}

fn reader_thread<R: std::io::Read + Send + 'static>(r: R, out: Arc<Mutex<String>>) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        for l in BufReader::new(r).lines().map_while(Result::ok) {
            push_output(&out, &l);
        }
    })
}

impl JobManager {
    pub fn start(&self, command: &str, cwd: &Path) -> anyhow::Result<u64> {
        let mut cmd = if cfg!(windows) {
            let mut c = Command::new("powershell");
            c.args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command", command]);
            c
        } else {
            let mut c = Command::new("sh");
            c.args(["-c", command]);
            c
        };
        cmd.current_dir(cwd)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0000_0200);
        }
        let mut child = cmd.spawn()?;
        let pid = child.id();
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let status = Arc::new(Mutex::new("running".to_string()));
        let output = Arc::new(Mutex::new(String::new()));
        let t1 = reader_thread(child.stdout.take().unwrap(), output.clone());
        let t2 = reader_thread(child.stderr.take().unwrap(), output.clone());
        let st = status.clone();
        std::thread::spawn(move || {
            let result = child.wait();
            let label = match result {
                Ok(s) if s.success() => "selesai (0)".into(),
                Ok(s) => format!("keluar ({})", s.code().unwrap_or(-1)),
                Err(e) => format!("error: {e}"),
            };
            if let Ok(mut s) = st.lock() {
                *s = label;
            }
            let _ = t1.join();
            let _ = t2.join();
        });
        let job = Job {
            id,
            command: command.to_string(),
            pid,
            status,
            output,
        };
        self.jobs
            .lock()
            .map_err(|_| anyhow::anyhow!("lock jobs rusak"))?
            .insert(id, job);
        Ok(id)
    }

    pub fn list(&self) -> String {
        let Ok(jobs) = self.jobs.lock() else {
            return "gagal membaca daftar jobs".into();
        };
        if jobs.is_empty() {
            return "tidak ada proses background pada sesi ini".into();
        }
        jobs.values()
            .rev()
            .map(|j| {
                let st = j.status.lock().map(|s| s.clone()).unwrap_or_else(|_| "?".into());
                format!(
                    "[{}] {} · pid {} · {}",
                    j.id,
                    st,
                    j.pid,
                    j.command.chars().take(90).collect::<String>()
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    pub fn logs(&self, id: u64) -> Option<String> {
        let jobs = self.jobs.lock().ok()?;
        let j = jobs.get(&id)?;
        let st = j.status.lock().map(|s| s.clone()).unwrap_or_default();
        let out = j.output.lock().map(|s| s.clone()).unwrap_or_default();
        Some(format!(
            "Job #{id} · status: {st} · {}\n\n{}",
            j.command,
            if out.trim().is_empty() {
                "(belum ada output)"
            } else {
                out.trim_end()
            }
        ))
    }

    pub fn kill(&self, id: u64) -> anyhow::Result<String> {
        let (pid, status) = {
            let jobs = self.jobs.lock().map_err(|_| anyhow::anyhow!("lock jobs"))?;
            let j = jobs
                .get(&id)
                .ok_or_else(|| anyhow::anyhow!("job #{id} tidak ditemukan"))?;
            (j.pid, j.status.clone())
        };
        if status.lock().map(|s| s.as_str() != "running").unwrap_or(false) {
            return Ok(format!("job #{id} sudah tidak berjalan"));
        }
        kill_tree(pid);
        if let Ok(mut s) = status.lock() {
            *s = "dihentikan".into();
        }
        Ok(format!("sinyal henti dikirim ke job #{id} (pid {pid})"))
    }

    pub fn stop_all(&self) {
        let ids: Vec<u64> = self
            .jobs
            .lock()
            .map(|j| j.keys().copied().collect())
            .unwrap_or_default();
        for id in ids {
            let _ = self.kill(id);
        }
    }
}

#[cfg(unix)]
fn kill_tree(pid: u32) {
    unsafe {
        libc::kill(-(pid as i32), libc::SIGKILL);
        libc::kill(pid as i32, libc::SIGKILL);
    }
}
#[cfg(windows)]
fn kill_tree(pid: u32) {
    let _ = Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdout(Stdio::null())
        .status();
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    #[test]
    #[cfg(unix)]
    fn background_output_is_captured_and_jobs_can_stop() {
        let jm = JobManager::default();
        let dir = std::env::temp_dir();
        let id = jm.start("printf 'halo-jobs\\n'", &dir).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(jm.logs(id).unwrap().contains("halo-jobs"));
        let long_id = jm.start("sleep 20", &dir).unwrap();
        jm.kill(long_id).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(150));
        assert!(!jm.logs(long_id).unwrap().contains("status: running"));
    }
}
