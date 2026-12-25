use crate::{
    agent::AgentHandle,
    bubble, chat,
    commands::{self, Cmd},
    config::{self, Config},
    jobs::JobManager,
    logo,
    logo::THEMES,
    mention,
    sessions::{self, EntryData, Session},
    skills::{self, Skill},
    snapshots,
    tools::{self, Risk},
    ui, update,
};
use anyhow::Result;
use ratatui::crossterm::{
    event::{
        self, DisableBracketedPaste, DisableMouseCapture, EnableBracketedPaste, EnableMouseCapture, Event, KeyCode,
        KeyEvent, KeyEventKind, KeyModifiers, MouseEvent, MouseEventKind,
    },
    execute,
};
use serde_json::{json, Value};
use std::{collections::HashSet, fs, path::PathBuf, time::Duration};
use tokio::sync::mpsc;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    User,
    Assistant,
    System,
    Error,
    Tool,
}

pub struct Entry {
    pub kind: EntryKind,
    pub title: String,
    pub text: String,
}

impl Entry {
    fn data_kind(&self) -> &'static str {
        match self.kind {
            EntryKind::User => "user",
            EntryKind::Assistant => "assistant",
            EntryKind::System => "system",
            EntryKind::Error => "error",
            EntryKind::Tool => "tool",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PickerKind {
    Provider,
    Model,
    Theme,
    Session,
    Command,
    Bubble,
}

pub struct Item {
    pub label: String,
    pub detail: String,
    pub value: String,
    /// Judul kelompok di picker; kosong = tanpa judul.
    pub group: &'static str,
}

pub struct Picker {
    pub kind: PickerKind,
    pub title: String,
    pub items: Vec<Item>,
    pub filter: String,
    pub selected: usize,
    pub scroll_offset: std::cell::Cell<usize>,
}

impl Picker {
    pub fn visible(&self) -> Vec<&Item> {
        let q = self.filter.to_lowercase();
        self.items
            .iter()
            .filter(|i| {
                q.is_empty()
                    || i.label.to_lowercase().contains(&q)
                    || i.detail.to_lowercase().contains(&q)
                    || i.value.to_lowercase().contains(&q)
                    || i.value.to_lowercase().contains(&q)
            })
            .collect()
    }
}

pub struct KeyInput {
    pub preset: &'static config::ProviderPreset,
    pub value: String,
}

pub struct Permission {
    pub id: String,
    pub name: String,
    pub args: Value,
    pub summary: String,
}

pub enum AppEvent {
    Key(KeyEvent),
    Mouse(MouseEvent),
    Paste(String),
    Tick,
    Agent(Value),
    AgentExit,
    ToolFinished {
        id: String,
        name: String,
        output: String,
        ok: bool,
    },
    LocalOutput(String, bool),
    SkillResult(Result<String, String>),
    UpdateChecked(Option<String>),
}

pub struct App {
    pub cfg: Config,
    pub cwd: PathBuf,
    pub entries: Vec<Entry>,
    pub input: String,
    pub cursor: usize,
    pub scroll: usize,
    pub follow: bool,
    pub plan: bool,
    pub busy: bool,
    pub tick: u64,
    pub picker: Option<Picker>,
    pub key_input: Option<KeyInput>,
    pub permission: Option<Permission>,
    pub slash_sel: usize,
    pub mention: Option<mention::Mention>,
    pub busy_since: Option<std::time::Instant>,
    pub expand_tools: bool,
    /// Foto dari antarmuka web untuk pesan yang sedang dikirim.
    pub pending_images: Vec<String>,
    /// Argumen tool yang sedang jalan, untuk menampilkan isi file yang ditulis.
    tool_args: std::collections::HashMap<String, Value>,
    mention_dismissed: Option<usize>,
    file_cache: Vec<String>,
    pub(crate) slash_offset: std::cell::Cell<usize>,
    pub skills: Vec<Skill>,
    pub session_id: String,
    pub session_title: String,
    pub tool_calls: usize,
    pub notice: Option<(String, bool)>,
    pub should_quit: bool,
    pub update_request: Option<update::UpdateRequest>,
    agent: Option<AgentHandle>,
    events_tx: mpsc::UnboundedSender<AppEvent>,
    messages: Vec<Value>,
    session_created: u64,
    session_allow: HashSet<String>,
    history: Vec<String>,
    history_idx: Option<usize>,
    last_reply: String,
    theme_before_picker: Option<(usize, bool)>,
    prompt_queue: std::collections::VecDeque<String>,
    turn_failed: bool,
    usage_input: u64,
    usage_output: u64,
    usage_requests: u64,
    jobs: JobManager,
}

impl App {
    pub(crate) fn new(
        cfg: Config,
        cwd: PathBuf,
        agent: Option<AgentHandle>,
        tx: mpsc::UnboundedSender<AppEvent>,
        resume: Option<Session>,
        spawn_err: Option<String>,
    ) -> Self {
        let skills = skills::list(&cwd);
        let (session_id, title, created, entries, messages, plan, uin, uout, ureq) = match resume {
            Some(s) => (
                s.id,
                s.title,
                s.created,
                s.entries.into_iter().map(entry_from_data).collect(),
                s.messages,
                s.plan,
                s.usage_input,
                s.usage_output,
                s.usage_requests,
            ),
            None => (
                sessions::new_id(),
                String::new(),
                sessions::now(),
                Vec::new(),
                Vec::new(),
                false,
                0,
                0,
                0,
            ),
        };
        Self {
            cfg,
            cwd,
            entries,
            input: String::new(),
            cursor: 0,
            scroll: 0,
            follow: true,
            plan,
            busy: false,
            tick: 0,
            picker: None,
            key_input: None,
            permission: None,
            slash_sel: 0,
            mention: None,
            busy_since: None,
            expand_tools: false,
            pending_images: Vec::new(),
            tool_args: Default::default(),
            mention_dismissed: None,
            file_cache: Vec::new(),
            slash_offset: std::cell::Cell::new(0),
            skills,
            session_id,
            session_title: title,
            tool_calls: 0,
            notice: spawn_err.map(|e| (e, true)),
            should_quit: false,
            update_request: None,
            agent,
            events_tx: tx,
            messages,
            session_created: created,
            session_allow: HashSet::new(),
            history: Vec::new(),
            history_idx: None,
            last_reply: String::new(),
            theme_before_picker: None,
            prompt_queue: std::collections::VecDeque::new(),
            turn_failed: false,
            usage_input: uin,
            usage_output: uout,
            usage_requests: ureq,
            jobs: JobManager::default(),
        }
    }

    pub fn theme(&self) -> logo::Theme {
        if self.cfg.use_custom_theme {
            if let Some(c) = &self.cfg.custom_theme {
                if let (Some(accent), Some(second), Some(bg), Some(panel)) = (
                    logo::hex_color(&c.accent),
                    logo::hex_color(&c.second),
                    logo::hex_color(&c.bg),
                    logo::hex_color(&c.panel),
                ) {
                    return logo::Theme {
                        name: "Custom",
                        accent,
                        second,
                        bg,
                        panel,
                    };
                }
            }
        }
        THEMES[self.cfg.theme % THEMES.len()]
    }
    pub fn provider_name(&self) -> &str {
        config::preset(&self.cfg.provider).map(|p| p.name).unwrap_or("Custom")
    }
    pub fn has_content(&self) -> bool {
        self.entries.iter().any(|e| e.kind == EntryKind::User)
    }

    pub fn slash_matches(&self) -> Vec<&'static Cmd> {
        if self.input.starts_with('/') && self.picker.is_none() && self.key_input.is_none() && self.permission.is_none()
        {
            commands::matches(&self.input[1..])
        } else {
            Vec::new()
        }
    }

    fn sys(&mut self, s: impl Into<String>) {
        self.entries.push(Entry {
            kind: EntryKind::System,
            title: String::new(),
            text: s.into(),
        });
    }
    fn err(&mut self, s: impl Into<String>) {
        self.entries.push(Entry {
            kind: EntryKind::Error,
            title: String::new(),
            text: s.into(),
        });
    }

    pub fn on_event(&mut self, ev: AppEvent) {
        self.handle_event(ev);
        if !self.busy {
            self.busy_since = None;
        } else if self.busy_since.is_none() {
            self.busy_since = Some(std::time::Instant::now());
        }
    }

    fn handle_event(&mut self, ev: AppEvent) {
        match ev {
            AppEvent::Key(k) => {
                if k.kind == KeyEventKind::Press {
                    self.on_key(k);
                    self.sync_mention();
                }
            }
            AppEvent::Mouse(m) => self.on_mouse(m),
            AppEvent::Paste(s) => {
                // API key yang di-paste harus masuk ke kotak rahasia, bukan ke chat.
                if let Some(ki) = self.key_input.as_mut() {
                    ki.value.push_str(s.trim());
                } else if let Some(p) = self.picker.as_mut() {
                    p.filter.push_str(s.trim());
                    p.selected = 0;
                    p.scroll_offset.set(0);
                } else if self.permission.is_none() {
                    self.insert_str(&s.replace("\r\n", "\n").replace('\r', "\n"));
                    self.sync_mention();
                }
            }
            AppEvent::Tick => self.tick += 1,
            AppEvent::Agent(v) => self.on_agent(v),

            AppEvent::AgentExit => {
                if !self.should_quit {
                    self.busy = false;
                    self.sys("proses agent berhenti. Restart Karsa bila perlu.");
                }
            }
            AppEvent::ToolFinished { id, name, output, ok } => {
                let args = self.tool_args.remove(&id).unwrap_or_default();
                let shown = if ok {
                    with_code(&name, &args, &output)
                } else {
                    output.clone()
                };
                if id.starts_with("local:") && !matches!(name.as_str(), "read_file" | "write_file" | "edit_file") {
                    self.sys(output);
                } else {
                    self.entries.push(Entry {
                        kind: if ok { EntryKind::Tool } else { EntryKind::Error },
                        title: format!("⚙ {name}"),
                        text: shown,
                    });
                    if !id.starts_with("local:") {
                        self.send_agent(json!({"type":"tool_result", "id":id, "result":output}));
                    }
                }
            }
            AppEvent::LocalOutput(s, true) => self.sys(s),
            AppEvent::LocalOutput(s, false) => self.err(s),
            AppEvent::SkillResult(Ok(names)) => {
                self.skills = skills::list(&self.cwd);
                self.sys(format!(
                    "skill terpasang: {names}. Sesi lain yang sedang terbuka: /reload-skills"
                ));
            }
            AppEvent::UpdateChecked(latest) => {
                let current = env!("CARGO_PKG_VERSION");
                match latest {
                    Some(v) if !update::is_newer(&v, current) => {
                        self.sys(format!("Karsa {current} sudah versi terbaru. Paksa: /update force"))
                    }
                    _ if self.busy => self.sys("agent sedang bekerja; jalankan /update lagi setelah selesai"),
                    _ => self.begin_update(),
                }
            }
            AppEvent::SkillResult(Err(e)) => self.err(format!("gagal memasang skill: {e}")),
        }
    }

    fn on_agent(&mut self, v: Value) {
        match v.get("type").and_then(Value::as_str).unwrap_or("") {
            "ready" => {}
            "assistant" => {
                let text = v.get("text").and_then(Value::as_str).unwrap_or("").to_string();
                self.last_reply = text.clone();
                self.entries.push(Entry {
                    kind: EntryKind::Assistant,
                    title: String::new(),
                    text,
                });
            }
            "turn_error" => {
                self.turn_failed = true;
                let e = v.get("error").and_then(Value::as_str).unwrap_or("error tidak dikenal");
                self.err(format!("agent: {e}"));
            }
            "turn_done" => {
                self.update_usage(v.get("usage"));
                self.busy = false;
                if let Some(m) = v.get("messages").and_then(Value::as_array) {
                    self.messages = m.clone();
                }
                self.save_session();
                if let Some(secs) = self.busy_since.map(|t| t.elapsed().as_secs()).filter(|s| *s >= 5) {
                    self.sys(format!("selesai dalam {}", chat::duration(secs)));
                }
                if self.prompt_queue.is_empty() || self.turn_failed {
                    self.notify(if self.turn_failed {
                        "Agent berhenti karena error"
                    } else {
                        "Tugas selesai"
                    });
                }
                if !self.turn_failed {
                    if let Some(next) = self.prompt_queue.pop_front() {
                        let left = self.prompt_queue.len();
                        self.sys(format!("melanjutkan antrean otomatis (sisa {left})"));
                        self.send_text(next);
                    }
                } else if !self.prompt_queue.is_empty() {
                    self.sys(format!("antrean dijeda karena giliran terakhir error ({} menunggu). Gunakan /queue-list atau /queue-clear.", self.prompt_queue.len()));
                }
            }
            "compact_done" => {
                self.update_usage(v.get("usage"));
                self.busy = false;
                if let Some(m) = v.get("messages").and_then(Value::as_array) {
                    self.messages = m.clone();
                }
                self.sys(v.get("text").and_then(Value::as_str).unwrap_or("Konteks diringkas."));
            }
            "models_result" => {
                if v.get("provider").and_then(Value::as_str).unwrap_or("") != self.cfg.provider {
                    return;
                }
                let models: Vec<String> = v
                    .get("models")
                    .and_then(Value::as_array)
                    .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                    .unwrap_or_default();
                let err = v.get("error").and_then(Value::as_str).unwrap_or("");
                if !models.is_empty() {
                    let selected = models.iter().position(|m| m == &self.cfg.model).unwrap_or(0);
                    let count = models.len();
                    let items = models
                        .into_iter()
                        .map(|m| Item {
                            label: m.clone(),
                            detail: "live dari server".into(),
                            value: m,
                            group: "",
                        })
                        .collect();
                    if let Some(p) = self.picker.as_mut().filter(|p| p.kind == PickerKind::Model) {
                        p.items = items;
                        p.selected = selected;
                        p.filter.clear();
                        p.scroll_offset.set(0);
                    }
                    self.sys(format!(
                        "daftar model diperbarui dari server ({count} model). Ketik /models untuk memilih."
                    ));
                } else if !err.is_empty() {
                    self.sys(format!("model live tidak tersedia, memakai daftar bawaan ({err})"));
                }
            }
            "fetch_result" => {
                let ok = v.get("ok").and_then(Value::as_bool).unwrap_or(false);
                let text = if ok {
                    format!(
                        "URL: {}\n\n{}",
                        v.get("url").and_then(Value::as_str).unwrap_or(""),
                        v.get("text").and_then(Value::as_str).unwrap_or("")
                    )
                } else {
                    format!(
                        "fetch {} gagal: {}",
                        v.get("url").and_then(Value::as_str).unwrap_or(""),
                        v.get("error").and_then(Value::as_str).unwrap_or("error")
                    )
                };
                self.entries.push(Entry {
                    kind: if ok { EntryKind::Tool } else { EntryKind::Error },
                    title: "fetch".into(),
                    text,
                });
            }
            "tool_call" => self.handle_tool_call(&v),
            _ => {}
        }
    }

    fn handle_tool_call(&mut self, v: &Value) {
        let id = v.get("id").and_then(Value::as_str).unwrap_or("").to_string();
        let name = v.get("name").and_then(Value::as_str).unwrap_or("").to_string();
        let args = v.get("args").cloned().unwrap_or(Value::Null);
        self.tool_calls += 1;
        let risk = tools::classify(&name, &args);
        let custom_deny = self.cfg.deny_rules.iter().any(|r| tools::rule_matches(r, &name, &args));
        if risk == Risk::Denied || custom_deny {
            let msg = if custom_deny {
                "Ditolak oleh aturan /deny pengguna."
            } else {
                "Ditolak oleh policy keamanan bawaan Karsa."
            }
            .to_string();
            self.entries.push(Entry {
                kind: EntryKind::Error,
                title: format!("⚙ {name}"),
                text: msg.clone(),
            });
            self.send_agent(json!({"type":"tool_result","id":id,"result":msg}));
            return;
        }
        if self.plan && risk != Risk::Auto {
            let msg = "Ditolak: mode PLAN bersifat read-only. Aturan /allow tidak mengalahkan mode PLAN.".to_string();
            self.entries.push(Entry {
                kind: EntryKind::Error,
                title: format!("⚙ {name}"),
                text: msg.clone(),
            });
            self.send_agent(json!({"type":"tool_result","id":id,"result":msg}));
            return;
        }
        let custom_allow = self
            .cfg
            .allow_rules
            .iter()
            .any(|r| tools::rule_matches(r, &name, &args));
        let automatic = custom_allow
            || risk == Risk::Auto
            || (risk == Risk::Edit && self.cfg.auto_edit)
            || self.session_allow.contains(&name);
        if automatic {
            self.start_tool(id, name, args);
        } else {
            self.notify("Menunggu izinmu");
            let summary = tools::summary(&name, &args);
            self.permission = Some(Permission {
                id,
                name,
                summary,
                args,
            });
        }
    }

    fn start_tool(&mut self, id: String, name: String, args: Value) {
        self.permission = None;
        if tools::classify(&name, &args) != Risk::Auto {
            self.auto_snapshot(&name);
        }
        self.tool_args.insert(id.clone(), args.clone());
        let tx = self.events_tx.clone();
        let cwd = self.cwd.clone();
        tokio::spawn(async move {
            let (output, ok) = tools::execute(name.clone(), args, cwd).await;
            let _ = tx.send(AppEvent::ToolFinished { id, name, output, ok });
        });
    }

    fn session_state_rpc(&self) -> Value {
        json!({"type":"session.set","messages":self.messages,"usage":{"input":self.usage_input,"output":self.usage_output,"requests":self.usage_requests}})
    }

    fn update_usage(&mut self, u: Option<&Value>) {
        if let Some(u) = u {
            if let Some(n) = u.get("input").and_then(Value::as_u64) {
                self.usage_input = n;
            }
            if let Some(n) = u.get("output").and_then(Value::as_u64) {
                self.usage_output = n;
            }
            if let Some(n) = u.get("requests").and_then(Value::as_u64) {
                self.usage_requests = n;
            }
        }
    }

    fn auto_snapshot(&mut self, label: &str) {
        match snapshots::create(&self.cwd, &self.session_id, &format!("auto-{label}")) {
            Ok(cp) => {
                self.notice = Some((
                    format!(
                        "checkpoint otomatis {} ({} file)",
                        cp.id.chars().take(10).collect::<String>(),
                        cp.file_count
                    ),
                    false,
                ))
            }
            Err(e) => self.notice = Some((format!("checkpoint otomatis dilewati: {e}"), true)),
        }
    }

    fn send_agent(&self, v: Value) -> bool {
        self.agent.as_ref().map(|a| a.send(v)).unwrap_or(false)
    }

    fn llm_params(&self) -> Value {
        let p = config::preset(&self.cfg.provider);
        let kind = p
            .map(|x| match x.kind {
                config::ProviderKind::Mock => "mock",
                config::ProviderKind::OpenAi => "openai",
                config::ProviderKind::Anthropic => "anthropic",
            })
            .unwrap_or("openai");
        json!({
            "provider_kind": kind, "base_url": self.cfg.effective_base_url(), "model": self.cfg.model,
            "api_key": self.cfg.api_key().unwrap_or_default(), "temperature": self.cfg.temperature,
            "max_tool_turns": self.cfg.max_tool_turns.clamp(1, 100), "system": self.system_prompt(),
        })
    }

    fn system_prompt(&self) -> String {
        format!(
            "Kamu adalah Karsa, AI coding agent yang cermat dan ringkas. Working directory: {}. Mode: {}. \
             Gunakan tools untuk membaca keadaan nyata sebelum mengubah kode. Jangan mengarang hasil test. \
             Ikuti instruksi AGENTS.md bila ada. Setelah selesai jelaskan ringkas perubahan dan verifikasi.",
            self.cwd.display(),
            if self.plan { "PLAN (read-only)" } else { "BUILD" }
        )
    }

    fn send_text(&mut self, raw: String) {
        if self.busy {
            self.sys("tunggu agent menyelesaikan giliran sebelumnya (Esc untuk batal)");
            return;
        }
        if raw.trim().is_empty() {
            return;
        }
        if self.agent.is_none() {
            self.err("agent Python tidak aktif; cek /doctor");
            return;
        }
        let mut enriched = raw.clone();
        let mut used_skills: Vec<String> = Vec::new();
        for token in raw.split_whitespace().filter(|t| t.starts_with('@')) {
            // Titik di depan dipertahankan untuk file seperti .gitignore.
            let name = token
                .trim_start_matches('@')
                .trim_end_matches([',', '.', ')', '(', ':', '?', '!']);
            if name.is_empty() {
                continue;
            }
            if self.skills.iter().any(|s| s.name == name) {
                for (skill, body) in skills::with_references(name, &self.skills) {
                    enriched.push_str(&format!("\n\n[Isi skill @{skill}]\n{body}"));
                    used_skills.push(skill);
                }
            } else {
                let p = self.cwd.join(name);
                if p.is_file() {
                    if let Ok(body) = fs::read_to_string(p) {
                        let excerpt: String = body.chars().take(20000).collect();
                        enriched.push_str(&format!("\n\n[Isi file @{name}]\n{excerpt}"));
                    }
                }
            }
        }
        if self.session_title.is_empty() {
            self.session_title = raw.chars().take(54).collect();
        }
        self.entries.push(Entry {
            kind: EntryKind::User,
            title: String::new(),
            text: raw.clone(),
        });
        self.history.push(raw);
        if !used_skills.is_empty() {
            enriched.push_str("\n\n[Catatan Karsa] Tidak ada tool `Skill`. Skill yang dirujuk sudah disertakan di atas; ikuti langsung instruksinya.");
            self.sys(format!("skill dipakai: {}", used_skills.join(" → ")));
        }
        self.history_idx = None;
        self.follow = true;
        self.turn_failed = false;
        self.busy = true;
        let images = std::mem::take(&mut self.pending_images);
        if !images.is_empty() {
            if let Some(e) = self.entries.iter_mut().rev().find(|e| e.kind == EntryKind::User) {
                e.text.push_str(&format!("\n📷 {} foto", images.len()));
            }
        }
        let mut p = self.llm_params();
        if let Some(obj) = p.as_object_mut() {
            obj.insert("type".into(), json!("chat.send"));
            obj.insert("text".into(), json!(enriched));
            obj.insert("images".into(), json!(images));
        }
        if !self.send_agent(p) {
            self.busy = false;
            self.err("gagal mengirim pesan ke agent Python");
        }
    }

    fn on_key(&mut self, k: KeyEvent) {
        if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
            if self.busy || self.permission.is_some() {
                self.cancel_current();
            } else {
                self.should_quit = true;
            }
            return;
        }
        let idle = self.picker.is_none() && self.key_input.is_none() && self.permission.is_none();
        if idle && k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('k') {
            self.open_menu();
            return;
        }
        if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('o') {
            self.expand_tools = !self.expand_tools;
            return;
        }
        if self.permission.is_some() {
            match k.code {
                KeyCode::Char('y') | KeyCode::Char('Y') => {
                    if let Some(p) = self.permission.take() {
                        self.start_tool(p.id, p.name, p.args);
                    }
                }
                KeyCode::Char('a') | KeyCode::Char('A') => {
                    if let Some(p) = self.permission.take() {
                        self.session_allow.insert(p.name.clone());
                        self.start_tool(p.id, p.name, p.args);
                    }
                }
                KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
                    if let Some(p) = self.permission.take() {
                        let msg = "Tool ditolak oleh pengguna.".to_string();
                        self.err(format!("ditolak: {}", p.summary));
                        self.send_agent(json!({"type":"tool_result","id":p.id,"result":msg}));
                    }
                }
                _ => {}
            }
            return;
        }
        if self.key_input.is_some() {
            match k.code {
                KeyCode::Esc => self.key_input = None,
                KeyCode::Enter => self.finish_key_input(),
                KeyCode::Backspace => {
                    if let Some(ki) = self.key_input.as_mut() {
                        ki.value.pop();
                    }
                }
                KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::CONTROL) => {
                    if let Some(ki) = self.key_input.as_mut() {
                        ki.value.push(c);
                    }
                }
                _ => {}
            }
            return;
        }
        if self.picker.is_some() {
            match k.code {
                KeyCode::Esc => {
                    if let Some((idx, custom)) = self.theme_before_picker.take() {
                        self.cfg.theme = idx;
                        self.cfg.use_custom_theme = custom;
                    }
                    self.picker = None;
                }
                KeyCode::Up => {
                    if let Some(p) = self.picker.as_mut() {
                        p.selected = p.selected.saturating_sub(1);
                    }
                }
                KeyCode::Down => {
                    if let Some(p) = self.picker.as_mut() {
                        let n = p.visible().len();
                        if p.selected + 1 < n {
                            p.selected += 1;
                        }
                    }
                }
                KeyCode::PageUp => {
                    if let Some(p) = self.picker.as_mut() {
                        p.selected = p.selected.saturating_sub(5);
                    }
                }
                KeyCode::PageDown => {
                    if let Some(p) = self.picker.as_mut() {
                        let n = p.visible().len();
                        p.selected = (p.selected + 5).min(n.saturating_sub(1));
                    }
                }
                KeyCode::Backspace => {
                    if let Some(p) = self.picker.as_mut() {
                        p.filter.pop();
                        p.selected = 0;
                        p.scroll_offset.set(0);
                    }
                }
                KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::CONTROL) => {
                    if let Some(p) = self.picker.as_mut() {
                        p.filter.push(c);
                        p.selected = 0;
                        p.scroll_offset.set(0);
                    }
                }
                KeyCode::Enter => self.choose_picker(),
                _ => {}
            }
            self.preview_picker_theme();
            return;
        }

        if self.mention_key(k.code) {
            return;
        }
        let palette = self.input.starts_with('/');
        match k.code {
            KeyCode::Esc => {
                if self.busy {
                    self.cancel_current();
                } else if self.input.starts_with('/') {
                    self.input.clear();
                    self.cursor = 0;
                }
            }
            KeyCode::Tab => {
                if self.plan && !palette {
                    self.plan = false;
                } else if palette {
                    let m = self.slash_matches();
                    if let Some(c) = m.get(self.slash_sel.min(m.len().saturating_sub(1))) {
                        if commands::needs_args(c.name) {
                            self.set_input(format!("/{} ", c.name));
                        } else {
                            self.set_input(format!("/{}", c.name));
                        }
                    }
                } else {
                    self.plan = !self.plan;
                }
            }
            KeyCode::Up => {
                if palette {
                    self.slash_sel = self.slash_sel.saturating_sub(1);
                } else if !self.history.is_empty() {
                    let i = self.history_idx.unwrap_or(self.history.len()).saturating_sub(1);
                    self.history_idx = Some(i);
                    self.set_input(self.history[i].clone());
                    self.mute_mention();
                }
            }
            KeyCode::Down => {
                if palette {
                    let n = self.slash_matches().len();
                    if self.slash_sel + 1 < n {
                        self.slash_sel += 1;
                    }
                } else if let Some(i) = self.history_idx {
                    if i + 1 < self.history.len() {
                        self.history_idx = Some(i + 1);
                        self.set_input(self.history[i + 1].clone());
                        self.mute_mention();
                    } else {
                        self.history_idx = None;
                        self.set_input(String::new());
                    }
                }
            }
            KeyCode::Enter => {
                let palette_cmd = if self.input.starts_with('/') && !self.input[1..].contains(char::is_whitespace) {
                    let m = self.slash_matches();
                    m.get(self.slash_sel.min(m.len().saturating_sub(1))).map(|c| c.name)
                } else {
                    None
                };
                if let Some(name) = palette_cmd {
                    if commands::needs_args(name) {
                        self.set_input(format!("/{name} "));
                    } else {
                        self.set_input(String::new());
                        self.run_command(name);
                    }
                } else {
                    let s = self.input.trim().to_string();
                    if !s.is_empty() {
                        self.set_input(String::new());
                        self.run_line(s);
                    }
                }
            }
            KeyCode::Backspace => self.backspace(),
            KeyCode::Delete => {
                let idx = self.char_to_byte(self.cursor + 1);
                if self.cursor < self.input.chars().count() {
                    self.input.remove(idx);
                }
            }
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => self.cursor = (self.cursor + 1).min(self.input.chars().count()),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = self.input.chars().count(),
            KeyCode::Char('u') if k.modifiers.contains(KeyModifiers::CONTROL) => {
                self.set_input(String::new());
            }
            KeyCode::Char(c) if !k.modifiers.contains(KeyModifiers::CONTROL) => self.insert_str(&c.to_string()),
            KeyCode::PageUp if palette => {
                self.slash_sel = self.slash_sel.saturating_sub(5);
            }
            KeyCode::PageDown if palette => {
                let n = self.slash_matches().len();
                self.slash_sel = (self.slash_sel + 5).min(n.saturating_sub(1));
            }
            KeyCode::PageUp => {
                self.follow = false;
                self.scroll = self.scroll.saturating_add(10);
            }
            KeyCode::PageDown => {
                self.follow = false;
                self.scroll = self.scroll.saturating_sub(10);
            }
            _ => {}
        }
    }

    pub fn on_mouse(&mut self, m: MouseEvent) {
        if self.picker.is_some() {
            if let Some(p) = self.picker.as_mut() {
                let n = p.visible().len();
                match m.kind {
                    MouseEventKind::ScrollUp => p.selected = p.selected.saturating_sub(1),
                    MouseEventKind::ScrollDown if n > 0 => p.selected = (p.selected + 1).min(n - 1),
                    _ => {}
                }
            }
            self.preview_picker_theme();
            return;
        }
        if let Some(mn) = self.mention.as_mut() {
            match m.kind {
                MouseEventKind::ScrollUp => mn.selected = mn.selected.saturating_sub(1),
                MouseEventKind::ScrollDown => mn.selected = (mn.selected + 1).min(mn.items.len() - 1),
                _ => {}
            }
            return;
        }
        if self.input.starts_with('/') {
            let n = self.slash_matches().len();
            match m.kind {
                MouseEventKind::ScrollUp => self.slash_sel = self.slash_sel.saturating_sub(1),
                MouseEventKind::ScrollDown if n > 0 => self.slash_sel = (self.slash_sel + 1).min(n - 1),
                _ => {}
            }
            return;
        }
        match m.kind {
            MouseEventKind::ScrollUp => {
                self.follow = false;
                self.scroll = self.scroll.saturating_add(3);
            }
            MouseEventKind::ScrollDown => self.scroll = self.scroll.saturating_sub(3),
            _ => {}
        }
    }

    /// Hitung ulang daftar `@` setelah input atau kursor berubah.
    fn sync_mention(&mut self) {
        let Some((start, query)) = mention::token(&self.input, self.cursor) else {
            self.mention = None;
            self.mention_dismissed = None;
            return;
        };
        if self.mention_dismissed == Some(start) {
            self.mention = None;
            return;
        }
        let previous = self.mention.take();
        let same = previous.as_ref().filter(|m| m.start == start);
        // Folder hanya dipindai sekali untuk setiap `@` baru.
        if same.is_none() {
            self.file_cache = mention::scan_files(&self.cwd);
        }
        let items = mention::matches(&query, &self.skills, &self.file_cache);
        if items.is_empty() {
            return;
        }
        let selected = same
            .filter(|m| m.query == query)
            .map_or(0, |m| m.selected.min(items.len() - 1));
        self.mention = Some(mention::Mention {
            start,
            query,
            items,
            selected,
            offset: Default::default(),
        });
    }

    fn mute_mention(&mut self) {
        self.mention_dismissed = mention::token(&self.input, self.cursor).map(|(start, _)| start);
    }

    /// `true` bila tombol sudah dipakai oleh daftar `@`.
    fn mention_key(&mut self, code: KeyCode) -> bool {
        let Some(m) = self.mention.as_mut() else { return false };
        let last = m.items.len() - 1;
        match code {
            KeyCode::Up => m.selected = m.selected.saturating_sub(1),
            KeyCode::Down => m.selected = (m.selected + 1).min(last),
            KeyCode::PageUp => m.selected = m.selected.saturating_sub(5),
            KeyCode::PageDown => m.selected = (m.selected + 5).min(last),
            KeyCode::Esc => {
                self.mention_dismissed = Some(m.start);
                self.mention = None;
            }
            // Nama sudah diketik lengkap: Enter langsung mengirim.
            KeyCode::Enter if m.items[m.selected].value == m.query => return false,
            KeyCode::Tab | KeyCode::Enter => self.accept_mention(),
            _ => return false,
        }
        true
    }

    fn accept_mention(&mut self) {
        let Some(m) = self.mention.take() else { return };
        let mut chars: Vec<char> = self.input.chars().collect();
        // Ganti seluruh token, termasuk sisa huruf di kanan kursor.
        let end = (self.cursor..chars.len())
            .find(|&i| chars[i].is_whitespace())
            .unwrap_or(chars.len());
        let mut insert = format!("@{}", m.items[m.selected].value);
        if end == chars.len() {
            insert.push(' ');
        }
        let cursor = m.start + insert.chars().count() + usize::from(end < chars.len());
        chars.splice(m.start..end, insert.chars());
        self.input = chars.into_iter().collect();
        self.cursor = cursor;
    }

    fn cancel_current(&mut self) {
        if let Some(p) = self.permission.take() {
            self.send_agent(json!({"type":"tool_result","id":p.id,"result":"dibatalkan pengguna"}));
        }
        self.send_agent(json!({"type":"cancel"}));
        self.sys("permintaan pembatalan dikirim…");
    }

    fn insert_str(&mut self, s: &str) {
        let b = self.char_to_byte(self.cursor);
        self.input.insert_str(b, s);
        self.cursor += s.chars().count();
        self.slash_sel = 0;
        self.slash_offset.set(0);
    }

    fn backspace(&mut self) {
        if self.cursor > 0 {
            let b = self.char_to_byte(self.cursor - 1);
            self.input.remove(b);
            self.cursor -= 1;
            self.slash_offset.set(0);
        }
    }

    fn char_to_byte(&self, n: usize) -> usize {
        self.input
            .char_indices()
            .nth(n)
            .map(|(i, _)| i)
            .unwrap_or(self.input.len())
    }
    fn set_input(&mut self, s: String) {
        self.cursor = s.chars().count();
        self.input = s;
        self.slash_sel = 0;
        self.slash_offset.set(0);
    }

    fn run_line(&mut self, line: String) {
        if let Some(cmdline) = line.strip_prefix('!') {
            self.local_bash(cmdline.to_string());
            return;
        }
        let Some(body) = line.strip_prefix('/') else {
            self.send_text(line);
            return;
        };
        let parts: Vec<&str> = body.split_whitespace().collect();
        if parts.is_empty() {
            self.run_command("help");
            return;
        }
        if parts[0] == "model" && parts.len() == 2 {
            self.cfg.model = parts[1].to_string();
            let _ = self.cfg.save();
            self.sys(format!("model: {}", self.cfg.model));
            return;
        }
        if parts[0] == "skill" && parts.len() >= 2 {
            match parts[1] {
                "install" => return self.run_command_args("skill install", &parts[2..]),
                "remove" => return self.run_command_args("skill remove", &parts[2..]),
                "list" => return self.run_command("skills"),
                _ => {}
            }
        }
        let canon = match parts[0] {
            "?" => "help",
            "clear" => "new",
            "exit" | "q" => "quit",
            "resume" | "continue" => "sessions",
            "model" => "models",
            "theme" => "theme",
            other => other,
        };
        // `/cat @file` sama artinya dengan `/cat file`.
        let mut parts = parts;
        if matches!(
            canon,
            "cat" | "ls" | "tree" | "write" | "edit" | "trash" | "blame" | "diff"
        ) && parts.len() > 1
        {
            parts[1] = parts[1].trim_start_matches('@');
        }
        let found = commands::CMDS.iter().find(|c| c.name == canon).or_else(|| {
            let p: Vec<&'static Cmd> = commands::CMDS.iter().filter(|c| c.name.starts_with(canon)).collect();
            if p.len() == 1 {
                Some(p[0])
            } else {
                None
            }
        });
        if let Some(c) = found {
            self.run_command_args(c.name, &parts[1..]);
        } else {
            self.err(format!("command tidak dikenal: /{body} (ketik /help)"));
        }
    }

    fn run_command(&mut self, name: &str) {
        self.run_command_args(name, &[]);
    }

    fn run_command_args(&mut self, name: &str, args: &[&str]) {
        match name {
            "help" => {
                let mut text = String::from("Ctrl+K atau /menu untuk mencari command.\n");
                for (title, names) in commands::GROUPS {
                    text.push_str(&format!("\n{title}\n  /{}\n", names.join("  /")));
                }
                text.push_str("\n@ pilih skill/file · ! shell · Tab mode · Ctrl+O detail · Ctrl+C keluar");
                self.sys(text);
            }
            "menu" => self.open_menu(),
            "bubble" => self.bubble_command(args),
            "notify" => match args.first().copied() {
                Some("on") => {
                    self.cfg.notify = true;
                    let _ = self.cfg.save();
                    self.sys("notifikasi AKTIF untuk tugas yang berjalan 10 detik atau lebih. Coba: /notify test");
                }
                Some("off") => {
                    self.cfg.notify = false;
                    let _ = self.cfg.save();
                    self.sys("notifikasi NONAKTIF");
                }
                Some("test") => {
                    self.sys("mengirim notifikasi percobaan…");
                    let tx = self.events_tx.clone();
                    std::thread::spawn(move || {
                        let (text, ok) = match crate::notify::send("Notifikasi percobaan") {
                            Ok(()) => ("notifikasi terkirim".to_string(), true),
                            Err(e) => (format!("notifikasi gagal: {e}"), false),
                        };
                        let _ = tx.send(AppEvent::LocalOutput(text, ok));
                    });
                }
                _ => self.sys(format!(
                    "notifikasi {}. Pakai: /notify on|off|test",
                    if self.cfg.notify { "aktif" } else { "nonaktif" }
                )),
            },
            "new" => self.new_session(),
            "save" => { self.save_session(); self.sys("sesi disimpan"); }
            "fork" => {
                self.save_session();
                let fork = Session {
                    id: sessions::new_id(),
                    title: format!("{} (fork)", if self.session_title.is_empty() { "sesi" } else { &self.session_title }),
                    cwd: self.cwd.display().to_string(), created: sessions::now(), updated: sessions::now(),
                    provider: self.cfg.provider.clone(), model: self.cfg.model.clone(), plan: self.plan,
                    entries: self.entries.iter().map(|e| crate::sessions::EntryData { kind: e.data_kind().to_string(), text: e.text.clone() }).collect(),
                    messages: self.messages.clone(),
                    usage_input: self.usage_input,
                    usage_output: self.usage_output,
                    usage_requests: self.usage_requests,
                };
                if sessions::save(&fork).is_ok() { let id = fork.id.clone(); self.load_session(fork); self.sys(format!("sesi di-fork: {id}")); }
            }
            "sessions" => self.open_sessions(),
            "search-sessions" => { self.open_sessions(); if let Some(p) = self.picker.as_mut() { p.filter = args.join(" "); } }
            "rename" => if args.is_empty() { self.err("contoh: /rename Perbaikan parser"); } else { self.session_title = args.join(" "); self.save_session(); self.sys(format!("judul sesi: {}", self.session_title)); },
            "delete-session" => if let Some(id) = args.first() {
                if *id == self.session_id { self.err("sesi aktif tidak dihapus; buka /new dulu"); }
                else { let _ = sessions::delete(id); self.sys(format!("perintah hapus sesi dijalankan: {id}")); }
            } else { self.err("contoh: /delete-session <id>"); },
            "models" => self.open_models(),
            "connect" => {
                if args.first() == Some(&"custom") {
                    if args.len() >= 3 {
                        self.cfg.provider = "custom".into(); self.cfg.base_url = Some(args[1].to_string()); self.cfg.model = args[2].to_string();
                        if let Some(k) = args.get(3) { let _ = config::save_key("custom", k); }
                        let _ = self.cfg.save(); self.sys(format!("Custom terhubung: {} · {}", self.cfg.base_url.as_deref().unwrap_or(""), self.cfg.model));
                    } else { self.sys("format: /connect custom <base_url> <model> [api_key] — contoh: /connect custom http://localhost:11434/v1 qwen2.5-coder"); }
                } else if args.len() >= 2 {
                    if let Some(p) = config::preset(args[0]) {
                        if p.kind == config::ProviderKind::Mock { self.connect_provider_by_id(p.id); }
                        else { match config::save_key(p.id, args[1]) { Ok(()) => { self.apply_connected_provider(p.id); self.sys(format!("{} terhubung", p.name)); }, Err(e) => self.err(format!("gagal menyimpan key: {e}")) } }
                    } else { self.err("id provider tidak dikenal; lihat /providers"); }
                } else if let Some(id) = args.first() { self.connect_provider_by_id(id); }
                else { self.open_providers(); }
            }
            "providers" => self.open_providers(),
            "disconnect" => match config::remove_key(&self.cfg.provider) { Ok(true) => self.sys("API key tersimpan dihapus"), _ => self.sys("tidak ada API key tersimpan (key mungkin dari environment)") },
            "key-status" => {
                let saved: HashSet<String> = config::saved_key_providers().into_iter().collect();
                let lines: Vec<String> = config::PROVIDERS.iter().map(|p| {
                    let st = if p.id == "mock" { "offline" } else if self.cfg.api_key_for(p).is_some() { "key tersedia" } else if saved.contains(p.id) { "key tersimpan" } else if p.env_key.is_empty() { "lokal/tanpa key wajib" } else { "belum ada key" };
                    format!("• {:<13} {:<34} {}", p.id, p.name, st)
                }).collect();
                self.sys(format!("Status provider (rahasia tidak ditampilkan):\n{}", lines.join("\n")));
            }
            "mode" => self.plan = !self.plan, "plan" => self.plan = true, "build" => self.plan = false,
            "auto-edit" | "permissions" => { self.cfg.auto_edit = !self.cfg.auto_edit; let _ = self.cfg.save(); self.sys(if self.cfg.auto_edit { "auto-edit AKTIF (tetap read-only di mode PLAN)" } else { "auto-edit NONAKTIF: edit file meminta izin" }); }
            "theme" => if let Some(first) = args.first() {
                let q = args.join(" ");
                match *first {
                    "next" => self.next_theme(),
                    "list" => self.show_theme_list(),
                    "random" => { self.random_theme(); let _ = self.cfg.save(); self.sys(format!("theme acak: {} (nomor {})", self.active_theme_name(), self.active_theme_number())); }
                    "light" => { self.cycle_tone(true); let _ = self.cfg.save(); self.sys(format!("theme terang: {}", self.active_theme_name())); }
                    "dark" => { self.cycle_tone(false); let _ = self.cfg.save(); self.sys(format!("theme gelap: {}", self.active_theme_name())); }
                    _ if self.apply_theme_by_name(&q) => { let _ = self.cfg.save(); self.sys(format!("theme: {} (nomor {} dari {})", self.active_theme_name(), self.active_theme_number(), THEMES.len())); }
                    _ => self.err(format!("theme '{q}' tidak ditemukan; gunakan /theme list, /theme random, atau /theme untuk picker")),
                }
            } else { self.open_theme_picker(); },
            "theme-next" => self.next_theme(),
            "temperature" => if let Some(v) = args.first() {
                if *v == "auto" || *v == "default" { self.cfg.temperature = None; let _ = self.cfg.save(); self.sys("temperature: default provider"); }
                else if let Ok(t) = v.parse::<f32>() { if (0.0..=2.0).contains(&t) { self.cfg.temperature = Some(t); let _ = self.cfg.save(); self.sys(format!("temperature: {t}")); } else { self.err("temperature harus 0.0..2.0"); } }
                else { self.err("contoh: /temperature 0.7 atau /temperature auto"); }
            } else { self.sys(format!("temperature saat ini: {}", self.cfg.temperature.map(|t| t.to_string()).unwrap_or_else(|| "auto (default provider)".into()))); },
            "base-url" => if let Some(url) = args.first() {
                if *url == "reset" { self.cfg.base_url = None; let _ = self.cfg.save(); self.sys("override base URL dihapus"); }
                else if url.starts_with("http://") || url.starts_with("https://") { self.cfg.base_url = Some(url.trim_end_matches('/').to_string()); let _ = self.cfg.save(); self.sys(format!("base URL override: {}", self.cfg.effective_base_url())); }
                else { self.err("URL harus diawali http:// atau https://"); }
            } else { self.sys(format!("base URL aktif: {}", self.cfg.effective_base_url())); },
            "max-turns" => if let Some(n) = args.first().and_then(|v| v.parse::<usize>().ok()) {
                if (1..=100).contains(&n) { self.cfg.max_tool_turns = n; let _ = self.cfg.save(); self.sys(format!("batas putaran tool: {n}")); } else { self.err("rentang max-turns 1..100"); }
            } else { self.sys(format!("batas putaran tool saat ini: {}", self.cfg.max_tool_turns)); },
            "config" => match fs::read_to_string(config::home().join("config.toml")) { Ok(s) => self.sys(format!("# {}\n{s}", config::home().join("config.toml").display())), Err(e) => self.err(format!("gagal membaca config: {e}")) },
            "skills" => if self.skills.is_empty() { self.sys("belum ada skill. Pasang: /skill install <folder|url git>"); } else { self.sys(self.skills.iter().map(|s| format!("• {} — {}\n  pakai: @{}", s.name, s.description, s.name)).collect::<Vec<_>>().join("\n")); },
            "skill install" => if !args.is_empty() {
                let local = args.contains(&"--local");
                let src = args.iter().copied().filter(|a| *a != "--local").collect::<Vec<_>>().join(" ");
                // Tujuan ditentukan di sini, sebelum pindah ke thread lain.
                let dest = skills::install_root(&self.cwd, local);
                self.sys(format!("memasang skill dari {src}…"));
                let (cwd, tx) = (self.cwd.clone(), self.events_tx.clone());
                tokio::task::spawn_blocking(move || { let _ = tx.send(AppEvent::SkillResult(skills::install(&src, &cwd, &dest).map_err(|e| e.to_string()))); });
            } else { self.err("contoh: /skill install anthropics/skills · /skill install <url folder GitHub> · /skill install ./skills/review"); },
            "skill remove" => if let Some(n) = args.first() {
                match skills::remove(n, &self.cwd) { Ok(true) => { self.skills = skills::list(&self.cwd); self.sys(format!("skill dihapus: {n}")); }, _ => self.err("skill tidak ditemukan") }
            } else { self.err("contoh: /skill remove nama-skill"); },
            "init" => { self.plan = false; self.send_text("Analisis struktur proyek ini lalu buat atau perbarui AGENTS.md berisi build/test command, konvensi kode, dan arsitektur singkat.".into()); }
            "ls" => { let p = args.first().copied().unwrap_or("."); self.run_local_tool("list_files", json!({"path":p})); }
            "tree" => { let p = args.first().copied().unwrap_or("."); self.run_local_tool("list_files", json!({"path":p,"recursive":true})); }
            "cat" => if let Some(p) = args.first() { self.run_local_tool("read_file", json!({"path":p})); } else { self.err("contoh: /cat src/main.rs"); },
            "find" => if !args.is_empty() { self.run_local_tool("search_files", json!({"query":args.join(" ")})); } else { self.err("contoh: /find TODO"); },
            "write" => if args.len() >= 2 { let p = args[0]; self.run_local_tool("write_file", json!({"path":p,"content":args[1..].join(" ")})); } else { self.err("contoh: /write catatan.txt halo"); },
            "edit" => if args.len() >= 3 { let joined = args[1..].join(" "); if let Some((old, new)) = joined.split_once(" => ") { self.run_local_tool("edit_file", json!({"path":args[0],"old":old,"new":new})); } else { self.err("pemisah harus ' => ': /edit a.txt foo => bar"); } } else { self.err("contoh: /edit a.txt foo => bar"); },
            "trash" => if self.plan { self.err("mode PLAN read-only"); } else if let Some(p) = args.first() {
                self.auto_snapshot("trash");
                let (out, ok) = tools::move_to_trash(p, &self.cwd); if ok { self.sys(out); } else { self.err(out); }
            } else { self.err("contoh: /trash file-tidak-terpakai.txt"); },
            "diff" => { let cwd = self.cwd.clone(); let query = args.join(" "); let tx = self.events_tx.clone(); std::thread::spawn(move || { let _ = tx.send(AppEvent::LocalOutput(tools::git_diff_filtered(&cwd, &query), true)); }); }
            "git-status" => self.run_local_git(vec!["status".into(), "--short".into(), "--branch".into()], false),
            "git-log" => self.run_local_git(vec!["log".into(), "--oneline".into(), "--decorate".into(), "-20".into()], false),
            "git-show" => self.run_local_git(vec!["show".into(), "--stat".into(), "--oneline".into(), "HEAD".into()], false),
            "git-branch" => if let Some(b) = args.first() { self.run_local_git(vec!["branch".into(), b.to_string()], true); } else { self.run_local_git(vec!["branch".into(), "--all".into()], false); },
            "git-untracked" => self.run_local_git(vec!["ls-files".into(), "--others".into(), "--exclude-standard".into()], false),
            "stash" => self.run_local_git(vec!["stash".into(), "push".into(), "-u".into()], true),
            "checkout" => if let Some(b) = args.first() { self.run_local_git(vec!["checkout".into(), b.to_string()], true); } else { self.err("contoh: /checkout nama-branch"); },
            "pull" => self.run_local_git(vec!["pull".into(), "--ff-only".into()], true),
            "push" => if args == ["confirm"] { self.run_local_git(vec!["push".into()], true); } else { self.sys("Push ke remote membutuhkan konfirmasi eksplisit. Ketik /push confirm untuk melanjutkan."); },
            "export" => self.export_command(args), "compact" => self.compact_context(), "context" => self.show_context(),
            "hide-history" => { self.entries.clear(); self.scroll = 0; self.follow = true; self.notice = Some(("tampilan dibersihkan; konteks model tetap utuh".into(), false)); },
            "retry" => self.retry_last(),
            "bookmark" => if self.last_reply.is_empty() { self.sys("belum ada jawaban assistant"); } else {
                let p = config::home().join("bookmarks.md");
                let text = format!("\n## {} — sesi {}\n\n{}\n", crate::sessions::now(), self.session_id, self.last_reply);
                let ok = fs::OpenOptions::new().create(true).append(true).open(&p).and_then(|mut f| std::io::Write::write_all(&mut f, text.as_bytes()).map(|_| f));
                if ok.is_ok() { self.sys(format!("bookmark ditambahkan: {}", p.display())); } else { self.err("gagal menulis bookmark"); }
            },
            "bookmarks" => match fs::read_to_string(config::home().join("bookmarks.md")) { Ok(s) if !s.trim().is_empty() => self.sys(s.chars().rev().take(20000).collect::<String>().chars().rev().collect::<String>()), _ => self.sys("belum ada bookmark") },
            "pin" => if args.is_empty() { self.show_pins(); } else {
                let p = self.pin_path(); if let Some(parent) = p.parent() { let _ = fs::create_dir_all(parent); }
                let mut old = fs::read_to_string(&p).unwrap_or_default(); old.push_str(&format!("- {}\n", args.join(" ")));
                if fs::write(&p, old).is_ok() { self.sys("catatan dipin"); } else { self.err("gagal menyimpan pin"); }
            },
            "pins" => self.show_pins(),
            "unpin" => { let _ = fs::remove_file(self.pin_path()); self.sys("semua pin sesi dihapus"); }
            "status" => { let chars: usize = self.messages.iter().map(|m| m.to_string().len()).sum(); self.sys(format!("sesi: {} ({})\nprovider: {}\nmodel: {}\nbase URL: {}\nmode: {} · auto-edit: {}\nperkiraan konteks: ~{} token\nfolder: {} · skill: {}\nversi Karsa: {}", self.session_id, self.session_title, self.provider_name(), self.cfg.model, self.cfg.effective_base_url(), if self.plan { "PLAN" } else { "BUILD" }, self.cfg.auto_edit, chars / 4, self.cwd.display(), self.skills.len(), env!("CARGO_PKG_VERSION"))); }
            "doctor" => self.sys(format!("Karsa {}\nPython: {}\nGit: {}\nRuntime agent: {}\nProvider aktif: {} ({})\nKey aktif: {} · preset provider: {}\nFolder config: {}", env!("CARGO_PKG_VERSION"), which_version("python3"), which_version("git"), if self.agent.is_some() { "aktif" } else { "MATI" }, self.cfg.provider, self.cfg.model, if self.cfg.api_key().is_some() { "ada" } else { "kosong (normal untuk lokal/mock)" }, config::PROVIDERS.len(), config::home().display())),
            "version" => self.sys(format!("Karsa {} · {} / {} · {} provider · {} command · {} theme bawaan", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH, config::PROVIDERS.len(), commands::CMDS.len(), THEMES.len())),
            "commit" => { self.plan = false; self.send_text("Periksa git status dan git diff. Buat commit yang rapi dan pesan commit jelas. Sebelum git add/commit ikuti prosedur izin tool. Jangan push tanpa diminta.".into()); }
            "review" => self.send_text("Lakukan code review read-only atas git diff dan file terkait. Cari bug nyata, regresi, race condition, dan masalah keamanan. Urutkan berdasarkan tingkat keparahan dengan path/baris. Jangan mengedit file.".into()),
            "security" => self.send_text("Audit keamanan read-only proyek: secret yang bocor, injeksi command/SQL/path traversal, dependency berisiko, permission file, dan penanganan auth. Verifikasi dari kode nyata dan laporkan lokasi + mitigasi. Jangan mengedit file.".into()),
            "test" => self.send_text("Deteksi sistem build dan test proyek ini (Cargo.toml, pyproject.toml, package.json, Makefile), lalu jalankan test yang relevan. Laporkan hasil sebenarnya; jangan mengedit source kecuali diminta.".into()),
            "fix" => { self.plan = false; self.send_text("Jalankan test atau pemeriksa error proyek, diagnosis penyebabnya dari kode, perbaiki dengan perubahan minimal, lalu jalankan ulang verifikasi.".into()); }
            "lint" => { self.plan = false; self.send_text("Deteksi linter dan type checker proyek, jalankan, lalu perbaiki temuan yang valid tanpa menonaktifkan aturan secara sembarangan. Verifikasi ulang.".into()); }
            "format" => { self.plan = false; self.send_text("Deteksi formatter resmi proyek (rustfmt, black/ruff, prettier, gofmt), jalankan hanya pada file yang relevan, lalu cek diff agar tidak ada perubahan tidak disengaja.".into()); }
            "docs" => { self.plan = false; self.send_text("Periksa kode dan fitur aktual lalu buat atau perbarui README/dokumentasi yang akurat. Jangan menulis fitur yang tidak ada.".into()); }
            "refactor" => { self.plan = false; self.send_text("Analisis kode target dan usulan refactor terukur, lalu terapkan refactor kecil yang menjaga perilaku dan jalankan test. Mulai dari temuan nyata di working directory.".into()); }
            "optimize" => self.send_text("Cari bottleneck kinerja nyata dari kode/ profiling sederhana. Ukur sebelum dan sesudah bila memungkinkan. Usulkan perubahan paling berdampak dan minta persetujuan mode BUILD bila perlu mengedit.".into()),
            "deps" => self.send_text("Audit manifest dependency proyek (Cargo.toml, package.json, pyproject.toml, dsb). Kelompokkan yang usang atau berisiko, periksa breaking changes yang relevan dari changelog lokal/git bila tersedia, dan beri urutan upgrade aman. Jangan edit dulu.".into()),
            "explain" => { let target = if args.is_empty() { "arsitektur proyek".to_string() } else { args.join(" ") }; self.send_text(format!("Jelaskan {target} secara terstruktur berdasarkan file nyata. Sertakan alur data, komponen utama, dan referensi path:baris. Read-only.")); },
            "arch" => self.send_text("Jelaskan arsitektur proyek dari kode nyata: modul utama, batas tanggung jawab, aliran request/data, konfigurasi, dan titik ekstensi. Read-only, sertakan path referensi.".into()),
            "plan-task" => { self.plan = true; let goal = if args.is_empty() { "Tanyakan tujuan bila belum jelas, lalu buat rencana dari struktur proyek.".to_string() } else { args.join(" ") }; self.send_text(format!("Mode PLAN aktif. Buat rencana implementasi konkret untuk: {goal}. Telusuri file nyata, sebut path yang akan diubah, urutan langkah, risiko, dan cara test. Jangan mengubah file.")); },
            "implement" => { self.plan = false; self.send_text("Mode BUILD aktif. Implementasikan rencana yang baru disepakati dalam percakapan. Baca ulang file sebelum mengedit, buat perubahan minimal, lalu jalankan test terkait.".into()); }
            "todo" => self.send_text("Dari percakapan, kode, dan git status saat ini, susun daftar pekerjaan tersisa yang terurut: pekerjaan selesai, blocker, langkah berikutnya, dan verifikasi. Read-only.".into()),
            "summarize" => self.send_text("Buat ringkasan singkat progres proyek saat ini: tujuan, yang sudah berubah, keputusan teknis, hasil test terakhir, dan langkah berikutnya. Read-only.".into()),
            "changelog" => self.send_text("Baca git log dan tag terbaru serta diff yang relevan. Susun draft CHANGELOG (Added/Changed/Fixed/Breaking) berdasarkan commit nyata. Tampilkan dulu tanpa mengubah file.".into()),
            "pr" => self.send_text("Baca git status, branch, git log dan git diff terhadap base branch yang masuk akal. Buat draft judul PR ringkas dan body (Summary, Changes, Testing, Risks). Jangan push atau membuat PR remote.".into()),
            "update" => match update::validate(&self.cfg) {
                Ok(()) if args.first() == Some(&"force") => self.begin_update(),
                Ok(()) => {
                    self.sys("mengecek versi terbaru…");
                    let (repo, tx) = (self.cfg.update_repo.clone(), self.events_tx.clone());
                    tokio::task::spawn_blocking(move || { let _ = tx.send(AppEvent::UpdateChecked(update::latest_version(repo.as_deref()))); });
                }
                Err(e) => self.err(e.to_string()),
            },
            "copy" => if self.last_reply.is_empty() { self.sys("belum ada jawaban assistant untuk disalin"); } else { match tools::copy_clipboard(&self.last_reply) { Ok(tool) => self.sys(format!("jawaban terakhir disalin via {tool}")), Err(e) => self.err(e.to_string()) } },
            "cwd" => self.sys(self.cwd.display().to_string()),
            "project-stats" => self.sys(tools::project_stats(&self.cwd)),
            "git-reflog" => self.run_local_git(vec!["reflog".into(), "-15".into()], false),
            "agents-file" => match fs::read_to_string(self.cwd.join("AGENTS.md")) { Ok(s) => self.sys(s.chars().take(20000).collect::<String>()), Err(_) => self.sys("AGENTS.md belum ada di folder ini; gunakan /init untuk membuatnya") },
            "reload-skills" => { self.skills = skills::list(&self.cwd); self.sys(format!("daftar skill dimuat ulang: {} skill", self.skills.len())); }
            "reload-config" => match Config::load() { Ok(new_cfg) => { self.cfg = new_cfg; self.theme_before_picker = None; self.sys(format!("config dimuat ulang: provider {} · model {}", self.cfg.provider, self.cfg.model)); }, Err(e) => self.err(format!("gagal reload config: {e}")) },
            "shortcuts" => self.sys("Enter kirim / jalankan command · Tab lengkapi palette atau ganti PLAN/BUILD · ↑↓ pilih palette/history · PgUp/PgDn gulir · Mouse wheel gulir · Esc batalkan agent / tutup dialog · Ctrl+C (saat sibuk) kirim pembatalan · Ctrl+C (saat diam) simpan & keluar · y/a/n jawab popup izin"),
            "checkpoint" => {
                let label = if args.is_empty() { "manual".to_string() } else { args.join(" ") };
                match snapshots::create(&self.cwd, &self.session_id, &label) {
                    Ok(cp) => { let short = cp.id.chars().take(12).collect::<String>(); self.sys(format!("checkpoint dibuat: id {short} · label '{}'\n{} file disimpan. Lihat /checkpoints, pulihkan /rewind {short}.", cp.label, cp.file_count)); }
                    Err(e) => self.err(format!("gagal membuat checkpoint: {e}")),
                }
            }
            "checkpoints" => {
                let list = snapshots::list(&self.session_id);
                if list.is_empty() { self.sys("belum ada checkpoint untuk sesi ini. Snapshot otomatis dibuat sebelum edit, atau buat manual: /checkpoint <label>."); }
                else {
                    let lines: Vec<String> = list.iter().enumerate().map(|(i, c)| format!("{:>2}. {}  [{} file]  {}", i + 1, c.id.chars().take(12).collect::<String>(), c.file_count, c.label)).collect();
                    self.sys(format!("Checkpoint sesi ini (terbaru di atas):\n{}\nPulihkan: /rewind <nomor/id/label>", lines.join("\n")));
                }
            }
            "rewind" => {
                if self.busy { self.err("tunggu agent selesai sebelum rewind file"); }
                else if self.plan { self.err("mode PLAN read-only: jalankan /build lalu ulangi /rewind"); }
                else {
                    let list = snapshots::list(&self.session_id);
                    let chosen = if args.is_empty() { list.iter().find(|c| c.label != "sebelum-rewind").or_else(|| list.first()).map(|c| c.id.clone()) }
                        else if let Ok(n) = args[0].parse::<usize>() { list.get(n.wrapping_sub(1)).map(|c| c.id.clone()) }
                        else { let q = args.join(" "); let short = q.to_lowercase(); list.iter().find(|c| c.id.starts_with(&q) || c.label.to_lowercase() == short).map(|c| c.id.clone()) };
                    match chosen {
                        Some(id) => match snapshots::restore(&self.cwd, &self.session_id, &id, "sebelum-rewind") {
                            Ok((msg, backup)) => { self.skills = skills::list(&self.cwd); self.sys(format!("{msg}. Snapshot pengaman sebelum rewind disimpan sebagai {}.", &backup[..backup.len().min(12)])); }
                            Err(e) => self.err(format!("rewind gagal: {e}")),
                        },
                        None => self.err("checkpoint tidak ditemukan; buka /checkpoints"),
                    }
                }
            }
            "queue" => if args.is_empty() { self.run_command("queue-list"); } else {
                let text = args.join(" ");
                if !self.busy { self.send_text(text); } else { let pos = self.prompt_queue.len() + 1; self.prompt_queue.push_back(text); self.sys(format!("ditambahkan ke antrean (posisi {pos})")); }
            },
            "queue-list" => if self.prompt_queue.is_empty() { self.sys("antrean prompt kosong"); } else {
                let lines: Vec<String> = self.prompt_queue.iter().enumerate().map(|(i, q)| format!("{}. {}", i + 1, q)).collect();
                self.sys(format!("Antrean prompt ({}):\n{}\nOtomatis jalan setelah tugas sukses. /queue-clear untuk membatalkan.", self.prompt_queue.len(), lines.join("\n")));
            },
            "queue-clear" => { let n = self.prompt_queue.len(); self.prompt_queue.clear(); self.sys(format!("{n} prompt dalam antrean dibatalkan (tugas yang sedang berjalan tidak dihentikan)")); }
            "allow" | "deny" => if args.is_empty() { self.err(format!("contoh: /{name} {}", if name == "allow" { "bash cargo test*" } else { "bash rm *" })); } else {
                let rule = args.join(" ");
                let list = if name == "allow" { &mut self.cfg.allow_rules } else { &mut self.cfg.deny_rules };
                if !list.iter().any(|r| r.eq_ignore_ascii_case(&rule)) { list.push(rule.clone()); }
                let _ = self.cfg.save();
                self.sys(format!("aturan {} ditambahkan: '{}'. Allow tidak mengalahkan mode PLAN atau blokir keamanan bawaan.", if name == "allow" { "ALLOW" } else { "DENY" }, rule));
            },
            "permissions-list" => {
                let allow_s = if self.cfg.allow_rules.is_empty() { "- (kosong)".into() } else { self.cfg.allow_rules.join("\n") };
                let deny_s = if self.cfg.deny_rules.is_empty() { "- (kosong)".into() } else { self.cfg.deny_rules.join("\n") };
                let sess_s = if self.session_allow.is_empty() { "- (kosong)".into() } else { self.session_allow.iter().cloned().collect::<Vec<_>>().join(", ") };
                self.sys(format!("Mode PLAN: {} · auto-edit: {}\nAturan ALLOW:\n{}\nAturan DENY:\n{}\nIzin sesi aktif (tombol a):\n{}", self.plan, self.cfg.auto_edit, allow_s, deny_s, sess_s));
            }
            "permissions-reset" => { self.cfg.allow_rules.clear(); self.cfg.deny_rules.clear(); self.session_allow.clear(); let _ = self.cfg.save(); self.sys("semua aturan allow/deny dan izin sesi sudah direset"); }
            "cd" => if args.is_empty() { self.err("contoh: /cd ~/app"); } else { self.change_folder(&args.join(" ")); },
            "preset" => if args.is_empty() { self.sys("Format: /preset save <nama> · /preset <nama> · /preset del <nama> · daftar: /presets"); } else {
                match args[0] {
                    "save" => if args.len() < 2 { self.err("contoh: /preset save nvidia-cepat"); } else {
                        let pname = args[1..].join(" ");
                        self.cfg.presets.insert(pname.clone(), config::PresetData { provider: self.cfg.provider.clone(), model: self.cfg.model.clone(), base_url: self.cfg.base_url.clone() });
                        let _ = self.cfg.save(); self.sys(format!("preset '{pname}' menyimpan provider {} model {}", self.cfg.provider, self.cfg.model));
                    },
                    "del" => if args.len() < 2 { self.err("contoh: /preset del <nama>"); } else {
                        let pname = args[1..].join(" "); let existed = self.cfg.presets.remove(&pname).is_some(); let _ = self.cfg.save();
                        self.sys(if existed { format!("preset '{pname}' dihapus") } else { format!("preset '{pname}' tidak ditemukan") });
                    },
                    _ => {
                        let pname = args.join(" ");
                        if let Some(p) = self.cfg.presets.get(&pname).cloned() {
                            self.cfg.provider = p.provider; self.cfg.model = p.model; self.cfg.base_url = p.base_url; let _ = self.cfg.save();
                            self.sys(format!("preset '{pname}' aktif: {} / {}", self.provider_name(), self.cfg.model));
                        } else { self.err(format!("preset '{pname}' tidak ditemukan; buka /presets")); }
                    }
                }
            },
            "presets" => if self.cfg.presets.is_empty() { self.sys("belum ada preset. Buat: /preset save <nama>"); } else {
                let lines: Vec<String> = self.cfg.presets.iter().map(|(n, p)| format!("• {n}: {} / {} ({})", p.provider, p.model, p.base_url.as_deref().unwrap_or("URL preset"))).collect();
                self.sys(format!("Preset tersimpan (gunakan /preset <nama> untuk mengaktifkan):\n{}", lines.join("\n")));
            },
            "usage" => self.sys(format!("Pemakaian token yang dilaporkan API pada sesi ini:\n• Input token : {}\n• Output token: {}\n• Total token : {}\n• Request LLM : {} request (termasuk tool roundtrip/compact)\n\nProvider yang tidak mengirim field usage dapat tetap menampilkan 0; estimasi karakter ada di /context.", self.usage_input, self.usage_output, self.usage_input + self.usage_output, self.usage_requests)),
            "bg" => if args.is_empty() { self.err("contoh: /bg python app.py"); } else if self.plan { self.err("mode PLAN read-only: jalankan /build untuk proses background"); } else {
                let command = args.join(" ");
                match self.jobs.start(&command, &self.cwd) { Ok(id) => self.sys(format!("proses background dimulai sebagai job #{id}. Cek /jobs, output /logs {id}, hentikan /kill {id}. Proses background ikut dihentikan saat Karsa keluar.")), Err(e) => self.err(format!("gagal menjalankan background: {e}")) }
            },
            "jobs" => self.sys(self.jobs.list()),
            "logs" => match args.first().and_then(|x| x.parse::<u64>().ok()) {
                Some(id) => match self.jobs.logs(id) { Some(s) => self.sys(s), None => self.err(format!("job #{id} tidak ditemukan")) },
                None => self.err("contoh: /logs 1"),
            },
            "kill" => match args.first().and_then(|x| x.parse::<u64>().ok()) {
                Some(id) => match self.jobs.kill(id) { Ok(s) => self.sys(s), Err(e) => self.err(e.to_string()) },
                None => self.err("contoh: /kill 1"),
            },
            "blame" => if args.is_empty() { self.err("contoh: /blame src/main.rs"); } else { let mut a = vec!["blame".into(), "-L".into(), "1,200".into()]; a.push(args.join(" ")); self.run_local_git(a, false); },
            "fetch" => if let Some(url) = args.first() {
                if !(url.starts_with("http://") || url.starts_with("https://")) { self.err("URL harus diawali http:// atau https://"); }
                else if self.agent.is_none() { self.err("agent Python tidak aktif"); }
                else { self.sys(format!("mengambil {url} …")); if !self.send_agent(json!({"type":"web.fetch","url":url})) { self.err("gagal mengirim permintaan fetch ke agent"); } }
            } else { self.err("contoh: /fetch https://example.com"); },
            "import" => if args.is_empty() { self.err("contoh: /import sesi.json"); } else { self.import_session_file(&args.join(" ")); },

            "quit" => self.should_quit = true,
            _ => self.err(format!("handler command belum tersedia: {name}")),
        }
    }

    /// Hanya untuk tugas yang cukup lama, supaya balasan singkat tidak berisik.
    fn notify(&self, message: &'static str) {
        let long = self.busy_since.is_some_and(|t| t.elapsed().as_secs() >= 10);
        if self.cfg.notify && long {
            std::thread::spawn(move || crate::notify::send(message));
        }
    }

    fn begin_update(&mut self) {
        self.update_request = Some(update::UpdateRequest {
            repo: self.cfg.update_repo.clone(),
        });
        self.should_quit = true;
    }

    fn apply_connected_provider(&mut self, id: &str) {
        if let Some(p) = config::preset(id) {
            self.cfg.provider = p.id.into();
            self.cfg.model = p.model.into();
            self.cfg.base_url = None;
            let _ = self.cfg.save();
        }
    }

    fn connect_provider_by_id(&mut self, id: &str) {
        let Some(p) = config::preset(id) else {
            self.err(format!("provider '{id}' tidak ditemukan"));
            return;
        };
        if p.kind == config::ProviderKind::Mock {
            self.apply_connected_provider(id);
            self.sys("provider Mock aktif");
        } else if p.id == "custom" {
            self.sys("format: /connect custom <base_url> <model> [api_key]");
        } else if p.env_key.is_empty() {
            self.apply_connected_provider(id);
            self.sys(format!("{} aktif (lokal, tanpa API key)", p.name));
        } else if self.cfg.api_key_for(p).is_some() {
            self.apply_connected_provider(id);
            self.sys(format!("{} aktif. Ganti key: /connect {id} <key_baru>", p.name));
        } else {
            self.key_input = Some(KeyInput {
                preset: p,
                value: String::new(),
            });
        }
    }

    pub fn look(&self) -> chat::Look<'_> {
        chat::Look {
            template: bubble::find(&self.cfg.bubble).unwrap_or(0),
            user: &self.cfg.user_label,
            ai: &self.cfg.ai_label,
        }
    }

    fn set_bubble(&mut self, query: &str) {
        let Some(i) = bubble::find(query) else {
            return self.err(format!("template tidak ada: {query}. Buka daftar dengan /bubble"));
        };
        self.cfg.bubble = bubble::name(i);
        let _ = self.cfg.save();
        self.sys(format!(
            "bubble: {} (nomor {} dari {})",
            self.cfg.bubble,
            i + 1,
            bubble::count()
        ));
    }

    fn open_bubbles(&mut self) {
        let items = (0..bubble::count())
            .map(|i| Item {
                label: bubble::name(i),
                detail: format!("nomor {}", i + 1),
                value: bubble::name(i),
                group: bubble::EDGES[i / bubble::STYLES.len()].name,
            })
            .collect();
        self.picker = Some(Picker {
            kind: PickerKind::Bubble,
            title: format!(" {} template bubble · ketik untuk mencari ", bubble::count()),
            filter: String::new(),
            scroll_offset: Default::default(),
            selected: self.look().template,
            items,
        });
    }

    fn bubble_command(&mut self, args: &[&str]) {
        match args {
            [] => self.open_bubbles(),
            ["next"] => self.set_bubble(&bubble::name(self.look().template + 1)),
            ["random"] => {
                let seed = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.subsec_nanos() as usize);
                let step = 1 + seed % (bubble::count() - 1);
                self.set_bubble(&bubble::name(self.look().template + step));
            }
            ["reset"] => {
                let default = crate::config::Config::default();
                self.cfg.user_label = default.user_label;
                self.cfg.ai_label = default.ai_label;
                self.set_bubble(&default.bubble);
            }
            [who @ ("user" | "ai"), name @ ..] if !name.is_empty() => {
                let name: String = name.join(" ").chars().filter(|c| !c.is_control()).take(16).collect();
                if *who == "user" {
                    self.cfg.user_label = name.clone();
                } else {
                    self.cfg.ai_label = name.clone();
                }
                let _ = self.cfg.save();
                self.sys(format!("label {who}: {name}"));
            }
            [query] => self.set_bubble(query),
            _ => self.err("pakai: /bubble [nama|nomor|next|random|reset|user <nama>|ai <nama>]"),
        }
    }

    fn open_menu(&mut self) {
        let mut cmds: Vec<&'static Cmd> = commands::CMDS.iter().filter(|c| c.name != "menu").collect();
        cmds.sort_by_key(|c| commands::group(c.name).0);
        self.picker = Some(Picker {
            kind: PickerKind::Command,
            title: " Menu command · ketik untuk mencari ".into(),
            filter: String::new(),
            scroll_offset: Default::default(),
            selected: 0,
            items: cmds
                .into_iter()
                .map(|c| Item {
                    label: format!("/{}", c.name),
                    detail: c.desc.to_string(),
                    value: c.name.to_string(),
                    group: commands::group(c.name).1,
                })
                .collect(),
        });
    }

    fn open_providers(&mut self) {
        let mut rows: Vec<(usize, Item)> = config::PROVIDERS
            .iter()
            .map(|p| {
                let active = self.cfg.provider == p.id;
                let has_key = !p.env_key.is_empty() && self.cfg.api_key_for(p).is_some();
                let (mark, status) = if active {
                    ("●", "aktif")
                } else if has_key {
                    ("✓", "key siap")
                } else if p.id == "mock" {
                    (" ", "offline")
                } else if p.id == "custom" {
                    (" ", "URL + model")
                } else if p.env_key.is_empty() {
                    (" ", "tanpa key")
                } else {
                    ("○", "perlu key")
                };
                let (order, group) = if active || has_key {
                    (0, "Siap dipakai")
                } else {
                    config::provider_group(p.id)
                };
                let item = Item {
                    label: format!("{mark} {}", p.name),
                    detail: format!("{status:<12}{}", p.id),
                    value: p.id.to_string(),
                    group,
                };
                (order, item)
            })
            .collect();
        rows.sort_by_key(|(order, _)| *order);
        self.picker = Some(Picker {
            kind: PickerKind::Provider,
            title: format!(" Hubungkan provider ({}) · ketik untuk mencari ", rows.len()),
            filter: String::new(),
            scroll_offset: std::cell::Cell::new(0),
            selected: 0,
            items: rows.into_iter().map(|(_, item)| item).collect(),
        });
    }

    fn open_models(&mut self) {
        if let Some(p) = config::preset(&self.cfg.provider) {
            let mut values: Vec<String> = p.models.iter().map(|s| s.to_string()).collect();
            if !values.contains(&self.cfg.model) && !self.cfg.model.is_empty() {
                values.insert(0, self.cfg.model.clone());
            }
            let selected = values.iter().position(|m| m == &self.cfg.model).unwrap_or(0);
            let items = values
                .into_iter()
                .map(|m| Item {
                    label: m.clone(),
                    detail: p.name.to_string(),
                    value: m,
                    group: "",
                })
                .collect();
            self.picker = Some(Picker {
                kind: PickerKind::Model,
                title: format!(" Pilih model {} (mengambil model live…) ", p.name),
                filter: String::new(),
                scroll_offset: std::cell::Cell::new(0),
                selected,
                items,
            });
            self.request_live_models();
        }
    }

    fn request_live_models(&self) {
        if self.busy {
            return;
        }
        let mut p = self.llm_params();
        if let Some(o) = p.as_object_mut() {
            o.insert("type".into(), json!("models.list"));
            o.insert("request_provider".into(), json!(self.cfg.provider));
        }
        self.send_agent(p);
    }

    fn open_theme_picker(&mut self) {
        self.theme_before_picker = Some((self.cfg.theme, self.cfg.use_custom_theme));
        let mut items: Vec<Item> = THEMES
            .iter()
            .enumerate()
            .map(|(i, t)| Item {
                label: t.name.to_string(),
                detail: format!("{} · nomor {}", if t.is_light() { "Terang" } else { "Gelap" }, i + 1),
                value: format!("idx:{i}"),
                group: "",
            })
            .collect();
        if let Some(c) = &self.cfg.custom_theme {
            items.push(Item {
                label: format!("{} (custom)", c.name),
                detail: "custom · dari config.toml".into(),
                value: "custom".into(),
                group: "",
            });
        }
        self.picker = Some(Picker {
            kind: PickerKind::Theme,
            title: format!(
                " {} Theme · ketik nama / 'gelap' / 'terang' · Enter simpan · Esc batal ",
                THEMES.len()
            ),
            filter: String::new(),
            scroll_offset: std::cell::Cell::new(0),
            selected: if self.cfg.use_custom_theme {
                items.len().saturating_sub(1)
            } else {
                self.cfg.theme.min(THEMES.len() - 1)
            },
            items,
        });
    }

    fn preview_picker_theme(&mut self) {
        if self.picker.as_ref().map(|p| p.kind) != Some(PickerKind::Theme) {
            return;
        }
        let value = self.picker.as_ref().and_then(|p| {
            p.visible()
                .get(p.selected.min(p.visible().len().saturating_sub(1)))
                .map(|i| i.value.clone())
        });
        if let Some(v) = value {
            let _ = self.apply_theme_by_name(&v);
        }
    }

    fn apply_theme_index(&mut self, i: usize) -> bool {
        if i >= THEMES.len() {
            return false;
        }
        self.cfg.theme = i;
        self.cfg.use_custom_theme = false;
        true
    }

    fn apply_theme_by_name(&mut self, q: &str) -> bool {
        let q = q.trim();
        if q == "custom" && self.cfg.custom_theme.is_some() {
            self.cfg.use_custom_theme = true;
            return true;
        }
        if let Some(index) = q.strip_prefix("idx:") {
            return index
                .parse::<usize>()
                .ok()
                .map(|i| self.apply_theme_index(i))
                .unwrap_or(false);
        }
        // Nomor yang dilihat pengguna dimulai dari 1 sesuai /theme list.
        if let Ok(n) = q.parse::<usize>() {
            return n >= 1 && self.apply_theme_index(n - 1);
        }
        if let Some((i, _)) = THEMES.iter().enumerate().find(|(_, t)| t.name.eq_ignore_ascii_case(q)) {
            return self.apply_theme_index(i);
        }
        let lower = q.to_lowercase();
        let prefix: Vec<usize> = THEMES
            .iter()
            .enumerate()
            .filter(|(_, t)| t.name.to_lowercase().starts_with(&lower))
            .map(|(i, _)| i)
            .collect();
        prefix.len() == 1 && self.apply_theme_index(prefix[0])
    }

    fn active_theme_number(&self) -> usize {
        self.cfg.theme % THEMES.len() + 1
    }

    fn show_theme_list(&mut self) {
        let mut lines = vec![format!(
            "Daftar {} theme bawaan (nomor dipakai di /theme <nomor>):",
            THEMES.len()
        )];
        for (i, t) in THEMES.iter().enumerate() {
            let tone = if t.is_light() { "terang" } else { "gelap" };
            lines.push(format!("{:>3}. {:<22} [{tone}]", i + 1, t.name));
        }
        lines.push("Contoh: /theme 19 · /theme Nord · /theme random · /theme light · /theme dark".into());
        self.sys(lines.join("\n"));
    }

    fn random_theme(&mut self) {
        use std::time::{SystemTime, UNIX_EPOCH};
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as usize)
            .unwrap_or(self.tick as usize)
            ^ (self.tick as usize).wrapping_mul(97);
        let step = seed % (THEMES.len() - 1) + 1;
        self.apply_theme_index((self.cfg.theme % THEMES.len() + step) % THEMES.len());
    }

    fn cycle_tone(&mut self, light: bool) {
        for step in 1..=THEMES.len() {
            let i = (self.cfg.theme + step) % THEMES.len();
            if THEMES[i].is_light() == light {
                self.apply_theme_index(i);
                return;
            }
        }
    }

    fn next_theme(&mut self) {
        if self.cfg.use_custom_theme {
            self.cfg.use_custom_theme = false;
            self.cfg.theme = 0;
        } else {
            self.cfg.theme = (self.cfg.theme + 1) % THEMES.len();
        }
        let _ = self.cfg.save();
        self.sys(format!("theme: {}", self.active_theme_name()));
    }

    fn active_theme_name(&self) -> String {
        if self.cfg.use_custom_theme {
            self.cfg
                .custom_theme
                .as_ref()
                .map(|c| c.name.clone())
                .unwrap_or_else(|| "Custom".into())
        } else {
            THEMES[self.cfg.theme % THEMES.len()].name.to_string()
        }
    }

    fn local_bash(&mut self, command: String) {
        if command.trim().is_empty() {
            return;
        }
        if self.plan {
            self.err("mode PLAN read-only: jalankan /build untuk shell");
            return;
        }
        self.auto_snapshot("shell-lokal");
        self.sys(format!("$ {command}"));
        let (cwd, tx) = (self.cwd.clone(), self.events_tx.clone());
        tokio::spawn(async move {
            let (out, ok) = tools::run_explicit(command, cwd).await;
            let _ = tx.send(AppEvent::LocalOutput(out, ok));
        });
    }

    fn run_local_tool(&mut self, name: &str, args: Value) {
        if self.plan && tools::classify(name, &args) != Risk::Auto {
            self.err("mode PLAN read-only: jalankan /build untuk mengubah file");
            return;
        }
        if tools::classify(name, &args) != Risk::Auto {
            self.auto_snapshot(name);
        }
        let (name_s, cwd, tx) = (name.to_string(), self.cwd.clone(), self.events_tx.clone());
        tokio::spawn(async move {
            let (out, ok) = tools::execute(name_s, args, cwd).await;
            let _ = tx.send(AppEvent::LocalOutput(out, ok));
        });
    }

    fn run_local_git(&mut self, argv: Vec<String>, mutating: bool) {
        if mutating && self.plan {
            self.err("mode PLAN read-only: jalankan /build untuk operasi git yang mengubah state");
            return;
        }
        self.sys(format!("$ git {}", argv.join(" ")));
        let (cwd, tx) = (self.cwd.clone(), self.events_tx.clone());
        tokio::spawn(async move {
            let (out, ok) = tools::run_git(argv, cwd).await;
            let _ = tx.send(AppEvent::LocalOutput(out, ok));
        });
    }

    fn compact_context(&mut self) {
        if self.busy {
            return self.sys("tunggu agent selesai dulu");
        }
        let mut p = self.llm_params();
        if let Some(o) = p.as_object_mut() {
            o.insert("type".into(), json!("compact"));
        }
        self.busy = true;
        self.send_agent(p);
    }

    fn show_context(&mut self) {
        let chars: usize = self.messages.iter().map(|m| m.to_string().len()).sum();
        self.sys(format!("Perkiraan konteks: ~{} token (dari {} pesan, {} karakter). Gunakan /compact bila percakapan sudah panjang.", chars / 4, self.messages.len(), chars));
    }

    fn retry_last(&mut self) {
        if let Some((idx, msg)) = self
            .messages
            .iter()
            .enumerate()
            .rev()
            .find(|(_, m)| m.get("role").and_then(Value::as_str) == Some("user"))
            .map(|(i, m)| (i, message_text(m)))
        {
            let text: String = msg.chars().take(500).collect();
            self.messages.truncate(idx);
            let rpc = self.session_state_rpc();
            self.send_agent(rpc);
            self.send_text(text);
        } else {
            self.sys("belum ada pesan pengguna untuk diulang");
        }
    }

    fn pin_path(&self) -> PathBuf {
        config::home().join("pins").join(format!("{}.txt", self.session_id))
    }
    fn show_pins(&mut self) {
        match fs::read_to_string(self.pin_path()) {
            Ok(s) if !s.trim().is_empty() => self.sys(format!("Catatan pin sesi:\n{s}")),
            _ => self.sys("belum ada pin; tambah dengan /pin <catatan>"),
        }
    }

    fn choose_picker(&mut self) {
        let Some(p) = self.picker.take() else { return };
        self.theme_before_picker = None;
        let visible = p.visible();
        let Some(item) = visible.get(p.selected.min(visible.len().saturating_sub(1))) else {
            return;
        };
        let value = item.value.clone();
        match p.kind {
            PickerKind::Model => {
                self.cfg.model = value;
                let _ = self.cfg.save();
                self.sys(format!("model diganti: {}", self.cfg.model));
            }
            PickerKind::Theme => {
                let _ = self.apply_theme_by_name(&value);
                self.cfg.save().ok();
                self.sys(format!("theme disimpan: {}", self.active_theme_name()));
            }
            PickerKind::Provider => {
                self.connect_provider_by_id(&value);
            }
            PickerKind::Bubble => self.set_bubble(&value),
            PickerKind::Command => {
                // Command yang butuh argumen ditaruh di input dulu untuk dilengkapi.
                if commands::needs_args(&value) {
                    self.set_input(format!("/{value} "));
                } else {
                    self.run_command(&value);
                }
            }
            PickerKind::Session => {
                if let Ok(s) = sessions::load(&value) {
                    self.load_session(s);
                }
            }
        }
    }

    fn finish_key_input(&mut self) {
        if let Some(ki) = self.key_input.take() {
            let key = ki.value.trim();
            if key.is_empty() {
                self.sys("API key kosong; batal");
                return;
            }
            match config::save_key(ki.preset.id, key) {
                Ok(()) => {
                    self.cfg.provider = ki.preset.id.to_string();
                    self.cfg.model = ki.preset.model.to_string();
                    self.cfg.base_url = None;
                    let _ = self.cfg.save();
                    self.sys(format!("{} terhubung · model {}", ki.preset.name, self.cfg.model));
                }
                Err(e) => self.err(format!("gagal menyimpan key: {e}")),
            }
        }
    }

    fn open_sessions(&mut self) {
        let cwd = self.cwd.display().to_string();
        let mut all = sessions::list();
        all.sort_by_key(|s| s.cwd != cwd);
        self.picker = Some(Picker {
            kind: PickerKind::Session,
            title: " Pilih sesi (ketik untuk filter) ".into(),
            filter: String::new(),
            scroll_offset: std::cell::Cell::new(0),
            selected: 0,
            items: all
                .into_iter()
                .map(|s| Item {
                    label: format!(
                        "{} {}",
                        if s.id == self.session_id { "✓" } else { " " },
                        if s.title.is_empty() { "(tanpa judul)" } else { &s.title }
                    ),
                    detail: format!("{} · {}", s.id, s.cwd),
                    value: s.id,
                    group: "",
                })
                .collect(),
        });
    }

    fn apply_session(&mut self, s: Session) {
        self.session_id = s.id;
        self.session_title = s.title;
        self.session_created = s.created;
        self.plan = s.plan;
        self.cfg.provider = s.provider;
        self.cfg.model = s.model;
        self.entries = s.entries.into_iter().map(entry_from_data).collect();
        self.messages = s.messages;
        self.usage_input = s.usage_input;
        self.usage_output = s.usage_output;
        self.usage_requests = s.usage_requests;
        self.prompt_queue.clear();
        self.turn_failed = false;
        self.tool_calls = 0;
        self.follow = true;
    }

    fn load_session(&mut self, s: Session) {
        if self.busy {
            return self.sys("tunggu agent selesai dulu");
        }
        self.save_session();
        self.apply_session(s);
        let rpc = self.session_state_rpc();
        self.send_agent(rpc);
        let _ = self.cfg.save();
        self.sys("sesi dimuat");
    }

    fn new_session(&mut self) {
        if self.busy {
            return self.sys("tunggu agent selesai dulu");
        }
        self.save_session();
        self.session_id = sessions::new_id();
        self.session_title.clear();
        self.session_created = sessions::now();
        self.entries.clear();
        self.messages.clear();
        self.prompt_queue.clear();
        self.usage_input = 0;
        self.usage_output = 0;
        self.usage_requests = 0;
        self.turn_failed = false;
        self.tool_calls = 0;
        self.follow = true;
        let rpc = self.session_state_rpc();
        self.send_agent(rpc);
        self.sys("sesi baru dimulai");
    }

    fn change_folder(&mut self, raw: &str) {
        if self.busy {
            return self.sys("tunggu agent selesai dulu sebelum pindah folder");
        }
        let expanded = expand_user_path(raw);
        let Ok(canon) = expanded.canonicalize() else {
            self.err(format!("folder tidak ditemukan: {raw}"));
            return;
        };
        if !canon.is_dir() {
            self.err("path bukan folder");
            return;
        }
        self.save_session();
        self.cwd = canon.clone();
        self.skills = skills::list(&self.cwd);
        let target_str = canon.display().to_string();
        if let Some(s) = sessions::last_for(&target_str) {
            self.apply_session(s);
            let _ = self.cfg.save();
            let rpc = self.session_state_rpc();
            self.send_agent(rpc);
            self.sys(format!(
                "folder kerja: {target_str} · sesi sebelumnya di folder ini dimuat"
            ));
        } else {
            self.session_id = sessions::new_id();
            self.session_title.clear();
            self.session_created = sessions::now();
            self.entries.clear();
            self.messages.clear();
            self.prompt_queue.clear();
            self.usage_input = 0;
            self.usage_output = 0;
            self.usage_requests = 0;
            self.turn_failed = false;
            let rpc = self.session_state_rpc();
            self.send_agent(rpc);
            self.sys(format!(
                "folder kerja: {target_str} · belum ada sesi sebelumnya, mulai sesi baru"
            ));
        }
    }

    fn session_snapshot(&self) -> Session {
        Session {
            id: self.session_id.clone(),
            title: self.session_title.clone(),
            cwd: self.cwd.display().to_string(),
            created: self.session_created,
            updated: sessions::now(),
            provider: self.cfg.provider.clone(),
            model: self.cfg.model.clone(),
            plan: self.plan,
            entries: self
                .entries
                .iter()
                .map(|e| EntryData {
                    kind: e.data_kind().to_string(),
                    text: if e.title.is_empty() {
                        e.text.clone()
                    } else {
                        format!("{}\n{}", e.title, e.text)
                    },
                })
                .collect(),
            messages: self.messages.clone(),
            usage_input: self.usage_input,
            usage_output: self.usage_output,
            usage_requests: self.usage_requests,
        }
    }

    fn export_command(&mut self, args: &[&str]) {
        let json_fmt = args.first().copied() == Some("json");
        let custom_path = if json_fmt || args.first() == Some(&"md") {
            args.get(1)
        } else {
            args.first()
        };
        let default_name = format!(
            "karsa-session-{}.{}",
            self.session_id,
            if json_fmt { "json" } else { "md" }
        );
        let target = self
            .cwd
            .join(custom_path.map(|s| s.to_string()).unwrap_or(default_name));
        if json_fmt {
            match serde_json::to_string_pretty(&self.session_snapshot()) {
                Ok(s) => match fs::write(&target, s) {
                    Ok(()) => self.sys(format!("sesi JSON diekspor (tanpa API key): {}", target.display())),
                    Err(e) => self.err(format!("gagal ekspor JSON: {e}")),
                },
                Err(e) => self.err(format!("gagal serialisasi JSON: {e}")),
            }
        } else {
            let mut out = format!(
                "# {}\n\n",
                if self.session_title.is_empty() {
                    "Sesi Karsa"
                } else {
                    &self.session_title
                }
            );
            for e in &self.entries {
                let h = match e.kind {
                    EntryKind::User => "## Pengguna\n",
                    EntryKind::Assistant => "## Karsa\n",
                    _ => "### Log\n",
                };
                out.push_str(&format!("{h}\n{}\n\n", e.text));
            }
            match fs::write(&target, out) {
                Ok(()) => self.sys(format!("diekspor: {}", target.display())),
                Err(e) => self.err(format!("gagal ekspor: {e}")),
            }
        }
    }

    fn import_session_file(&mut self, raw: &str) {
        let p = self.cwd.join(raw);
        let Ok(meta) = fs::metadata(&p) else {
            self.err(format!("file tidak ditemukan: {raw}"));
            return;
        };
        if meta.len() > 10 * 1024 * 1024 {
            self.err("file impor terlalu besar (maks 10 MB)");
            return;
        }
        match fs::read_to_string(&p)
            .ok()
            .and_then(|s| serde_json::from_str::<Session>(&s).ok())
        {
            Some(mut s) => {
                s.id = sessions::new_id();
                s.cwd = self.cwd.display().to_string();
                s.updated = sessions::now();
                s.title = format!("{} (import)", if s.title.is_empty() { "sesi" } else { &s.title });
                if sessions::save(&s).is_ok() {
                    self.load_session(s);
                    self.sys("impor sesi berhasil (API key tidak disalin karena memang tidak disimpan di file ekspor)");
                }
            }
            None => self.err("format JSON sesi tidak valid"),
        }
    }

    pub fn save_session(&self) {
        if !self.has_content() {
            return;
        }
        let _ = sessions::save(&self.session_snapshot());
    }
}

fn expand_user_path(raw: &str) -> PathBuf {
    if raw == "~" {
        return dirs::home_dir().unwrap_or_else(|| PathBuf::from("~"));
    }
    if let Some(rest) = raw.strip_prefix("~/") {
        if let Some(h) = dirs::home_dir() {
            return h.join(rest);
        }
    }
    PathBuf::from(raw)
}

/// Teks sebuah pesan, juga bila isinya gabungan teks dan foto.
fn message_text(m: &Value) -> String {
    match &m["content"] {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect(),
        _ => String::new(),
    }
}

/// Tambahkan isi/diff ke tampilan; yang dikirim ke model tetap hasil asli.
fn with_code(name: &str, args: &Value, output: &str) -> String {
    let get = |key: &str| args.get(key).and_then(Value::as_str);
    let Some(path) = get("path") else {
        return output.to_string();
    };
    let block = match name {
        "write_file" => get("content").map(|c| (crate::code::lang_of(path).to_string(), c.trim_end().to_string())),
        "edit_file" => get("old").zip(get("new")).map(|(old, new)| {
            let mark = |sign: &str, s: &str| s.lines().map(|l| format!("{sign} {l}")).collect::<Vec<_>>();
            let mut lines = mark("-", old);
            lines.extend(mark("+", new));
            ("diff".to_string(), lines.join("\n"))
        }),
        _ => None,
    };
    match block {
        Some((lang, body)) => format!("{output}\n```{lang} {path}\n{body}\n```"),
        None => output.to_string(),
    }
}

fn entry_from_data(d: EntryData) -> Entry {
    let kind = match d.kind.as_str() {
        "user" => EntryKind::User,
        "assistant" => EntryKind::Assistant,
        "error" => EntryKind::Error,
        "tool" => EntryKind::Tool,
        _ => EntryKind::System,
    };
    Entry {
        kind,
        title: String::new(),
        text: d.text,
    }
}

fn which_version(cmd: &str) -> String {
    std::process::Command::new(cmd)
        .arg("--version")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .next()
                .unwrap_or("ok")
                .to_string()
        })
        .unwrap_or_else(|| "tidak ditemukan".into())
}

impl App {
    /// Simpan sesi dan hentikan proses anak.
    pub fn close(&mut self) {
        self.save_session();
        if let Some(a) = &self.agent {
            a.shutdown();
        }
        self.jobs.stop_all();
    }

    /// Kirim riwayat sesi yang dilanjutkan ke agent.
    pub fn restore_agent_session(&mut self) {
        let rpc = self.session_state_rpc();
        self.send_agent(rpc);
        self.sys("Sesi sebelumnya di folder ini dimuat otomatis. Ketik /new untuk sesi baru.");
    }
}

pub async fn run(cfg: Config, resume: Option<Session>) -> Result<Option<update::UpdateRequest>> {
    let cwd = std::env::current_dir()?;
    let (tx, mut rx) = mpsc::unbounded_channel::<AppEvent>();
    let (agent, err) = match AgentHandle::spawn(&cwd, tx.clone()) {
        Ok(a) => (Some(a), None),
        Err(e) => (None, Some(format!("agent gagal dimulai: {e}"))),
    };
    let resumed = resume.is_some();
    let mut app = App::new(cfg, cwd, agent, tx.clone(), resume, err);
    if resumed {
        let rpc = app.session_state_rpc();
        app.send_agent(rpc);
        app.sys("Sesi sebelumnya di folder ini dimuat otomatis. Ketik /new untuk sesi baru, atau gunakan karsa --new.");
    }

    let mut terminal = ratatui::init();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = execute!(std::io::stdout(), DisableMouseCapture, DisableBracketedPaste);
        previous(info);
    }));
    let _ = execute!(std::io::stdout(), EnableMouseCapture, EnableBracketedPaste);
    let tx_input = tx.clone();
    std::thread::spawn(move || loop {
        let sent = if event::poll(Duration::from_millis(100)).unwrap_or(false) {
            match event::read() {
                Ok(Event::Key(k)) => tx_input.send(AppEvent::Key(k)),
                Ok(Event::Paste(s)) => tx_input.send(AppEvent::Paste(s)),
                Ok(Event::Mouse(m)) => tx_input.send(AppEvent::Mouse(m)),
                _ => Ok(()),
            }
        } else {
            tx_input.send(AppEvent::Tick)
        };
        if sent.is_err() {
            break;
        }
    });
    // Thread mouse terpisah tidak diperlukan: crossterm sudah membaca mouse pada event::read.
    let res = async {
        loop {
            terminal.draw(|f| ui::draw(f, &app))?;
            let Some(ev) = rx.recv().await else { break };
            app.on_event(ev);
            while let Ok(ev) = rx.try_recv() {
                app.on_event(ev);
            }
            if app.should_quit {
                break;
            }
        }
        Result::<()>::Ok(())
    }
    .await;
    let _ = execute!(std::io::stdout(), DisableMouseCapture, DisableBracketedPaste);
    ratatui::restore();
    app.save_session();
    if let Some(a) = &app.agent {
        a.shutdown();
    }
    app.jobs.stop_all();
    if app.update_request.is_some() {
        println!("\nKarsa ditutup untuk update.");
    } else if app.has_content() {
        logo::print_exit(
            &app.session_id,
            if app.session_title.is_empty() {
                "(tanpa judul)"
            } else {
                &app.session_title
            },
        );
    }
    res?;
    Ok(app.update_request)
}

#[cfg(test)]
mod command_catalog_tests {
    use super::*;

    #[tokio::test]
    async fn every_palette_command_routes_to_a_real_handler() {
        let dir = std::env::temp_dir().join(format!("karsa-cmd-test-{}", sessions::new_id()));
        let skill_src = dir.join("sample-skill");
        fs::create_dir_all(&skill_src).unwrap();
        fs::write(skill_src.join("SKILL.md"), "# Sample\nSkill uji").unwrap();
        let (tx, _rx) = mpsc::unbounded_channel();
        let _env = crate::config::TestEnv::new(dir.join("home"));
        let mut app = App::new(Config::default(), dir.clone(), None, tx, None, None);
        for c in commands::CMDS {
            app.entries.clear();
            app.busy = false;
            app.should_quit = false;
            let line = match c.name {
                "skill install" => format!("/skill install {}", skill_src.display()),
                "skill remove" => "/skill remove tidak-ada".into(),
                "rename" => "/rename judul uji".into(),
                "delete-session" => "/delete-session sesi-tidak-ada".into(),
                "cat" | "trash" => format!("/{} file-tidak-ada.txt", c.name),
                "find" => "/find needle".into(),
                "write" => "/write test.txt halo".into(),
                "edit" => "/edit tidak-ada.txt a => b".into(),
                "checkout" => "/checkout branch-uji".into(),
                "rewind" => "/rewind checkpoint-tidak-ada".into(),
                "checkpoint" => "/checkpoint uji-otomatis-test".into(),
                "plan-task" => "/plan-task membuat fitur".into(),
                _ => format!("/{}", c.name),
            };
            app.run_line(line);
            assert!(
                !app.entries
                    .iter()
                    .any(|e| e.text.contains("handler command belum tersedia")
                        || e.text.contains("perintah tidak dikenal")),
                "command {} tidak terhubung",
                c.name
            );
        }
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn saved_key_and_local_provider_connect_without_prompt_and_paste_stays_secret() {
        let dir = std::env::temp_dir().join(format!("karsa-connect-{}", sessions::new_id()));
        let _env = crate::config::TestEnv::new(dir.clone());
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut app = App::new(Config::default(), dir, None, tx, None, None);
        app.connect_provider_by_id("ollama");
        assert!(app.key_input.is_none() && app.cfg.provider == "ollama");
        config::save_key("venice", "k").unwrap();
        app.connect_provider_by_id("venice");
        assert!(app.key_input.is_none() && app.cfg.provider == "venice");
        app.key_input = Some(KeyInput {
            preset: config::preset("openai").unwrap(),
            value: String::new(),
        });
        app.on_event(AppEvent::Paste("sk-rahasia\n".into()));
        assert_eq!(app.key_input.as_ref().unwrap().value, "sk-rahasia");
        assert!(app.input.is_empty());
    }

    #[test]
    fn provider_picker_is_clean_and_nvidia_is_present() {
        let dir = std::env::temp_dir().join(format!("karsa-clean-picker-{}", sessions::new_id()));
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut app = App::new(Config::default(), dir, None, tx, None, None);
        app.run_command("connect");
        let items = &app.picker.as_ref().unwrap().items;
        assert!(items.len() >= 32);
        assert!(items.iter().any(|i| i.value == "nvidia"));
        assert!(items
            .iter()
            .all(|i| !i.detail.contains("http://") && !i.detail.contains("https://")));
    }
}

#[cfg(test)]
mod theme_selection_tests {
    use super::*;
    use tokio::sync::mpsc;

    #[test]
    fn numbers_names_and_random_cover_all_themes() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let mut app = App::new(
            Config::default(),
            std::env::current_dir().unwrap(),
            None,
            tx,
            None,
            None,
        );
        assert!(app.apply_theme_by_name("1"));
        assert_eq!(app.cfg.theme, 0);
        assert!(app.apply_theme_by_name(&THEMES.len().to_string()));
        assert_eq!(app.cfg.theme, THEMES.len() - 1);
        assert!(!app.apply_theme_by_name(&(THEMES.len() + 1).to_string()));
        assert!(app.apply_theme_by_name("tokyo"));
        assert_eq!(THEMES[app.cfg.theme].name, "Tokyo Night");
        let before = app.cfg.theme;
        app.random_theme();
        assert_ne!(before, app.cfg.theme);
        app.cycle_tone(true);
        assert!(THEMES[app.cfg.theme].is_light());
        app.cycle_tone(false);
        assert!(!THEMES[app.cfg.theme].is_light());
        app.show_theme_list();
        let last = app.entries.last().unwrap();
        assert!(last.text.contains("100.") && last.text.contains("1. Karsa"));
    }
}

#[cfg(test)]
mod core_v3_tests {
    use super::*;
    use std::sync::Mutex as StdMutex;
    static SEQ: StdMutex<u32> = StdMutex::new(0);

    fn test_app() -> (App, PathBuf, crate::config::TestEnv) {
        let n = *SEQ.lock().unwrap();
        let base = std::env::temp_dir().join(format!("karsa-v3-unit-{}-{n}", sessions::new_id()));
        fs::create_dir_all(&base).unwrap();
        let env = crate::config::TestEnv::new(base.join("home"));
        let (tx, _rx) = mpsc::unbounded_channel();
        let app = App::new(Config::default(), base.join("app"), None, tx, None, None);
        fs::create_dir_all(&app.cwd).unwrap();
        (app, base, env)
    }

    #[tokio::test]
    async fn deny_and_plan_cannot_be_overridden_by_allow() {
        let (mut app, base, _env) = test_app();
        app.plan = true;
        app.cfg.allow_rules.push("bash *".into());
        app.handle_tool_call(&json!({"id":"1","name":"bash","args":{"command":"touch should-not-exist"}}));
        assert!(app
            .entries
            .iter()
            .any(|e| e.text.contains("mode PLAN") && e.text.contains("/allow")));
        app.plan = false;
        app.cfg.deny_rules.push("read_file".into());
        app.handle_tool_call(&json!({"id":"2","name":"read_file","args":{"path":"x"}}));
        assert!(app.entries.iter().any(|e| e.text.contains("aturan /deny")));
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn preset_save_apply_and_json_roundtrip() {
        let (mut app, base, _env) = test_app();
        app.cfg.model = "model-pertama".into();
        app.run_command_args("preset", &["save", "favorit"]);
        app.cfg.model = "berubah".into();
        app.run_command_args("preset", &["favorit"]);
        assert_eq!(app.cfg.model, "model-pertama");
        app.entries.push(Entry {
            kind: EntryKind::User,
            title: String::new(),
            text: "pesan contoh".into(),
        });
        app.messages.push(json!({"role":"user","content":"pesan contoh"}));
        app.usage_input = 120;
        app.usage_output = 34;
        app.usage_requests = 2;
        app.export_command(&["json", "backup.json"]);
        let raw = fs::read_to_string(app.cwd.join("backup.json")).unwrap();
        assert!(!raw.contains("api_key"));
        let old_id = app.session_id.clone();
        app.import_session_file("backup.json");
        assert_ne!(app.session_id, old_id);
        assert_eq!(app.usage_input, 120);
        assert!(app.entries.iter().any(|e| e.text.contains("pesan contoh")));
        let _ = fs::remove_dir_all(base);
    }

    #[test]
    fn folder_switch_resumes_target_folder_session() {
        let (mut app, base, _env) = test_app();
        let other = base.join("app-b");
        fs::create_dir_all(&other).unwrap();
        let existing = Session {
            id: "sesi-target-folder".into(),
            title: "Milik B".into(),
            cwd: other.display().to_string(),
            created: 1,
            updated: sessions::now(),
            provider: "mock".into(),
            model: "mock-1".into(),
            plan: false,
            entries: vec![EntryData {
                kind: "user".into(),
                text: "CHAT KHUSUS B".into(),
            }],
            messages: vec![json!({"role":"user","content":"CHAT KHUSUS B"})],
            usage_input: 5,
            usage_output: 2,
            usage_requests: 1,
        };
        sessions::save(&existing).unwrap();
        app.change_folder(other.to_str().unwrap());
        assert_eq!(app.session_id, "sesi-target-folder");
        assert_eq!(app.usage_input, 5);
        assert!(app.entries.iter().any(|e| e.text == "CHAT KHUSUS B"));
        let _ = fs::remove_dir_all(base);
    }
}
