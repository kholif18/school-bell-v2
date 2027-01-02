# Build paket Windows (status: belum siap)

Binary Windows **sudah dapat di-cross-compile dari Linux** memakai
llvm-mingw (Clang/LLD). Artefak portable `SchoolBell-<versi>-win64.zip`
dan `school-bell.exe` sudah terverifikasi jalan di Wine. Installer
`.msi` belum dapat dibangun dari Linux karena WiX Toolset secara
resmi Windows-only (validasi path WIX0389 gagal di host Linux);
source WiX yang sudah dikonversi ke skema v4 disimpan di
`packaging/SchoolBell.wxs` untuk dibangun di Windows.

1. Tray `ksni` khusus Linux (StatusNotifier/D-Bus) sudah dipisah
   dengan `cfg(target_os = "linux")`; build Windows memakai stub
   yang mengembalikan error agar fallback dialog keluar dipakai.
2. Autostart `.desktop` XDG perlu padanan Windows (folder Startup
   atau registry Run) di belakang `AppState` yang sama.
3. Cross-compile target `x86_64-pc-windows-gnu` atau build native
   di Windows harus tersedia, termasuk compiler C untuk
   `rusqlite`/audio.
4. `.exe` portable dan `.msi` installer harus dibuat dari binary
   Windows yang benar-benar tereksekusi, lalu diuji tray,
   autostart, audio, dan update dari Release.

Sampai `.msi` dibangun di Windows, rilis memakai `.exe` portable
terverifikasi; jangan mengunggah `.msi` kosong/tidak valid.
