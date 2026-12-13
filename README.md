# Fynx Launcher

Multi-instance Roblox account manager untuk Windows 10/11 dengan UI Liquid Glass.
Satu binary native (Tauri 2 + Rust) — tanpa helper .exe terpisah dan tanpa mengunduh browser.

> Tidak berafiliasi dengan, didukung, atau disponsori oleh Roblox Corporation.

![Halaman Accounts — kartu akun dengan thumbnail live, status, dan metrik](docs/screenshots/accounts.png)

<details open>
<summary><b>Screenshot lainnya</b></summary>

| | |
|---|---|
| **Command palette** (`Ctrl+K`) — cari akun, game, halaman, setting | **Games** — chart Top Playing / Rated / Earning, favorit |
| ![Command palette](docs/screenshots/palette.png) | ![Games](docs/screenshots/games.png) |
| **Groups** — launch banyak akun ke server sama / acak / terdekat | **Mixer** — volume, FPS cap, dan kualitas grafik per instance |
| ![Groups](docs/screenshots/groups.png) | ![Mixer](docs/screenshots/mixer.png) |
| **Performance** — grafik live & Resource Governor | **Automation** — Anti-AFK, layout jendela, tracking, jadwal |
| ![Performance](docs/screenshots/performance.png) | ![Automation](docs/screenshots/automation.png) |
| **Logs** — live, filter, `Ctrl+F`, ekspor | **Settings** — tray, autostart, notifikasi, 12 tema |
| ![Logs](docs/screenshots/logs.png) | ![Settings](docs/screenshots/settings.png) |

</details>

> Screenshot memakai **data contoh** (nama akun & game karangan) dari mode demo:
> jalankan `pnpm dev` lalu buka `http://localhost:1420/?demo&page=accounts`.

## Fitur

- **Akun** — login lewat jendela Roblox resmi atau tempel cookie; cookie dienkripsi DPAPI
  (opsional passphrase AES-256-GCM + Argon2id) dan tidak pernah dikirim ke UI, log, atau file teks.
  Import dari Vanta Manager / MultiRoblox (`%APPDATA%\multiroblox\accounts.json`, hanya dibaca).
- **Multi Roblox** — banyak client bersamaan, antrean launch + cancel, status live, Stop / Stop semua,
  auto-relaunch dengan batas frekuensi.
- **Profil per akun** — FPS cap, grafik, FFlag allowlist, graphics API, mode jendela termasuk
  **Headless** (jendela disembunyikan, hemat GPU), Mixer volume per instance.
- **Resource Governor** — CPU cap, RAM limit, prioritas, affinity, EcoQoS, preset
  (Performance / Balanced / Eco / Farm), batas bandwidth (QoS Windows, butuh admin).
- **Groups & Games** — group dengan join mode (server sama / acak / terdekat / private sendiri),
  chart & pencarian game, daftar server publik, private server (beli dengan konfirmasi harga).
- **Automation** — auto layout grid + kembalikan posisi, thumbnail live, judul jendela = alias,
  Anti-AFK, tracking screenshot ke Discord webhook (dengan crop), penjadwal start/stop.
- **Lainnya** — command palette `Ctrl+K`, Logs live (`Ctrl+F`, filter, ekspor), statistik pemakaian,
  tray, notifikasi Windows, autostart, tema gelap/terang + 12 preset warna, bahasa Indonesia/English.

## Instalasi

[![Unduh versi terbaru](https://img.shields.io/github/v/release/JasoonLinch/Fynx-Launcher?label=Unduh&style=for-the-badge)](https://github.com/JasoonLinch/Fynx-Launcher/releases/latest)

Unduh salah satu dari [halaman rilis](https://github.com/JasoonLinch/Fynx-Launcher/releases/latest):

- `FynxLauncher_x.y.z_x64-setup.exe` — **disarankan**, installer (NSIS). Memasang WebView2 otomatis bila belum ada.
- `FynxLauncher_x.y.z_x64_portable.exe` — portable, cukup dijalankan. Butuh **WebView2 Runtime**
  (sudah bawaan Windows 11 dan Windows 10 yang ter-update).

Aplikasi belum di-code-sign, jadi Windows SmartScreen bisa memperingatkan —
klik **More info → Run anyway**. Cocokkan file dengan `SHA256SUMS.txt` bila ragu.

Data aplikasi (database, log) ada di `%APPDATA%\FynxLauncher\`.

## Build dari source

Prasyarat:
- Node.js 20+ dan pnpm
- Rust stable (toolchain MSVC) + Visual Studio 2022 Build Tools (workload "Desktop development with C++")
- WebView2 Runtime

```powershell
pnpm install
pnpm tauri dev      # mode pengembangan
pnpm tauri build    # rilis
```

Hasil build:
- `src-tauri\target\release\fynx-launcher.exe` — exe portable
- `src-tauri\target\release\bundle\nsis\*.exe` — installer

Pemeriksaan:

```powershell
pnpm typecheck; pnpm lint
cd src-tauri; cargo clippy --all-targets -- -D warnings; cargo test
```

## Shortcut

| Tombol | Aksi |
|---|---|
| `Ctrl+K` | Command palette (akun, game, halaman, setting, aksi) |
| `Ctrl+1` … `Ctrl+8` | Pindah halaman |
| `Ctrl+F` | Cari di halaman Logs |
| `Ctrl+A` | Pilih semua akun (halaman Accounts) |

## FAQ

**Kenapa GPU tidak bisa dibatasi langsung?**
Windows tidak menyediakan batas GPU per proses. Fynx menurunkan beban GPU lewat FPS cap, CPU cap,
dan mode Headless (paling efektif: jendela yang tidak terlihat hampir tidak merender).

**Kenapa antivirus / SmartScreen memberi peringatan?**
Aplikasi tidak di-code-sign, dan fitur seperti memegang mutex singleton Roblox, membaca proses lain,
atau mengirim input (Anti-AFK) mirip perilaku yang diawasi antivirus. Build dari source bila ragu.

**Apakah ini melanggar aturan Roblox?**
Multi-instance, Anti-AFK, dan headless tidak didukung resmi oleh Roblox dan bisa berhenti bekerja
setelah update Roblox. Gunakan dengan akun alt, dengan risiko sendiri, dan **jangan** dipakai bersama
exploit / script injector. Fynx tidak memodifikasi client Roblox.

**Kenapa client tambahan tertutup saat Fynx keluar?**
Multi Roblox bekerja dengan memegang objek singleton Roblox selama Fynx berjalan. Saat Fynx keluar,
objek itu dilepas. Karena itu tombol X default-nya menyembunyikan Fynx ke tray, dan keluar saat masih
ada client meminta konfirmasi.

**Di mana log?**
Halaman Logs, atau file harian `%APPDATA%\FynxLauncher\logs\fynx-YYYY-MM-DD.log` (7 hari terakhir).
Cookie, auth ticket, URI launch, accessCode, dan URL webhook tidak pernah ditulis ke log.

## Struktur

- `src/` — frontend React 19 + TypeScript (halaman di `src/pages`, komponen kaca di `src/components/glass`)
- `src-tauri/src/roblox/` — semua logika khusus Roblox (API, URI launch, cookie) — tempat pertama
  yang diperbaiki bila update Roblox merusak sesuatu
- `src-tauri/src/launch/` — pipeline launch, registry instance, Governor, metrik
- `src-tauri/src/automation/` — layout, Anti-AFK, thumbnail, tracking, scheduler
- `src-tauri/src/shell/` — tray, notifikasi, autostart, log aplikasi
- `src-tauri/src/win/` — pembungkus Win32 aman (RAII untuk semua HANDLE)

Nama aplikasi diatur di satu tempat: `src/config/app.ts` + `src-tauri/tauri.conf.json`.

## Credits

Beberapa ide fitur terinspirasi dari Vanta Manager oleh PookiePepelsss. Tidak ada kode dari
Vanta Manager yang disalin; seluruh implementasi ditulis sendiri. Font Inter dan JetBrains Mono
(SIL Open Font License 1.1) — lihat `NOTICE` dan folder `licenses/`.
