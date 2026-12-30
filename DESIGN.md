# Panduan desain Ravaa Bell (aplikasi desktop)

Terapkan tampilan ini tanpa mengubah logika aplikasi yang sudah ada. Baca kode lama dulu, pakai framework yang sama, dan tunjukkan rencana sebelum mengubah file.

## Tema

Dua tema: gelap (bawaan) dan terang. Simpan pilihan pengguna. Semua warna diambil dari token berikut, jangan menulis warna langsung di komponen.

| Token | Gelap | Terang | Fungsi |
|---|---|---|---|
| bg | `#121314` | `#f5f7fb` | Latar jendela |
| surface | `#202122` | `#ffffff` | Kartu, tabel, input |
| soft | `#242526` | `#f8fafc` | Sorotan, bilah judul |
| nav | `#191a1b` | `#ffffff` | Menu atas, bilah status |
| line | `#333536` | `#e2e8f0` | Garis tepi |
| text | `#bbbebf` | `#1a2634` | Teks utama |
| muted | `#a1a5a8` | `#64748b` | Teks sekunder |
| accent | `#48a0c7` | `#3b82f6` | Teks/ikon aksen, jam |
| primary | `#297aa0` | `#3b82f6` | Tombol utama (teks putih) |
| ok-bg | `#1c2b21` | `#d1fae5` | Latar status aktif |
| ok | `#73c991` | `#065f46` | Teks status aktif |
| danger-bg | `#3a1d1d` | `#fee2e2` | Latar tombol henti |
| danger | `#f48771` | `#dc2626` | Teks tombol henti |
| teal | `#2dd4bf` | `#0f766e` | Jam digital utama (Beranda) + angka/jarum detik jam analog |

Teks di bilah menu/status: gelap putih `#ffffff`, terang `#1e293b`. Menu tidak aktif: gelap bawaan `#8c8c8c` / Dark v1 `#8ca3b9`, terang `#64748b`. Garis menu aktif: bawaan `#bfbfbf`, Dark v1 dan terang `#3b82f6`. Pilihan tema di Pengaturan ada tiga: **Dark** (bawaan, palet VS Code 2026 Dark pada kolom Gelap tabel ini), **Dark v1** (palet hitam pekat netral dari `main_dark.qss` repo v1 — sama seperti screenshot `dark-theme.png`: bg `#1a1c23`, panel `#242630`, inset/tabel `#1e2028`, teks `#e2e8f0`, primary `#3b82f6`, accent `#60a5fa`), dan **Terang** (palet v1 terang `main_light.qss` pada kolom Terang). Token `teal` khusus jam digital/analog Beranda tetap di semua tema.

## Bentuk

- Font Open Sans (pendekatan terdekat dari huruf Inter/Segoe UI pada PNG referensi; cadangan: sans-serif). Judul kartu 20 px, teks 16 px, jam besar 58 px tebal.
- Sudut: kartu 16 px, tombol 10 px. Tinggi tombol minimal 40 px. Jarak antarkartu 16 px.
- Ukuran awal jendela 800x600, dibatasi sekali ke ukuran monitor (lebar −16, tinggi −56) agar muat di monitor kecil 800x600; perubahan ukuran user disimpan (`window_width`/`window_height` di config) dan dipulihkan saat dibuka lagi (hasil pembatasan monitor tidak menimpa ukuran tersimpan). Minimum window 700x460. Konten harus bisa digulir di layar yang lebih kecil; tabel Jadwal memenuhi lebar dan tinggi panel utama. Skala tampilan bawaan 85% (`config.ui_scale`, dapat diubah di Pengaturan → Tampilan, rentang 70–110%) agar kartu tidak terasa besar di monitor kecil. Tabel Jadwal dan Riwayat dapat digulir menyamping bila jendela diperkecil.

## Susunan jendela

Mengikuti v1 (PyQt) yang ditulis ulang dalam egui/Rust: **SuperBar** atas (profil aktif + status RUNNING di kiri; jam digital besar dengan jam analog kecil di tengah sebagai satu-satunya tambahan dari v1; NEXT BELL dengan hitung mundur amber di kanan), bilah samping kiri (daftar profil yang digulir — klik-kanan membuka menu Aktifkan/Duplikat/Ubah Nama/Hapus — plus blok bawah sticky: baris 2 kolom tombol profil baru + Delete, Activate (hijau saat profil terpilih belum aktif; nonaktif = abu terbaca `surface_highest` + `on_variant`, bukan memudar), tombol kontrol sistem Berhentikan/Mulai Sistem dan Muat Ulang (teks rata tengah), kotak Web Dashboard dengan URL + QR; lebarnya bisa digeser), tab **Schedules / History / Log / Settings / Help** di konten utama, dan bilah status bawah (pesan sementara, status sistem, bel berikutnya, versi aplikasi, "Esc: hentikan bunyi" — tanpa tombol Keluar). **Tray sistem seperti v1**: window ditutup (tombol X atau menu tray Sembunyikan) menyembunyikan GUI ke tray — aplikasi tetap berjalan dan bel tetap berbunyi; klik ikon tray / menu Tampilkan membuka lagi, menu **Mulai/Hentikan Sistem** menyalakan/mematikan scheduler (label mengikuti status), dan **Keluar** membuka dialog konfirmasi lalu mematikan aplikasi. Implementasi: proses induk (`src/tray.rs`, ksni/StatusNotifierItem) menjalankan tray+scheduler+web dan membuat proses GUI anak (`--gui-child`) terpisah — satu-satunya cara sembunyi/buka yang bersih di Wayland (winit `set_visible` no-op) maupun X11. Bila tray gagal dibuat, tombol close kembali ke dialog keluar lama. Antar-SuperBar/sidebar/konten/bilah status tidak ada garis pemisah di tema mana pun — batas antar-panel hanya dari kartu melayang di atas latar, bukan garis 1px. Kartu sidebar dan kartu konten sama tinggi dan sejajar tepi atas/bawahnya, keempat sudutnya membulat sama, dan tepi luarnya sejajar tepi kartu SuperBar. Layar sempit mengganti sidebar dengan dropdown profil di halaman Schedules. Semua palet memakai palet v1 sebagai bawaan (tema Dark v1); varian VS Code 2026 dan Terang v1 tetap bisa dipilih di Settings.

## Halaman

1. Schedules: tabel jadwal profil terpilih (No/Aktif/Nama/Mulai/Menit/Selesai/Suara), klik baris di mana saja (termasuk teks Nama/Suara) untuk memilih, klik kanan baris untuk menu Putar/Ubah/Hapus, toolbar bawah tabel (ikon kompak Tambah Jam, Putar/Uji Bel hijau — nonaktif abu-abu bila belum ada baris yang terpilih — dan tombol berteks **Hentikan Bel** di kiri; tombol teks **Bel Pulang** di kanan — bel manual penutup dengan nada dari Pengaturan → Suara; kontrol Berhentikan/Mulai Sistem dan Muat Ulang pindah ke blok bawah sidebar). Jam selesai dari durasi tersimpan, jam bertabrakan ditandai, header Nama/Mulai bisa diklik untuk sortir. Baris jadwal yang akan berbunyi **berikutnya** disorot: latar amber transparan + strip kiri 4px + jam Mulai tebal, dengan tooltip "Bel berikutnya: …" saat kursor di atas baris — hanya muncul bila jadwalnya ada di daftar profil yang sedang ditampilkan. Tabel ikut bergulir sekali ke baris itu (di tengah tampilan) supaya sorotannya tidak tersembunyi di bawah lipatan; setelah itu posisi gulir bebas dipegang pengguna.
2. History: tanggal, jam, bel, pemicu, status; saring yang gagal; ekspor CSV. Barisnya rapat tanpa jeda dan setinggi sel Schedules (38px, margin dalam 0, sudut hanya di baris pertama/terakhir) — padding/margin baris sama persis dengan tabel Schedules.
3. Log: konsol log aplikasi berjalan dengan saring teks dan tombol Bersihkan.
4. Settings: tema (Dark/Dark v1/Terang), skala tampilan, profil & durasi (hari ini saja, rentang tanggal dengan pemilih kalender, atau seterusnya — kembali otomatis setelah rentang berakhir), suara & volume (termasuk pilihan **Nada Bel Pulang** — file audio khusus tombol Bel Pulang; kosong = ikut nada bawaan), jalan otomatis saat PC dinyalakan, dashboard web (centang start/stop server tanpa restart + status alamat/bind di UI; nonaktif pada install baru), **Waktu Adzan & Qiroah** (toggle, kota Indonesia, jeda qiroah default 10 menit; sinkron jadwal sholat harian via API Aladhan metode Kemenag → baris Qiroah/Adzan otomatis di Schedules dengan audio pilihan guru), data & hari libur (**sinkron kalender libur `.ics`**: alamat URL + tombol Isi Contoh Libur Indonesia/Sinkron Sekarang/Hapus Data Libur dua langkah; tanggal hasil sinkron dilewati scheduler), serta cadangan.
5. Help: pintasan keyboard (Esc/Ctrl+S), pemecahan masalah "bel tidak berbunyi", tombol Buka History, tentang (versi aplikasi), dan **Traktir Kopi** — jendela donasi QRIS Ravaa Creative (gambar `assets/icons/qris.jpeg`, didekode sekali ke tekstur egui).

## Aturan jadwal

Prioritas: libur, lalu tanggal khusus, lalu pola mingguan. **Tanggal libur** berasal dari sinkron kalender `.ics` (Pengaturan → Data dan hari libur, tabel `holidays`): pada tanggal libur scheduler tidak membunyikan bel jadwal (dicatat sekali ke log) dan NEXT BELL melompat ke hari kerja berikutnya; bel manual (Bel Pulang, uji bel, web) tetap bisa dibunyikan. Menutup jendela tidak mematikan bel — window pergi ke tray sistem (klik ikon tray untuk membuka lagi, menu tray Keluar untuk mematikan lewat dialog konfirmasi). Tidak ada tombol Simpan tabel: Tambah/Ubah/Hapus dan centang Aktif langsung tersimpan; Ctrl+S hanya menyimpan dari window form, Esc menghentikan bunyi.
