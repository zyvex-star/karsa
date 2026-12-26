pub struct Cmd {
    pub name: &'static str,
    pub desc: &'static str,
}

macro_rules! c {
    ($($name:literal => $desc:literal),* $(,)?) => { &[$(Cmd { name: $name, desc: $desc }),*] };
}

pub const CMDS: &[Cmd] = c![
    "help" => "Bantuan, kategori command, dan shortcut",
    "menu" => "Cari command per kategori (Ctrl+K)",
    "bubble" => "Template bubble chat: /bubble [nama|random|user <nama>|ai <nama>]",
    "notify" => "Notifikasi saat agent selesai: /notify on|off|test",
    "new" => "Mulai sesi baru",
    "save" => "Simpan sesi sekarang secara manual",
    "fork" => "Duplikat sesi menjadi sesi baru dengan history yang sama",
    "sessions" => "Pilih atau lanjutkan sesi tersimpan",
    "search-sessions" => "Cari sesi: /search-sessions <kata kunci>",
    "rename" => "Ganti judul sesi: /rename <judul>",
    "delete-session" => "Hapus file sesi lain: /delete-session <id>",
    "models" => "Pilih model (otomatis refresh dari server bila didukung)",
    "connect" => "Pilih provider atau /connect <id> <api_key>",
    "providers" => "Buka daftar semua provider",
    "disconnect" => "Hapus API key provider aktif",
    "key-status" => "Status API key seluruh provider (tanpa menampilkan key)",
    "mode" => "Ganti mode PLAN / BUILD",
    "plan" => "Mode PLAN: read-only",
    "build" => "Mode BUILD: boleh mengubah file",
    "auto-edit" => "Aktif/nonaktifkan auto-edit file",
    "permissions" => "Alias ganti mode auto-edit file",
    "theme" => "Pilih 100 theme (preview): /theme [nama|nomor|random|list]",
    "theme-next" => "Ganti ke theme berikutnya",
    "temperature" => "Lihat/atur temperature: /temperature <0.0-2.0|auto>",
    "base-url" => "Lihat/atur base URL override: /base-url <url|reset>",
    "max-turns" => "Batas putaran tool per giliran: /max-turns <1-100>",
    "config" => "Tampilkan config.toml aktif",
    "version" => "Informasi versi dan platform",
    "doctor" => "Periksa Python, git, runtime agent, dan provider",
    "status" => "Status sesi, provider, model, mode, dan konteks",
    "context" => "Perkiraan pemakaian token konteks",
    "compact" => "Ringkas konteks percakapan panjang",
    "hide-history" => "Kosongkan tampilan log tanpa menghapus konteks model",
    "retry" => "Kirim ulang pesan pengguna terakhir",
    "bookmark" => "Simpan jawaban assistant terakhir ke bookmarks",
    "bookmarks" => "Lihat bookmarks jawaban tersimpan",
    "pin" => "Sematkan catatan: /pin <teks> (tanpa teks = lihat)",
    "pins" => "Lihat semua catatan yang disematkan untuk sesi",
    "unpin" => "Hapus semua catatan pin sesi ini",
    "export" => "Ekspor percakapan ke Markdown",
    "skills" => "Daftar skill terpasang",
    "skill install" => "Pasang skill global: /skill install <sumber> [--local]",
    "skill remove" => "Hapus skill: /skill remove <nama>",
    "init" => "Buat atau perbarui AGENTS.md proyek",
    "ls" => "Daftar file lokal: /ls [folder]",
    "tree" => "Daftar pohon file (maks 300): /tree [folder]",
    "cat" => "Baca file lokal: /cat <path>",
    "find" => "Cari teks di proyek: /find <teks>",
    "write" => "Tulis file langsung: /write <path> <isi>",
    "edit" => "Edit file langsung: /edit <path> <lama> => <baru>",
    "trash" => "Pindahkan file ke trash Karsa (bukan hapus permanen): /trash <path>",
    "diff" => "Lihat git diff dan status working tree",
    "git-status" => "git status singkat",
    "git-log" => "20 commit terakhir (oneline)",
    "git-show" => "Tampilkan commit HEAD dan stat file",
    "git-branch" => "Daftar branch atau buat: /git-branch [nama-baru]",
    "git-untracked" => "Daftar file untracked yang belum di-git-add",
    "stash" => "Simpan perubahan ke git stash push -u",
    "checkout" => "Pindah branch: /checkout <branch>",
    "pull" => "Jalankan git pull --ff-only di folder ini",
    "push" => "Push ke remote (butuh konfirmasi argumen): /push confirm",
    "commit" => "Agent memeriksa diff dan membuat commit dengan izin",
    "review" => "Code review read-only atas perubahan git",
    "security" => "Audit keamanan kode, dependency, dan secret",
    "test" => "Deteksi dan jalankan test proyek",
    "fix" => "Jalankan test dan perbaiki penyebab error",
    "lint" => "Jalankan linter/typecheck lalu perbaiki temuan",
    "format" => "Format kode sesuai tooling proyek",
    "docs" => "Buat atau perbarui dokumentasi proyek",
    "refactor" => "Rencanakan dan lakukan refactor aman",
    "optimize" => "Analisis bottleneck lalu optimasi terukur",
    "deps" => "Audit dependency usang dan risiko upgrade",
    "explain" => "Jelaskan arsitektur atau path: /explain [file/folder]",
    "arch" => "Jelaskan arsitektur sistem dan aliran data",
    "plan-task" => "Buat rencana implementasi tanpa edit: /plan-task <tujuan>",
    "implement" => "Mode BUILD lalu implementasikan rencana terakhir",
    "todo" => "Ekstrak daftar pekerjaan lanjutan dari percakapan",
    "summarize" => "Ringkas progres proyek dan keputusan saat ini",
    "changelog" => "Susun draft changelog dari commit terbaru",
    "pr" => "Buat draft judul dan deskripsi pull request",
    "update" => "Perbarui Karsa ke versi terbaru",
    "quit" => "Simpan sesi, keluar, dan tampilkan ASCII logo",
    "copy" => "Salin jawaban assistant terakhir ke clipboard sistem",
    "cwd" => "Tampilkan working directory aktif",
    "project-stats" => "Statistik jumlah file dan baris per ekstensi (maks 5000 file)",
    "git-reflog" => "Lihat 15 entri terakhir dari git reflog",
    "agents-file" => "Tampilkan isi AGENTS.md proyek",
    "reload-skills" => "Muat ulang daftar skill tanpa restart",
    "reload-config" => "Muat ulang config.toml tanpa restart",
    "shortcuts" => "Daftar shortcut keyboard lengkap",
    "checkpoint" => "Buat snapshot file proyek: /checkpoint [label]",
    "checkpoints" => "Daftar snapshot/checkpoint sesi ini",
    "rewind" => "Kembalikan file ke checkpoint: /rewind [nomor|id|label]",
    "queue" => "Antrekan prompt setelah tugas agent selesai: /queue <teks>",
    "queue-list" => "Lihat antrean prompt yang menunggu",
    "queue-clear" => "Hapus semua prompt yang masih mengantre",
    "allow" => "Tambah aturan izin tool/pola: /allow <tool atau pola>",
    "deny" => "Tambah aturan tolak tool/pola: /deny <tool atau pola>",
    "permissions-list" => "Lihat aturan allow/deny aktif dan izin sesi",
    "permissions-reset" => "Reset aturan allow/deny dan izin sesi",
    "cd" => "Pindah working directory: /cd <folder>",
    "preset" => "Simpan/pakai/hapus preset provider: /preset save|del|nama",
    "presets" => "Daftar preset kombinasi provider/model tersimpan",
    "usage" => "Token input/output dan request asli dari respons API",
    "bg" => "Jalankan proses panjang di background: /bg <perintah>",
    "jobs" => "Daftar proses background dan statusnya",
    "logs" => "Baca output proses background: /logs <id>",
    "kill" => "Hentikan proses background: /kill <id>",
    "blame" => "Lihat git blame file: /blame <path>",
    "fetch" => "Ambil dan ekstrak teks dari URL: /fetch <url http/https>",
    "import" => "Impor sesi JSON: /import <path.json>",


];

pub fn needs_args(name: &str) -> bool {
    matches!(
        name,
        "rename"
            | "delete-session"
            | "cat"
            | "find"
            | "write"
            | "edit"
            | "trash"
            | "checkout"
            | "plan-task"
            | "skill install"
            | "skill remove"
    )
}

pub const GROUPS: &[(&str, &[&str])] = &[
    (
        "Umum",
        &[
            "help",
            "menu",
            "shortcuts",
            "status",
            "version",
            "doctor",
            "update",
            "notify",
            "quit",
        ],
    ),
    (
        "Sesi",
        &[
            "new",
            "sessions",
            "search-sessions",
            "save",
            "rename",
            "fork",
            "delete-session",
            "export",
            "import",
            "bookmark",
            "bookmarks",
            "pin",
            "pins",
            "unpin",
            "copy",
        ],
    ),
    (
        "Model & provider",
        &[
            "connect",
            "providers",
            "models",
            "disconnect",
            "key-status",
            "base-url",
            "temperature",
            "preset",
            "presets",
            "usage",
        ],
    ),
    (
        "Mode & izin",
        &[
            "mode",
            "plan",
            "build",
            "auto-edit",
            "permissions",
            "allow",
            "deny",
            "permissions-list",
            "permissions-reset",
            "max-turns",
        ],
    ),
    (
        "Tampilan & konfigurasi",
        &[
            "theme",
            "theme-next",
            "bubble",
            "hide-history",
            "config",
            "reload-config",
        ],
    ),
    (
        "Konteks & antrean",
        &["context", "compact", "retry", "queue", "queue-list", "queue-clear"],
    ),
    (
        "Skill",
        &[
            "skills",
            "skill install",
            "skill remove",
            "reload-skills",
            "init",
            "agents-file",
        ],
    ),
    (
        "File",
        &[
            "ls",
            "tree",
            "cat",
            "find",
            "write",
            "edit",
            "trash",
            "cwd",
            "cd",
            "project-stats",
            "checkpoint",
            "checkpoints",
            "rewind",
        ],
    ),
    (
        "Git",
        &[
            "diff",
            "git-status",
            "git-log",
            "git-show",
            "git-branch",
            "git-untracked",
            "git-reflog",
            "blame",
            "checkout",
            "stash",
            "pull",
            "push",
            "commit",
            "changelog",
            "pr",
        ],
    ),
    (
        "Tugas AI",
        &[
            "review",
            "security",
            "test",
            "fix",
            "lint",
            "format",
            "docs",
            "refactor",
            "optimize",
            "deps",
            "explain",
            "arch",
            "plan-task",
            "implement",
            "todo",
            "summarize",
        ],
    ),
    ("Proses & web", &["bg", "jobs", "logs", "kill", "fetch"]),
];

/// Urutan dan judul kategori sebuah command.
pub fn group(name: &str) -> (usize, &'static str) {
    GROUPS
        .iter()
        .enumerate()
        .find(|(_, (_, names))| names.contains(&name))
        .map_or((GROUPS.len(), "Lainnya"), |(i, (title, _))| (i, *title))
}

pub fn matches(query: &str) -> Vec<&'static Cmd> {
    let q = query.to_lowercase();
    let mut prefix = Vec::new();
    let mut contains = Vec::new();
    for cmd in CMDS {
        if q.is_empty() || cmd.name.starts_with(&q) {
            prefix.push(cmd);
        } else if cmd.name.contains(&q) {
            contains.push(cmd);
        }
    }
    prefix.extend(contains);
    // Kata dari deskripsi juga bisa dipakai mencari, mis. "/branch" atau "/hapus".
    for cmd in CMDS {
        if cmd.desc.to_lowercase().contains(&q) && !prefix.iter().any(|c| c.name == cmd.name) {
            prefix.push(cmd);
        }
    }
    if q.is_empty() {
        prefix.sort_by_key(|c| group(c.name).0);
    }
    prefix
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_command_has_a_category_and_is_searchable_by_description() {
        for cmd in CMDS {
            assert_ne!(group(cmd.name).1, "Lainnya", "{}", cmd.name);
        }
        assert!(matches("notifikasi").iter().any(|c| c.name == "notify"));
    }

    #[test]
    fn command_catalog_is_large_and_unique() {
        assert!(CMDS.len() >= 108);
        for (i, cmd) in CMDS.iter().enumerate() {
            assert!(!CMDS[..i].iter().any(|x| x.name == cmd.name));
        }
        assert_eq!(matches("up")[0].name, "update");
    }
}
