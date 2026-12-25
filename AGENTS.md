# Karsa — catatan pengembangan

- `src/` (Rust): TUI, sesi, skill, policy izin, `snapshots.rs` (checkpoint file), `jobs.rs` (proses background), konfigurasi provider/theme/preset, dan eksekusi semua tools.
- `python/karsa_agent/` (Python >=3.9 stdlib): loop LLM OpenAI-compatible / Anthropic, pencatatan `usage`, pengambilan model, dan fetch URL ber-thread dengan stdout lock.
- Python di-embed melalui `PY_FILES` di `src/agent.rs`; bila menambah file `.py` baru daftarkan di sana.
- RPC Rust→Python: `chat.send`, `session.set` (membawa `usage`), `compact`, `models.list`, `web.fetch` (asinkron thread), `shutdown`. Event utama: `assistant`, `tool_call`, `turn_done` (membawa `usage`), `turn_error`, `models_result`, `fetch_result`.
- CLI default `karsa` otomatis melanjutkan `sessions::last_for(cwd)`; `karsa --new` memaksa sesi baru. Auto-resume adalah perilaku inti, jangan dikembalikan ke hanya-saat `-c`.
- Urutan policy tool di App: blok keamanan bawaan/`deny` → mode PLAN untuk non-`Risk::Auto` → allow eksplisit/auto-edit/izin sesi → jalankan.
- Setiap item di `commands::CMDS` wajib punya handler di `run_command_args`; test `every_palette_command_routes_to_a_real_handler` menjaganya.
- Test yang mengubah `KARSA_HOME` wajib memakai `config::TestEnv` (lock + restore otomatis).
- Verifikasi: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `python -m unittest discover -s python -v`.
