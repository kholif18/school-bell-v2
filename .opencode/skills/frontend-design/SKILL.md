---
name: frontend-design
description: Konvensi frontend School Bell v2 — GUI desktop egui (src/ui) dan web dashboard statis (src/web/index.html). Struktur tab, pola draf-edit, warna, tema, dan aturan tanpa-build-step web. Use saat mengubah tampilan GUI/web, menambah tab/endpoint UI, atau build GUI gagal. Triggers pada "frontend", "egui", "tab", "dashboard web", "tema", "warna", "index.html".
---

# Frontend Design — egui Desktop + Web Statis

Dua permukaan, satu data (`AppState`). Keduanya **tanpa framework frontend
build** — keputusan sadar untuk PC sekolah lemah & instalasi 1 binary.

## Peta file

```
src/ui/
├── app.rs        # SchoolBellApp: SuperBar + sidebar profil + tab
│                 # Schedules/History/Log/Settings + bilah status, semua ui_*
└── theme.rs      # Tema Ravaa Bell (token: DESIGN.md di root):
                  # rava_dark/ra... -> Palette, apply(ctx, dark, scale) + Open Sans,
                  # paint_background() gradien lembut ala blur (vektor murah)
src/web/
├── index.html    # 1 file: CSS inline + JS vanilla fetch /api/*, polling 5 dtk
├── api.rs        # REST JSON {ok,data|error}
└── server.rs     # spawn runtime Tokio di thread sendiri
```

## Tema: Ravaa Bell — `DESIGN.md` di root adalah sumber kebenaran

- Panduan lengkap (token warna gelap/terang, bentuk, susunan jendela,
  daftar halaman, aturan jadwal) ada di **`DESIGN.md`** (root repo).
  Bagian ini hanya rujukan implementasi egui; **jangan menduplikasi tabel
  tokennya di sini** — ubah token selalu di `DESIGN.md` dulu.
- Inti yang wajib ikut: dua tema gelap (bawaan) / terang, pilihan disimpan
  (`config.theme` tetap `dark`/`light`), **tanpa warna langsung di
  komponen** — semua warna lewat token `Palette` di `src/ui/theme.rs`.
  Token `nav` untuk menu atas/bilah status; teks menu/status `#ffffff`,
  menu tidak aktif `#8c8c8c` (Dark bawaan) / `#8ca3b9` (Dark v1) /
  `#64748b` (terang), garis menu aktif `#bfbfbf` (Dark bawaan) /
  `#3b82f6` (Dark v1 & terang). Pilihan tema Pengaturan ada tiga
  (`config.theme` = `dark`/`dark-v1`/`light`, di-normalisasi
  `clamped()`): **Dark** bawaan = VS Code 2026 Dark (`rava_dark`),
  **Dark v1** = hitam pekat netral dari `main_dark.qss` v1
  (`rava_dark_v1`: bg `#1a1c23`, panel `#242630`, inset `#1e2028`,
  teks `#e2e8f0`, primary `#3b82f6` — sama seperti screenshot
  `dark-theme.png` di repo), **Terang** = v1 terang (`rava_light`); token
  `teal` hanya untuk jam Beranda.
- **Status implementasi:** migrasi Ravaa Bell sudah dikerjakan —
  `theme::apply()` memakai `rava_dark()`/`rava_light()`, memuat Open Sans
  dari `assets/fonts/` (regular+bold), dan layout memakai bilah
  judul/menu/status. (Parser Caelestia lama sudah dihapus sebagai
  kode yatim.) Rupabentuk acuan ada di folder
  `referensi/` (mockup HTML per halaman) — baca dari sana bila ragu.
- **Pegangan scroll**: egui mewarnainya dari `text_color()` widget, dan
  saat digeser/diklik memakai `widgets.active`. Karena `active`
  buatan kita memakai `on_primary` (putih), tema terang jadi punya
  pegangan putih di atas kartu putih (posisi scroll hilang).
  `theme::apply()` menimpa `widgets.active.fg_stroke.color =
  on_surface` **hanya untuk tema terang** + `active_handle_opacity =
  1.0`; tema gelap tetap putih di atas biru. Test regresi:
  `tema_terang_state_aktif_memakai_teks_gelap`.
- **Gap yang masih dibatasi jujur di UI** (jangan pura-pura tampil):
  tanggal khusus per-profil, pemilihan perangkat suara, kata
  sandi admin. Kolom
  Menit tabel Jadwal memakai **`duration_minutes` tersimpan** (kolom
  DB `bell_schedules.duration_minutes`, migrasi `ALTER` untuk DB lama
  default 40; diisi dari field Menit di form) dan Selesai = Mulai +
  durasi; tabrakan bila bel berikutnya mulai sebelum selesai.

## Layout GUI (`src/ui/app.rs`)

- Struktur v1 (`DESIGN.md`): **SuperBar** atas selalu tampil; di
  bawahnya viewport ≥1000px memakai **bilah samping kiri** token
  `surface` **resizable** (`sidebar`: default 300px, rentang
  180–360px, full atas-bawah, daftar profil + blok bawah sticky
  (baris 2 kolom tombol profil baru/Delete, Activate, kontrol sistem
  Berhentikan/Mulai Sistem + Muat Ulang, kotak Web Dashboard ber-QR); di bawah 1000px sidebar disembunyikan
  dan profil dipilih lewat dropdown di halaman Jadwal. Konten utama
  dibuka tab bar pill (Schedules/History/Log/Settings/Help) lalu
  **konten scroll** (`CentralPanel` + `ScrollArea`, margin 12/10) +
  **bilah status bawah** (`nav`: status, bel berikutnya, versi,
  "Esc: hentikan bunyi" — tanpa tombol Keluar). Tanpa judul halaman
  besar/spanduk. SuperBar/sidebar/panel utama berbentuk kartu
  melayang membulat (radius 16, **tanpa bayangan** agar garis
  tepi halusnya hilang, celah latar di sekelilingnya) seperti panel v1.
  **Tanpa garis pemisah antar-panel:** ketiga panel shell memakai
  `show_separator_line(false)` (`TopBottomPanel` SuperBar & status,
  `SidePanel` sidebar) di **semua tema** — egui menggambar garis 1px
  `widgets.noninteractive.bg_stroke` di tepi panel walau frame kita
  tanpa stroke; hanya garis hover/resize sidebar yang boleh muncul.
  Test regresi: `garis_pemisah_antar_panel_tidak_digambar`.
  **Kartu sidebar sejajar kartu main:** margin luar sidebar
  `8/8/4/4` (kiri/kanan/atas/bawah) dan rounding `same(16)` di
  keempat sudut — tepi atas kedua kartu sama persis, tepi kiri
  sidebar & kanan main sejajar kartu SuperBar (inset 8px).
  Margin kanan 8px **wajib**: dengan 4px, frame panel tengah yang
  digambar sesudahnya menimpa tepi kanan kartu sidebar sehingga
  busur sudut kanannya terpotong separuh (terukur dari screenshot;
  menaikkan radius kanan saja tidak menyelesaikan, malah aneh).
  `CentralPanel` **wajib** diberi `.frame(Frame::none().fill(bg))`
  eksplisit: frame bawaannya menambah margin 8px sendiri sehingga
  kartu main masuk 16px dari tepi dan tidak pernah sejajar.
  Test regresi: `kartu_sidebar_sejajar_dan_membulat_dengan_main`. Feedback aksi = pesan sementara di bilah
  status (`say()` → pill 4/6 detik, ala `QStatusBar.showMessage` v1),
  bukan banner atas. **Tray sistem seperti v1** (`src/tray.rs`,
  ksni StatusNotifierItem, thread sendiri): tombol close window
  **menutup proses GUI anak ke tray** (bukan `Visible(false)` —
  di Wayland winit menjadikannya no-op dan unminimize dari klien
  dilarang, jadi window sembunyi hanya bersih bila proses GUI-nya
  keluar; proses induk tetap menjalankan scheduler/web/tray).
  Menu tray: Tampilkan Aplikasi (ikon `go-up`), Sembunyikan
  Aplikasi (`go-down`), Mulai/Hentikan Sistem (`media-playback-*`,
  label mengikuti `scheduler_running`), Keluar (`application-exit`,
  membuka dialog konfirmasi yang sama). Klik ikon tray =
  tampilkan. Perintah tray diteruskan induk ke anak lewat stdin
  (`show`/`hide`/`quit`/`sync`); kode keluar anak `3` = keluar
  dikonfirmasi (induk ikut berhenti), selain itu = kembali ke
  tray. Tab/profil terpulihkan lewat `gui_restore.txt` + env
  `SCHOOL_BELL_RESTORE_*`. Config bersama lewat file: induk
  `reload_from_disk()` tiap 250ms, anak disuruh `sync` setelah
  toggle induk/web. Notifikasi bel hanya dari induk (anak
  `notify_enabled=false`). Bila tray gagal dibuat, close memakai
  dialog keluar lama. Test regresi: `tray_poll_show_hide_quit_dan_toggle`.
- **Responsif & skala:** jendela awal 800×600 **dibatasi ukuran
  monitor** (`clamp_startup_size` sekali di awal: lebar monitor−16,
  tinggi monitor−56, agar muat di monitor kecil 800×600; hasil clamp
  tidak disimpan balik menimpa ukuran pilihan user), minimum 700×460,
  ukuran terakhir user disimpan di `config.window_width/height`
  (ditulis berkala maks. tiap 2 detik bila berubah + paksa simpan
  saat Keluar, dipulihkan di `main.rs`),
  (`main.rs`) — di 1366×768 konten digulir, kartu atas Beranda dan
  kolom jadwal/kontrol bertumpuk via `horizontal_wrapped` di bawah
  ±900px. Skala tampilan bawaan **85%** (`config.ui_scale`, slider
  Pengaturan→Tampilan 70–110%, diterapkan via `ctx.set_zoom_factor`
  di `theme::apply(ctx, dark, scale)`) agar kartu tidak terasa besar
  di monitor kecil — ukuran poin di kode tetap patokan DESIGN.md dan
  skala yang mengecilkan. Tabel Jadwal dibungkus
  `ScrollArea::horizontal` (min-width dalam 848) supaya bisa digulir
  menyamping saat jendela sangat sempit, sedangkan tabel Riwayat
  selebar kartu secara proporsional (tanpa scroll samping) mengikuti
  lebar window; bilah status memakai `horizontal_wrapped`.
  Menu/status wajib tetap terlihat di semua ukuran.
- **SuperBar v1** selalu di atas (`super_bar`): kiri `"Active Profile: {nama}"` inline + titik lingkaran **fill** hijau/merah + status `RUNNING`/`STOPPED`; SuperBar dibagi simetris (kolom tengah terukur min. lebar jam + bantalan agar jam tepat di tengah, kiri & kanan sama lebar sehingga nama profil inline muat di 800×600 — kolom kiri & tengah dialokasi `allocate_ui_with_layout` dengan `set_min_width`/`set_max_width` supaya tidak menyusut atau meluber, kanan selebar sisa `right_w` memakai `allocate_exact_size` lalu menggambar ketiga baris teks langsung lewat `painter.text(..., Align2::RIGHT_*)` tepat di `rect.right()`; blok jam dipusatkan dengan bantalan terukur `layout_no_wrap`, nama NEXT BELL di-ellipsize terukur bila melewati `right_w` — jangan andalkan `right_to_left`/`vertical`/`with_layout` sisa ruang (label `vertical` mulai dari tepi kiri rect kolomnya, membuat NEXT BELL terlihat di tengah dan sisi kanan SuperBar kosong) maupun `centered_and_justified` (blok jam rata kiri); baris horizontal dipaksa `set_min_width(total)` agar kartu penuh selebar frame); tengah jam digital 34px OpenSans-Bold (`bold_text` = `FontFamily::Name("OpenSans-Bold")`, karena egui 0.29 tidak punya bold otomatis dari `strong()`) dengan tanggal di bawahnya dan **jam analog 76px** (`draw_analog_clock`, angka 12/3/6/9 + jarum detik token `teal`) di kanannya — satu-satunya tambahan dari v1; kanan "NEXT BELL" + hitung mundur amber 24px (`p.amber`, format `1h 9m`) + nama bel berikutnya. Tab bar konten memakai pill biru untuk tab aktif. Volume tinggal di Settings → Suara (`volume_slider` yang sama: lebar eksplisit selebar kartu, wheel/panah pelan maks. 5 step via `volume_wheel_acc`, teks nilai bisa diketik manual).
- **Halaman Jadwal = tabel editor** (`ui_jadwal`, mengikuti PNG):
  dropdown select profil hanya di layar sempit (bukan chip bertumpuk;
  di desktop lebar profil dipilih dari sidebar), baris "Diterapkan
  pada hari" dihapus — semua jadwal profil terpilih tampil), lalu
  **tabel sungguhan** (`manual_table_row`
  baris manual tampil-saja ala `QTableView` v1 — bukan `Grid` yang
  memampatkan kolom, dan bukan field inline: sel Nama/Mulai/Menit/
  Selesai/Suara berupa label terpotong rapi, pengeditan hanya lewat
  toolbar Edit → window form; satu-satunya draf sel adalah checkbox
  aktif yang **langsung disimpan ke database** oleh pemanggil begitu
  berubah — tidak ada tombol Simpan tabel):
  No/aktif/Nama/Mulai/Menit/Selesai/Suara (kolom data saja — klik
  baris memilihnya `selected_schedule_id`, terpilih berlatar
  `primary_container`; kolom checkbox berlabel "Aktif")
  dengan lebar kolom eksplisit tidak sama besar dari lebar kartu
  penuh (`table_w` = selebar kartu, Nama & Suara fleksibel **tanpa
  batas atas** mengisi sisa), header berlatar
  `soft`, baris selang-seling, dibungkus `ScrollArea::horizontal`
  (min. 848 hanya untuk jendela
  sangat sempit) supaya tidak ada scroll kanan-kiri pada ukuran
  normal; halaman Jadwal **tidak** dibungkus ScrollArea luar di
  `update()` — kartu tabel diisi setinggi sisa panel
  (`ui.set_height`) dan baris-barisnya di dalam
  `ScrollArea::vertical` ber-`max_height` = sisa tinggi dikurangi
  `jadwal_chrome_height` (tinggi header+toolbar di luar area baris,
  terukur tiap frame) sehingga tabel memenuhi jendela (header tetap
  di atas area gulirnya, toolbar bawah **sticky** di luar kedua area
  gulir; tinggi minimum area baris 48px agar toolbar tetap terlihat
  di monitor pendek).
  Hover item
  menu sidebar: latar `surface_high` + teks `nav_text` (aktif tetap
  `primary`). Menit/Selesai dari durasi tersimpan; jam mulai sama
  atau tumpang-tindih = "tabrakan" merah. Header tabel rata tengah
  berlatar `soft` dan **header Nama/Mulai bisa diklik untuk sortir**
  (`sort_by_name`/`sort_desc`, penanda ASCII `(A-Z)`/`(Z-A)`/`(^)`/`(v)`
  karena Open Sans tidak punya glif `▲▼`; urutan tampil saja —
  tabrakan tetap kronologis); baris selang-seling
  `surface`/`surface_low` ala `QTableView` v1. Klik-kanan baris
  membuka menu konteks Putar/Ubah/Hapus untuk baris itu; label Nama/Suara memakai `.selectable(false)` agar kursor tidak berubah menjadi teks dan klik di mana saja pada baris tetap memilih baris. **Baris tabel rapat tanpa jeda** (`item_spacing.y = 0`
   di dalam `ScrollArea::vertical` + `inner_margin` baris
   `Margin::same(0)`, sudut membulat hanya baris pertama/terakhir):
   padding tinggal dari tinggi sel 38px yang kontennya di tengah.
   Jangan kembalikan `item_spacing`/margin baris — celahnya jadi
   **area mati yang tidak bisa diklik**, sehingga klik di sela baris
   tidak memilih baris mana pun (hit-box baris = `UiBuilder::sense`
   pada scope pembungkus, harus sebesar rect baris terlihat). Bawah tabel
  toolbar di luar area gulir: ikon kompak (`icon_toolbar_button`, 40×40 dengan tooltip) Tambah jam,
  Putar/Uji Bel (ikon Play latar `ok` hijau + ikon `bg` bila ada baris terpilih — warnanya sengaja solid;
  **nonaktif abu-abu** `surface_high`/`on_variant` dengan tooltip "Pilih baris jadwal dulu untuk
  menguji bel" dan sense `hover` (klik tidak tertangkap) bila belum ada pilihan; memutar
  `audio_file` jadwal terpilih; test `jadwal_tombol_play_nonaktif_tanpa_pilihan`),
  **Hentikan Bel** (`icon_text_toolbar_button`: ikon kotak stop + teks, Esc; teksnya ditata
  via `WidgetText::into_galley` RichText tebal persis `egui::Button` — ukurannya sama dengan
  Bel Pulang. **Jangan** memakai `text_style_height(Body)` sebagai ukuran `FontId`: fungsi itu
  mengembalikan row_height (~20px) bukan ukuran font 16px, sehingga tulisan membesar ~25%.
  Test `jadwal_tombol_hentikan_bel_berteks` membandingkan tinggi teks keduanya.) — semuanya di kiri;
  **Bel Pulang** (`primary_button`, `with_layout(right_to_left)`) di kanan — bel manual penutup, memakai
  `config.pulang_audio` lalu nada bawaan (`none_if_empty` → `ring_manual`); tombol teks Berhentikan/Mulai Sistem dan
  Muat Ulang pindah ke blok bawah sidebar (Edit/Hapus/
  Tes Bel dipindah ke menu klik-kanan baris agar toolbar ringkas). Tambah jam membuka
  **window OS baru terpisah** "Tambah Jam" (viewport egui
  `tambah-jam` via `show_viewport_immediate`, bukan overlay modal;
  **resizable** 540×600 default min. 420×420 (≈461×556px fisik di
  skala 85%, seperti screenshot acuan user), field dalam
  `ScrollArea::vertical` ber-`max_height` eksplisit dan tombol
  Batal/Simpan **di luar** area gulir (selalu terlihat, tak terpotong);
  field mengikuti `ScheduleDialog` v1: Nama, Mulai, Hari, Preset Hari
  School/Weekdays/Weekend/All, **media picker Suara** (`AudioPicker`
  v1: field jalur + tombol Pilih… membuka dialog berkas OS native
  (`rfd`, awal di folder audio user, filter mp3/wav/ogg) + tombol Tes;
  kosong = bel default), tombol Batal/Simpan; **tanpa checkbox Aktif**
  di form (jadwal baru selalu aktif; mode ubah mempertahankan status
  asal). Tombol **Ubah** per baris membuka window yang sama dalam
  mode edit (`editing_schedule_id`, judul "Ubah Jam", simpan →
  `update_schedule`). `show_add_form`, `clear_add_form` saat
  batal/Esc/tutup; handler global di `update()` membedakan
  `Ctrl+S`/`Esc` untuk form vs tabel/bunyi), bukan form inline di
  atas tabel.
- **Sorot baris bel berikutnya** (halaman Schedules): `ui_jadwal`
  menghitung `next_row` dari `next_bell_display()` (state thread
  scheduler, atau dihitung dari DB saat scheduler berhenti) dan hanya
  memakainya bila `schedule_id` ada di `self.schedules` — melihat
  profil lain = tanpa sorotan. Tiga penanda pada barisnya: latar
  `next_row_fill(p)` (`p.amber` alpha 46 — turunan token, bukan warna
  langsung), strip kiri 4px `p.amber` (tetap terbaca saat baris ikut
  terpilih), dan jam Mulai `p.amber` tebal; keterangan "Bel
  berikutnya: …" hanya lewat tooltip baris. **Jangan tambahkan kunci
  warna/caption di bawah tabel** — user minta dihapus (memakan tinggi
  chrome tabel). Karena barisnya sering di bawah lipatan, tabel juga
  **digulir sekali** ke baris itu (`ui.scroll_to_rect(..., Center)`
  saat `next_scroll_for` belum pernah menyimpan id-nya) — tiap kali
  bel berikutnya berganti penanda di-reset. Test regresi:
  `jadwal_sorot_bel_berikutnya`.
- **Sidebar profil v1** (`sidebar`, hanya lebar ≥1000px): label PROFILES, daftar profil **digulir** dalam `ScrollArea` selebih ruang (`list_h` = sisa tinggi − `sidebar_bottom_height` terukur tiap frame) (klik = pilih profil yang diedit; teks nama selebar baris dikurangi cadangan label "Aktif" 56px hanya untuk profil aktif, 20px untuk lainnya, agar nama panjang lebih banyak terlihat; profil aktif berlabel "Aktif"; **klik-kanan = menu konteks Aktifkan/Duplikat (profil + jadwalnya via `db.duplicate_profile`)/Ubah Nama (editor inline `renaming_profile_id`+`rename_draft` di bawah barisnya)/Hapus dua-langkah**), dan blok bawah **sticky** (baris 2 kolom `+ New Profile` | `Delete` dengan lebar sama, form inline kecilnya, Activate hijau — nonaktif bila sudah aktif (gaya nonaktif: isi
`surface_highest` + teks `on_variant` + garis `outline_variant`,
digambar sendiri **tanpa** `add_enabled_ui(false)` — egui memudar
seluruh isinya ke `widgets.noninteractive.weak_bg_fill` = token
`surface_low` yang nyaris putih di tema terang, sehingga tombol hilang
sama sekali; klik diblokir lewat `Sense::hover()` saat nonaktif);
pengaktifan manual membatalkan rentang — tombol kontrol sistem Berhentikan/Mulai Sistem (`wide_button`, danger/primary sesuai `config.scheduler_running`) + Muat Ulang (keduanya teks rata tengah), Delete merah dua-langkah, kotak WEB DASHBOARD: URL hyperlink + QR code module-per-module dari crate `qrcode`; hanya digambar bila web aktif). Di layar sempit sidebar disembunyikan dan profil dipilih lewat dropdown di halaman Jadwal. Durasi/rentang profil tinggal di Settings → Profil & Durasi.
- Entrypoint: `SchoolBellApp::new(state, cc)` — muat profil/jadwal/riwayat
  sekali di awal (`reload_*`), lalu segarkan hanya setelah aksi sendiri.
  GUI me-repaint tiap 500 ms (`request_repaint_after`) untuk jam/countdown —
  jangan tambah timer thread baru untuk UI.
- Helper visual bersama di `app.rs`: `card` (radius 16, stroke
  `outline`), `filled_button`/`wide_button` (radius 10, min. 40px;
  `wide_button` menaruh teks rata tengah lewat anak ui
  `Layout::top_down(Align::Center)` — layout baku `Ui` vertikal rata
  kiri sehingga tombol lebar tanpa ini berubah rata kiri),
  `tonal_button`, `danger_button`, `primary_button`, `pill`, `day_pill`,
  `variant_label`, `section_title` (judul kartu 20px), `shortcut_row`,
  `volume_slider`, `prominent_checkbox` (khusus Pengaturan: kotak
  `surface_high` + garis `on_variant` 1.5px, centang `primary` 2.5px —
  checkbox bawaan egui nyaris tak terlihat di atas kartu). Slider volume melebar ke kartu via
  `spacing.slider_width` (lihat `volume_slider`).
- **Pola draf-edit jadwal**: baris jadwal adalah draf lokal (`row` clone)
  yang ditulis balik ke `self.schedules[idx]` tiap frame. Perubahan
  checkbox Aktif **langsung disimpan** ke database untuk baris itu saja
  (`db.update_schedule(&row)`) + pesan `say` "diaktifkan/dinonaktifkan"
  (draf dikembalikan bila tulis gagal). **Tidak ada tombol Simpan tabel**
  (`save_all_schedules`/`ToolbarIcon::Save` dihapus — satu-satunya draf
  yang pernah ia simpan hanyalah centang Aktif). Tambah/Ubah lewat window
  form langsung `create_schedule`/`update_schedule`; hapus per baris tetap
  dua-langkah (`pending_delete_schedule`) lalu reload + `break` dari loop.
  Jangan meminjam `self.schedules` sambil memanggil method `self.*` lain
  — clone barisnya dulu.
- Field jadwal hanya ada di window form (nama/jam/hari/audio) dan
  tersimpan langsung saat Simpan/`Ctrl+S` di form (`save_form_window`).
  Pintasan global di `update()`: `Esc` → `audio.stop()`; `Ctrl+S` →
  simpan form bila form terbuka, selain itu hanya menampilkan status
  "sudah tersimpan otomatis" (berlaku sama di Pengaturan).
- Checkbox/toggle *segera berlaku* untuk: centang Aktif baris jadwal
  (langsung `update_schedule` satu baris), autostart, scheduler,
  web_enabled, tema, volume — selalu lewat jalur di skill `backend`.
- Tema: `config.theme` (`dark`/`light`) → `theme::apply` (tersimpan sebagai
  `self.palette`). Toggle di Pengaturan mengubah config + apply seketika
  dan memperbarui `self.palette`.
- Riwayat kini **tabel** (`ui_riwayat`): chip Semua/Gagal saja, tabel
  baris manual selebar kartu proporsional (Tanggal 26/Jam 11/Bel 33/
  Pemicu 13/Status 17% dari lebar kartu) dengan header `soft`, kolom
  Tanggal/Jam/Bel/Pemicu/Status (Berbunyi/Manual/Gagal + penyebab),
  Ekspor CSV ke folder cadangan data (`export_history_csv`), Bersihkan
  dua-langkah. Barisnya rapat tanpa jeda (`item_spacing.y = 0`, margin
  dalam baris 0, sudut hanya pertama/terakhir) persis tabel Schedules.
  Web dashboard memakai token yang sama (variabel CSS di
  `index.html` = token `DESIGN.md`, radius kartu 16 / tombol 10) —
  ubah di `index.html` tanpa build step; logika JS-nya jangan diubah
  saat hanya menyelaraskan tema.
- Ukuran teks (`theme.rs`): Body/Button 16px, Heading 20px; jam besar
  Beranda 58px tebal eksplisit, nama bel berikutnya 32px. Tanpa emoji
  (skill `ui-ux` #7) — simbol "●" status adalah glif teks, bukan emoji.

## Susunan jendela & halaman (`DESIGN.md`, sudah terimplementasi)

- **Susunan:** SuperBar, sidebar profil (desktop lebar) atau tab bar
  saja (sempit), konten scrollable (awal 800×600 dibatasi monitor,
  lalu ukuran terakhir user; halaman Jadwal tanpa ScrollArea luar
  agar tabelnya full-window), bilah status bawah. Panel dibuat di `update()`
  dengan urutan superbar→sidebar→status→central(+tab bar).
- **Halaman:** Schedules (= Jadwal: dropdown profil hanya di layar
  sempit, tabel + toolbar v1 dengan tombol Bel Pulang di kanan),
  History (= Riwayat), Log (konsol log aplikasi), Settings (= Pengaturan: kartu dua kolom Tampilan+Saat di
  kiri, Suara+Dashboard web di kanan [Suara berisi Nada bawaan +
  **Nada Bel Pulang**: TextEdit draft `pulang_audio_draft` + Pilih…
  (`rfd`) + Tes + Simpan], Data selebar penuh [**sinkron libur
  `.ics`**: draft URL + Sinkron Sekarang/Isi Contoh/Hapus Data Libur],
  **Waktu Adzan & Qiroah** [toggle + ComboBox kota `adzan::CITIES` +
  slider jeda qiroah 1..60 + status hari ini + Sinkron Sekarang],
  plus seksi Profil & Durasi di atas). **Dua kolom hanya bila
  `avail >= 740`**: `col_w = (avail-12)/2` dengan gutter 12 diatur
  lewat `item_spacing.x`; jendela sempit → `col_w = avail` dan kolom
  kedua dipaksa turun baris dengan `ui.end_row()` — **jangan**
  mengandalkan wrap otomatis `horizontal_wrapped`, karena lebar anak
  `ui.vertical` selalu = lebar tersedia sehingga syarat wrap tidak
  pernah terpenuhi dan kolom kedua meluber ke luar jendela. **Semua
  baris berisi di dalam kartu (terutama yang ada teks/tombol panjang)
  wajib `horizontal_wrapped`, bukan `ui.horizontal` biasa**: satu baris
  yang lebih lebar dari kartu membuat `min_rect` anak melebar lalu
  `Frame::end` mengembangkan `max_rect` halaman — akibatnya **setiap
  kartu sesudahnya ikut selebar itu dan terpotong di tepi jendela**
  (gejalanya: kartu "Data dan hari libur" / "Waktu Adzan & Qiroah"
  menerabas ke kanan). Help (= Bantuan: kartu
  pintasan/pemecahan masalah/tentang **dipindah keluar dari Settings**
  ke halaman ini + kartu **Dukung Pengembangan** dengan tombol Traktir
  Kopi → `qris_open`). Isi persis di `DESIGN.md`.
- **Gambar QRIS (donasi)**: egui 0.29 **tidak punya decoder gambar
  bawaan** — `egui::include_image!` untuk JPEG tidak akan tampil tanpa
  `ImageLoader` tambahan. Pola yang dipakai: `include_bytes!` + crate
  `image` (feature `jpeg`) → `ColorImage::from_rgba_unmultiplied` →
  `ctx.load_texture` **sekali** disimpan di `qris_texture` (jangan
  dekode ulang tiap frame; gambarnya 1762×2480), ditampilkan
  `Image::new(SizedTexture)` berskala (tinggi maks 440) di
  `egui::Window` anchor tengah yang dibuka lewat `qris_open`
  (bisa dipaksa hook env `SCHOOL_BELL_QRIS` untuk screenshot).
- **Sinkron libur jalan di thread terpisah** (unduh `ureq` blocking
  tidak boleh memblokir frame): klik Sinkron → `std::thread::spawn` +
  `mpsc::channel`, hasil (`Result<HolidayRows, String>`) diterima
  `poll_holiday_sync()` yang dipanggil tiap awal `render()` (GUI
  repaint tiap 500 ms, jadi `try_recv` cukup) → `db.replace_source_holidays`
  + `say()`. Pola ini juga yang dipakai untuk hasil jaringan lain —
  jangan fetch sinkron dari thread GUI.
- **Bentuk:** Open Sans dari `assets/fonts/` (regular+bold; pendekatan
  terdekat dari huruf Inter/Segoe UI pada PNG referensi; `theme::apply`
  mendaftarkannya di depan keluarga sans bawaan), judul kartu 20px,
  teks 16px, jam besar 58px; kartu radius 16px, tombol radius 10px
  min. 40px, jarak kartu 16px (`add_space(16)` antar kartu).
- **Gap yang masih terbuka** (ditandai di UI, jangan diklaim ada):
  tanggal khusus per-profil, perangkat suara,
  kata sandi admin, system tray. Libur **sudah** ada lewat sinkron
  kalender `.ics` (Pengaturan → Data dan hari libur; scheduler
  melewati tanggal di tabel `holidays`). Perilaku sekarang: tutup jendela =
  aplikasi keluar; `Ctrl+S` menyimpan, `Esc` menghentikan bunyi.

## Web dashboard (`src/web/index.html`)

- Disajikan apa adanya via `include_str!` — **edit file ini langsung**,
  tidak ada `npm build`. Perubahan tampil setelah restart binary (karena
  include saat compile).
- JS hanya memakai `fetch` ke `/api/*` (path relatif, jangan hardcode IP/port).
- Polling `refresh()` tiap 5 detik + jam lokal 1 detik. Jangan menambah
  websocket/SocketIO tanpa diskusi (v1 punya SocketIO; v2 sengaja polling).
- Konten wajib sinkron dengan GUI: status, bel berikutnya, profil aktif,
  jadwal profil aktif, riwayat 10 terakhir, volume + autostart (POST settings).
- **Editor web penuh** (pengganti GUI desktop dari browser/HP): profil
  bisa dibuat/diubah namanya/diaktifkan/dihapus (hapus dua langkah),
  jadwal bisa ditambah/diubah (nama, jam, menit, hari, path suara,
  aktif), diuji, dan dihapus (dua langkah); centang Aktif per baris
  langsung PUT. Endpoint: `PUT /api/schedules/{id}`,
  `PUT /api/profiles/{id}` (+ CRUD yang sudah ada). Tema web mengikuti
  tema aplikasi (`/api/settings` → variabel CSS per palet). Perubahan
  dari web terlihat di GUI anak tanpa reload manual (GUI mempoll
  sidik jari isi DB di `poll_tray`).
- Cek tampilan HP (viewport meta sudah ada) — guru membuka dari ponsel.

## Menambah tab GUI baru

1. Tambah varian di `enum Tab` + labelnya, daftarkan di `Tab::ALL` (menu atas di `menu_bar` mengiterasinya).
2. Tambah cabang di `match self.tab` pada `update` → fungsi `ui_tab_ui(&mut self, ui)`.
3. Isi memakai grup/`ScrollArea` seperti tab lain; state data selalu dari
   `self.state.*`, tampilkan error via `self.say(msg, is_error)`.
4. Bila tab menampilkan data yang berubah dari web/thread lain, muat ulang
   di awal fungsi tab itu (pola `ui_riwayat` memanggil `reload_history` dari tombol/pembuka).
