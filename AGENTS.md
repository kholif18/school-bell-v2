# School Bell v2 (Rust/GNU/Linux) — Project Instructions

Panduan lengkap ada di **`.opencode/agent/AGENTS.md`** (struktur direktori,
peta migrasi dari Python v1, semantik autostart vs scheduler, konvensi
database, pola GUI/web, quality gate). **Baca file itu sebelum mengubah kode.**
Skill tugas spesifik ada di `.opencode/skills/` (`school-bell-rs`, `ui-ux`,
`frontend-design`, `backend`, `database-sqlite`, `scheduler-audio-linux`,
`testing-quality`, `packaging-linux`).

## Aturan keras

- **Bahasa**: balas user dalam Bahasa Indonesia (kecuali user menulis English).
  Doc comment di kode juga Indonesia.
- **Git**: jangan `commit`/`push` kecuali user eksplisit minta.
- **Verifikasi sebelum bilang selesai** (semua harus lulus):

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

- Aplikasi utama: **GNU/Linux desktop**. Autostart default aktif via
  `~/.config/autostart/school-bell.desktop`, bisa dimatikan dari
  **Pengaturan** — jangan mengubah semantik ini tanpa diskusi.
- Beda yang wajib dijelaskan UI: *autostart* (aplikasi terbuka saat PC
  dinyalakan) ≠ *scheduler_running* (bel berbunyi/tidak, tombol Dashboard).
- Data user di XDG (`~/.config/school-bell`, `~/.local/share/school-bell`);
  test tidak boleh menyentuh data asli (pakai folder tmp / `SCHOOL_BELL_HOME`).
- Dev: `cargo run` (GUI) — web dashboard di `http://localhost:5000` bila
  `web_enabled=true`. Headless/CI: cukup `cargo test` (tidak butuh DISPLAY).
