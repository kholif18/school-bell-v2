# Build paket Windows (status: belum siap)

Updater di aplikasi sudah mengenali aset `.exe` dan `.msi` bila
rilis GitHub menyediakannya. Namun **artefak Windows belum dapat
dibangun dari mesin Linux ini** dan tidak boleh diklaim siap
sampai porting berikut selesai dan terverifikasi di Windows:

1. Tray `ksni` khusus Linux (StatusNotifier/D-Bus) harus dipisah
   dengan `cfg(target_os = "linux")` dan diberi stub tray Windows.
2. Autostart `.desktop` XDG perlu padanan Windows (folder Startup
   atau registry Run) di belakang `AppState` yang sama.
3. Cross-compile target `x86_64-pc-windows-gnu` atau build native
   di Windows harus tersedia, termasuk compiler C untuk
   `rusqlite`/audio.
4. `.exe` portable dan `.msi` installer harus dibuat dari binary
   Windows yang benar-benar tereksekusi, lalu diuji tray,
   autostart, audio, dan update dari Release.

Sampai semua itu selesai, script ini sengaja berhenti dengan
penjelasan—bukan menghasilkan file `.exe`/`.msi` yang tidak valid.
