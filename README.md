# Karsa

**Karsa** adalah AI coding agent terminal yang dibangun dari nol dengan **Rust** (TUI, sesi, skill, permission, updater, dan eksekusi tools) + **Python stdlib** (loop LLM dan HTTP provider). Kode Python di-embed ke binary sehingga pengguna hanya membutuhkan Python 3.9+—tanpa `pip install` library LLM.

Ketik `/menu` (`Ctrl+K`) untuk mencari command, `@` untuk memilih skill atau file, dan `/bubble` untuk memilih tampilan chat. Riwayat perubahan ada di [CHANGELOG.md](CHANGELOG.md).

## Karsa di browser

Jalankan `karsa run` di folder proyek, lalu salin link yang muncul ke Chrome. Semua command tersedia, dan tombol 📷 mengirim foto ke model yang mendukung gambar. Server hanya mendengarkan di `127.0.0.1` dan dikunci token acak; jangan bagikan link-nya. Port bisa diganti dengan `karsa run --port 8080`.

## Website

Website resmi ada di `website/` (HTML statis, tanpa proses build). Buka `website/index.html`, atau unggah isi folder itu ke hosting statis mana pun.

## Instal & jalankan dari source

```sh
cargo build --release
./target/release/karsa doctor
./target/release/karsa

# atau pasang ke ~/.cargo/bin
cargo install --locked --path .
karsa
```

Opsi CLI: `karsa -c` (lanjut sesi terakhir folder ini), `karsa -s <id>` (lanjut sesi tertentu), `karsa doctor`, `karsa update`, dan `karsa session list|delete`.

## Otomatis melanjutkan chat per folder (perilaku default baru)

Jalankan `karsa` **tanpa opsi** di dalam folder proyek. Karsa mencari sesi terakhir yang `cwd`-nya cocok dengan folder tersebut (jalur kanonis/symlink juga dicocokkan) lalu memuat pesan, tampilan chat, model/provider sesi, dan statistik tokennya.

```sh
mkdir -p ~/app
cd ~/app
karsa          # ngobrol lalu Ctrl+C untuk keluar

cd ~
cd ~/app
karsa          # chat ~/app sebelumnya langsung muncul otomatis
```

- Di folder lain seperti `~/lain`, `karsa` hanya melanjutkan sesi milik `~/lain`—riwayat folder tidak bercampur.
- Ingin mulai bersih meski ada sesi lama: **`karsa --new`** atau dari dalam TUI **`/new`**.
- **`/cd <folder>`** menyimpan sesi folder lama lalu berpindah ke folder baru; bila folder tujuan sudah punya sesi, sesi itu otomatis dimuat.
- Binary tetap bernama **`karsa`** (proyek ini bukan Cakra). Jika kamu ingin bisa mengetik `cakra` sebagai panggilan yang sama di Termux dan belum memiliki binary Cakra lain, tambahkan alias `alias cakra='karsa'` ke `~/.bashrc`; auto-resume tetap mengikuti folder kerja, bukan nama alias.

## 35 provider

Default adalah **Mock** agar semua fitur TUI dapat dicoba tanpa API key. Untuk provider ber-key, `/connect` membuka input key yang disembunyikan dan menyimpannya ke `~/.karsa/auth.json` (`chmod 600` di Unix). Jika key sudah tersedia dari environment atau penyimpanan lokal, provider langsung diaktifkan.

Format cepat dari keyboard:

```text
/connect <provider-id> <api_key>
/connect custom <base_url> <model> [api_key]
```

| Grup | ID provider dan nama | Env API key utama |
|---|---|---|
| Utama | `nvidia` NVIDIA NIM, `openai` OpenAI, `anthropic` Anthropic, `gemini` Google Gemini, `deepseek` DeepSeek, `mistral` Mistral, `xai` xAI Grok, `groq` Groq, `cohere` Cohere, `perplexity` Perplexity | `NVIDIA_API_KEY` (atau `NIM_API_KEY`), `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `GEMINI_API_KEY` (atau `GOOGLE_API_KEY`), `DEEPSEEK_API_KEY`, `MISTRAL_API_KEY`, `XAI_API_KEY`, `GROQ_API_KEY`, `COHERE_API_KEY`, `PERPLEXITY_API_KEY` |
| Router & compute cloud | `openrouter` OpenRouter, `huggingface` Hugging Face Inference, `together` Together AI, `fireworks` Fireworks AI, `cerebras` Cerebras, `nebius` Nebius, `siliconflow` SiliconFlow, `sambanova` SambaNova, `novita` Novita AI, `deepinfra` DeepInfra, `vercel` Vercel AI Gateway, `venice` Venice AI | `OPENROUTER_API_KEY`, `HF_TOKEN` (juga `HF_API_TOKEN`/`HUGGINGFACE_HUB_TOKEN`), `TOGETHER_API_KEY`, `FIREWORKS_API_KEY`, `CEREBRAS_API_KEY`, `NEBIUS_API_KEY`, `SILICONFLOW_API_KEY`, `SAMBANOVA_API_KEY`, `NOVITA_API_KEY`, `DEEPINFRA_API_KEY`, `AI_GATEWAY_API_KEY`, `VENICE_API_KEY` |
| Asia & region | `moonshot` Kimi global, `moonshot-cn` Kimi China, `qwen` Alibaba DashScope, `zai` Z.ai internasional, `glm-cn` Zhipu China, `minimax` MiniMax | `MOONSHOT_API_KEY`, `DASHSCOPE_API_KEY` (atau `QWEN_API_KEY`), `ZAI_API_KEY`, `ZHIPUAI_API_KEY`, `MINIMAX_API_KEY` |
| Lokal / self-hosted | `ollama` Ollama lokal, `ollama-cloud` Ollama Cloud, `lmstudio` LM Studio, `vllm` vLLM, `llamacpp` llama.cpp | Umumnya tanpa key untuk lokal; `OLLAMA_API_KEY` untuk Ollama Cloud; `KARSA_API_KEY` untuk override global |
| Umum | `mock` offline simulator, `custom` endpoint OpenAI-compatible apa pun | — / `CUSTOM_API_KEY` |

Catatan kompatibilitas:

- Mayoritas preset memakai protokol **OpenAI Chat Completions**; Anthropic memakai **Messages API** native. Keduanya mendukung alur tool call.
- Server lokal tanpa API key tidak diberi header `Authorization` kosong.
- Parameter `temperature` bersifat opsional (`auto` secara default) supaya model reasoning yang membatasi temperatur tetap kompatibel. Ubah dengan `/temperature 0.7` atau `/temperature auto`.
- History menyimpan field tambahan dari respons assistant dan objek tool call utuh, lalu mengembalikannya ke provider.
- Daftar model bawaan adalah fallback. Ketik **`/models`** untuk mengambil daftar live dari `GET /models` provider dan memilihnya di picker. Bisa juga langsung mengetik `/model <model-id>`.
- Untuk endpoint non-preset atau Azure/vLLM remote dengan URL khusus: `/base-url <url>` untuk override sementara, `/base-url reset` untuk kembali ke URL preset, atau `/connect custom ...`.

## 110 command `/`

Palette `/` bisa dicari, di-scroll, dilengkapi `Tab`, dan dijalankan `Enter`. Command dengan argumen otomatis menyisakan spasi setelah dipilih.

### Sesi, konteks & ekspor/impor
`/new` · `/save` · `/fork` · `/sessions` · `/search-sessions` · `/rename` · `/delete-session` · `/export [md|json] [file]` · `/import <file.json>` · `/hide-history` · `/status` · `/context` · `/compact` · `/retry` · `/usage`

`/export json` tidak pernah memasukkan API key. `/import` memberi sesi impor ID baru agar tidak menimpa sesi yang sudah ada. `/usage` memakai field token yang benar-benar dikirim provider pada response API (provider tanpa field `usage` dapat menampilkan 0).

### Checkpoint dan keamanan file (baru di 0.3.0)
- **`/checkpoint [label]`** — snapshot manual file proyek ke `~/.karsa/snapshots/<sesi>/`.
- **`/checkpoints`** — daftar checkpoint sesi terbaru, lengkap dengan nomor dan ID pendek.
- **`/rewind [nomor|id|label]`** — mengembalikan isi file ke checkpoint tersebut. Bila tanpa argumen, memakai checkpoint terbaru selain backup pra-rewind.

Snapshot **otomatis** juga dibuat tepat sebelum `write_file`, `edit_file`, shell non-read-only, `/write`, `/edit`, `!cmd`, dan `/trash`. Saat `/rewind` dijalankan, Karsa membuat checkpoint pengaman kondisi sesaat sebelum rewind, dan file yang baru dibuat setelah checkpoint dipindahkan ke subfolder penyelamatan `file-baru-disisihkan` (bukan dihapus permanen).

Batas snapshot demi keamanan memori/disk: maks 8.000 file, total 80 MB, per file maks 4 MB; `.git`, `target`, `node_modules`, virtualenv, dan cache build tidak disalin. Maksimal 40 checkpoint per sesi disimpan. Snapshot adalah backup lokal terbaik-effort, bukan pengganti commit git; bila project terlalu besar dan snapshot gagal, peringatan muncul di status bar. Jalankan `/rewind` saat mode BUILD dan agent sedang diam.

### Antrean prompt (baru di 0.3.0)
- **`/queue <prompt>`** — jika agent sibuk masuk antrean, jika diam langsung dijalankan.
- **`/queue-list`** — daftar prompt yang menunggu.
- **`/queue-clear`** — batalkan antrean tanpa mematikan giliran yang sedang berjalan.

Setelah giliran selesai sukses, antrean pertama otomatis dikirim. Bila giliran berakhir dengan error, antrean dijeda dan jumlahnya diberitahukan agar tidak meneruskan perintah di tengah kegagalan.

### Aturan izin allow/deny (baru di 0.3.0)
- **`/allow <tool atau pola>`** — contoh `/allow write_file` atau `/allow bash cargo test*`.
- **`/deny <tool atau pola>`** — contoh `/deny read_file` atau `/deny bash rm *`. Pola mendukung wildcard `*` dan `?`.
- **`/permissions-list`** — lihat aturan tersimpan dan izin sesi dari tombol `a`.
- **`/permissions-reset`** — hapus seluruh aturan allow/deny dan izin sesi.

Urutan prioritas tegas: policy bahaya bawaan dan `/deny` selalu mengalahkan izin lain → mode PLAN memblokir semua mutasi → baru `/allow`, auto-edit, dan izin sesi diperiksa. Aturan allow/deny disimpan di `~/.karsa/config.toml` dan tidak dihapus saat restart.

### Folder kerja & preset provider (baru di 0.3.0)
- **`/cd <folder>`** — pindah working directory langsung dari TUI (mendukung `~/...`), menyimpan sesi lama, dan memuat sesi tujuan bila sudah ada.
- **`/preset save <nama>`** — simpan kombinasi provider, model, dan base URL aktif.
- **`/preset <nama>`** — aktifkan preset.
- **`/preset del <nama>`** — hapus preset.
- **`/presets`** — daftar preset tersimpan.

Preset tidak menyalin API key; key tetap diambil dari `auth.json` atau environment key provider.

### Proses background (baru di 0.3.0)
- **`/bg <perintah>`** — jalankan server/script panjang di background pada mode BUILD dan dapatkan nomor job.
- **`/jobs`** — daftar job, PID, status, dan perintah.
- **`/logs <id>`** — baca output stdout/stderr (buffer dibatasi dan dipotong dari bagian lama bila melebihi 200 KB).
- **`/kill <id>`** — hentikan proses beserta process group / process tree (bukan hanya shell pembungkus).

Semua proses background yang masih berjalan dihentikan saat Karsa ditutup agar tidak menjadi proses yatim. Mode PLAN tidak mengizinkan `/bg`.

### File, diff, git & web
`/ls` · `/tree` · `/cat` · `/find` · `/write` · `/edit` · `/trash` · `/cwd` · `/project-stats` · `/agents-file` · `/diff [file|staged]` · `/blame <file>` · `/git-status` · `/git-log` · `/git-show` · `/git-branch` · `/git-untracked` · `/git-reflog` · `/stash` · `/checkout` · `/pull` · `/push confirm` · `/commit` · **`/fetch <url>`**

`/fetch` mengambil URL http/https dengan timeout 20 detik, maksimal unduh 2 MB, mengekstrak teks HTML (membuang `script`, `style`, `noscript`), lalu menampilkan maksimal 40.000 karakter di log. Fetch berjalan di thread Python dengan penulisan stdout ber-lock sehingga output JSON protokol tidak tercampur.

### Provider, konfigurasi, mode & theme
`/connect` · `/providers` · `/disconnect` · `/key-status` · `/models` · `/model <id>` · `/base-url` · `/temperature` · `/max-turns` · `/config` · `/doctor` · `/version` · `/mode` · `/plan` · `/build` · `/auto-edit` · `/permissions` · `/theme` · `/theme-next` · `/shortcuts`

### Workflow AI & catatan
`/init` · `/review` · `/security` · `/test` · `/fix` · `/lint` · `/format` · `/docs` · `/refactor` · `/optimize` · `/deps` · `/explain` · `/arch` · `/plan-task` · `/implement` · `/todo` · `/summarize` · `/changelog` · `/pr` · `/bookmark` · `/bookmarks` · `/pin` · `/pins` · `/unpin` · `/skills` · `/skill install` · `/skill remove` · `/reload-skills` · `/reload-config` · `/copy` · `/update` · `/quit` · `/help`

Pintasan: `@path/file` atau `@skill` dalam pesan, `!cmd` untuk shell lokal, `Tab` mode, `PgUp/PgDn` gulir, `Esc` batalkan, `Ctrl+C` saat diam keluar dengan ASCII logo. Command `/mcp`, streaming SSE penuh, input gambar multimodal, dan subagent paralel **belum diaktifkan** karena membutuhkan subsistem protokol/modalitas terpisah—bukan command kosong.

## 100 theme bawaan + custom theme + live preview

Pilihan bawaan ada **50**, terdiri dari theme gelap dan terang:

Karsa · Sakura · Terang · Tokyo Night · Catppuccin · Nord · Dracula · Gruvbox · Solarized Dark · Solarized Light · Monokai · One Dark · Rosé Pine · Cyberpunk · Matrix · Oceanic · Ember · High Contrast · Everforest · Everforest Light · Ayu Dark · Ayu Mirage · Ayu Light · Night Owl · Palenight · Synthwave · Horizon · Cobalt · Moonlight · Blueberry · Matcha · Forest Night · Desert Sand · Paper · Sepia · Atelier Cave · Atom One Light · GitHub Dark · GitHub Light · Melange · Kanagawa Wave · Kanagawa Lotus · Bamboo · Flamingo · Mint Breeze · Violet Haze · Sunset · Glacier · Lava · Kopi Karsa.

Cara memilih:

- Ketik **`/theme`** untuk membuka picker bergambar contoh warna. Setiap baris punya dua blok warna palet dan label **Gelap/Terang** serta nomor.
- Saat berpindah dengan `↑/↓`, warna TUI langsung **preview**. `Enter` menyimpan; `Esc` membatalkan.
- Di kotak filter picker, ketik nama, nomor, atau kata **`gelap`** / **`terang`** untuk memfilter tema.
- **`/theme list`** menampilkan semua nama dan nomornya dalam dua kolom.
- **`/theme <nomor>`** memilih berdasarkan nomor 1–50, misalnya `/theme 19`.
- **`/theme <nama>`** menerima nama lengkap atau awalan unik, misalnya `/theme Nord` atau `/theme tokyo`.
- **`/theme random`** memilih theme acak (selalu berpindah ke theme lain), **`/theme next`** berikutnya, **`/theme light`** theme terang berikutnya, dan **`/theme dark`** theme gelap berikutnya.
- Warna teks pesan pengguna otomatis gelap/terang berdasarkan luminans `bg` dan sudah diuji rasio kontrasnya untuk semua 50 palet.

Theme custom tetap dapat ditambahkan di `~/.karsa/config.toml` (contoh di `config.example.toml`):

```toml
use_custom_theme = true

[custom_theme]
name = "Palet Saya"
accent = "#7ee7c9"
second = "#84a8ff"
bg = "#10141d"
panel = "#1d2636"
```

Setelah menyimpan file, ketik `/reload-config` lalu `/theme custom` (atau buka `/theme`, custom juga muncul di bagian bawah picker).

## Bubble chat

`/bubble` membuka 150 template (15 bingkai × 10 gaya) dengan pratinjau langsung. Contoh: `/bubble heavy-badge`, `/bubble random`, `/bubble user Aku`, `/bubble ai Robo`, `/bubble reset`.

## `/update` dan rilis

`/update` menyimpan sesi, menutup TUI, dan menunggu proses lama benar-benar keluar sebelum updater mengganti binary. Metode otomatis: binary installer, Cargo, npm, pipx, atau virtualenv pip.

Untuk binary installer/Cargo, isi repo GitHub rilis kamu di `~/.karsa/config.toml`:

```toml
update_repo = "username/repo-kamu"
```

atau set `KARSA_REPO`. Sebelum publikasi, jalankan `sh scripts/set-repo.sh user/repo` untuk mengganti placeholder `zyvex-star/karsa`. Workflow GitHub `Release` menghasilkan binary Windows, Linux, macOS dan `SHA256SUMS`; installer memverifikasi checksum tersebut.

## Struktur data

Seluruh state lokal berada di `~/.karsa` (atau folder `$KARSA_HOME`): `config.toml`, `auth.json`, `sessions/*.json`, `pins/*.txt`, `bookmarks.md`, `skills/`, `trash/`, dan runtime Python hasil ekstraksi binary.
