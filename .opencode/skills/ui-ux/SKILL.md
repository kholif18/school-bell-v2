---
name: ui-ux
description: Prinsip UI/UX School Bell untuk pengguna guru/admin sekolah umum (bukan programmer) — kejelasan status bel, bahasa Indonesia sederhana, konfirmasi aksi destruktif, dan aturan membedakan autostart vs scheduler. Use saat menambah/mengubah tab, tombol, label, dialog, atau alur pengaturan. Triggers pada "UI", "UX", "tampilan", "tombol", "label", "pengaturan", "guru bingung".
---

# UI/UX — School Bell (untuk guru awam)

Pengguna utama bukan orang teknis: guru piket/admin TU yang membuka aplikasi
5 menit sekali. Kriteria berhasil: **status bel terbaca dalam 2 detik**,
tidak ada istilah teknis tak dijelaskan, dan tidak ada aksi diam-diam
(terutama yang mematikan bel).

## Aturan inti

1. **Status selalu terlihat.** Bilah status bawah menampilkan status
   sistem (aktif/berhenti) + bel berikutnya; Beranda menampilkan jam
   besar + hitung mundur. Jangan pernah menyembunyikan status scheduler
   di balik dialog.
2. **Bedakan dua konsep dengan kata yang berbeda, selalu:**
   - "Jalankan otomatis saat PC dinyalakan" = *autostart* (Pengaturan).
   - "Mulai/Berhentikan Sistem Bel" = bel berbunyi atau tidak (Dashboard).
   Setiap label menyertakan penjelasan satu kalimat di bawahnya.
3. **Bahasa Indonesia sederhana.** Bukan "scheduler", "thread", "instance".
   Tulis "Sistem Bel", "Bel Berikutnya", "Profil Aktif". Instruksi format
   selalu disertai contoh: `Jam format 24 jam, contoh 07:00`.
4. **Aksi destruktif = konfirmasi dua langkah** di tombol yang sama
   ("Hapus" → "Yakin hapus?"). Berlaku: hapus profil, hapus jadwal,
   bersihkan riwayat. Jangan pakai dialog modal.
5. **Feedback setiap aksi** lewat pesan sementara di **bilah status**
   (pola desktop `QStatusBar.showMessage` v1: pill sukses 4 detik /
   gagal 6 detik + alasan) — **bukan banner/alert di atas** (terasa
   seperti aplikasi web). Perubahan setting langsung disimpan — tidak ada
   tombol Simpan global yang membingungkan (kecuali field teks per-baris).
6. **Ukuran terbaca.** Jam besar 58px di Beranda, tombol utama memakai
   token `primary`, tombol henti/berbahaya token `danger-bg`/`danger`.
   Target PC/layar sekolah lama: konten menggulir vertikal di layar
   kecil, minimum window 700×460 dan ukuran awal dibatasi monitor
   (sudah di `main.rs` + `clamp_startup_size`) agar muat di 800×600.
7. **Tanpa emoji di GUI egui** (font bawaan sering menampilkan kotak kosong).
   Emoji hanya boleh di README/dokumen, bukan di label aplikasi.
8. **Kondisi kosong harus mengajar**: "Belum ada jadwal — tambahkan di tab
   Jadwal, lalu pastikan profilnya Aktif." Bukan layar kosong.
9. **Tema Ravaa Bell (`DESIGN.md` di root adalah sumber kebenaran)**: dua
    tema, gelap bawaan dan terang; pilihan disimpan. Semua warna dari
    token di `DESIGN.md` — jangan menulis warna langsung di komponen.
    Teks di bilah menu/status selalu putih `#ffffff`, menu tidak aktif
    `#c5d6fa`, garis menu aktif `#5ea2ff`, di kedua tema. (Sudah
    diterapkan di `theme.rs`; web dashboard memakai token yang sama.)
10. **Menu utama adalah Tabel Jadwal** (seperti aplikasi bel otomatis
    umumnya): guru harus bisa melihat sekilas jam mana yang *sedang
    berbunyi*, mana bel berikutnya, dan mana yang sudah lewat — tanpa
    berpindah menu. Sorotan baris (pill `SEDANG BERBUNYI` / `BERIKUTNYA`,
    nama redup untuk yang sudah lewat) adalah fitur inti, bukan hiasan;
    jangan menghilangkannya saat merombak tampilan.

11. **Layar kecil 14" (1366×768) adalah target utama** — jangan mendesain
    untuk layar lebar lalu membiarkannya terpotong. Di bawah ±1150px
    navigasi pindah ke bawah (bottom bar), konten satu kolom tetap
    terbaca, halaman boleh scroll vertikal. Yang tidak boleh: kontrol
    hilang, teks terpotong, atau tombol di luar jendela.

12. **Susunan jendela `DESIGN.md` tanpa gestur tersembunyi**: bilah judul
    ("Ravaa Bell"), menu atas (Beranda, Jadwal, Profil,
    Riwayat, Pengaturan, Bantuan), konten, dan bilah status bawah
    (status sistem, bel berikutnya, "Esc: hentikan bunyi") — tanpa bilah
    samping, judul halaman besar, atau spanduk. `Ctrl+S` menyimpan dan
    `Esc` menghentikan bunyi sesuai `DESIGN.md`; apa pun pintasannya,
    setiap aksi wajib tetap bisa dilakukan lewat tombol/menu yang
    terlihat, karena pengguna utama adalah guru awam. Tuliskan pintasan
    di bilah status/menu/tooltip; jangan jadikan hafalan.

13. **Tutup jendela ≠ matikan bel (aturan `DESIGN.md`)**: menutup jendela
    menyembunyikan aplikasi ke tray — bel tetap jalan. Keluar penuh
    hanya lewat menu tray ("Keluar", dialog konfirmasi); bedanya wajib
    dijelaskan label/UI (mis. tooltip tombol tutup / menu tray).

## Checklist sebelum mengubah UI

- [ ] Pengguna baru tahu aplikasi sedang apa tanpa membaca manual?
- [ ] Tidak ada dua label berbeda untuk konsep yang sama?
- [ ] Aksi hapus/berhenti bisa dibatalkan (klik kedua) atau dikonfirmasi?
- [ ] Error menampilkan *penyebab + contoh yang benar*, bukan kode teknis?
- [ ] Tetap terbaca di tema terang **dan** gelap (cek dua mode); warna
  hanya dari token `DESIGN.md`, teks menu/status putih di kedua tema?
- [ ] `Ctrl+S`/`Esc` (dan pintasan lain) punya padanan tombol atau menu
  yang terlihat, dan pintasannya tertulis di bilah status/menu/tooltip?
- [ ] Perilaku tutup jendela jelas (sembunyi ke tray vs keluar penuh)
  dan labelnya tidak membingungkan?
- [ ] Web dashboard (`index.html`) diperbarui bila konsepnya berubah di GUI?
