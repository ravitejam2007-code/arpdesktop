# Stage 6 — Production Performance Report

**Date:** 2026-12-30  
**Tested Binary:** Installed release `arpcode-desktop.exe` (`11,091,968` bytes / `10.58 MB`, SHA-256 `E171BE6DF5A5B08CBB8EFDDB89B99C53B17B24255D92AEAEB4A4239726E34CB3`)  
**Installer:** `ARPCODE_0.1.0_x64-setup.exe` (`3,688,741` bytes / `3.52 MiB`, SHA-256 `1C0C156A40713272562A1C987EFDAEF3143D337AF6E2DEA1DBB6FB4E8AAA913D`)

## 1. Release-Mode Measurements (`verify_stage6_release.mjs`)

| Metric | Production Result | Notes |
|---|---|---|
| Cold startup (installed release exe -> interactive) | `2696 ms` | Includes first-run WebView2 runtime init & SQLite setup |
| Warm startup (relaunch after upgrade) | `2876 ms` | Includes `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` CDP attach |
| Idle host process memory (`WorkingSet64`) | `37.7 MB` | Stripped release Rust host |
| WebView2 processes total working set | `665.0 MB` | Host system `msedgewebview2` processes |
| Workspace open (`project_open`) | `204 ms` | Canonicalization + Git status |
| File search (`context_search`) | `4 ms` | Indexed relative-path search |
| Release executable size | `10.58 MB` | Down from `27.05 MB` debug binary (`-60.9%`) |
| NSIS setup installer size | `3.52 MiB` | Compressed per-user NSIS bundle |

*Note: Streaming/cancellation/SQLite session list benchmarks were measured in Stage 5 (`6 ms` SQLite `session_list`, `62 ms` content search); live cloud generation latency depends on external provider APIs.*
