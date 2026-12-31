# Stage 6 — Windows Installer Verification Report (`REL-006`)

**Date:** 2026-12-30  
**Installer Artifact:** `apps/desktop/src-tauri/target/release/bundle/nsis/ARPCODE_0.1.0_x64-setup.exe`  
**Size:** `3,688,741` bytes (`3.52 MiB`)  
**SHA-256:** `1C0C156A40713272562A1C987EFDAEF3143D337AF6E2DEA1DBB6FB4E8AAA913D`  
**Signing Status:** **Unsigned** (no code-signing certificate supplied).

## 1. Installer Configuration (`tauri.conf.json`)

- **Product Name / Identifier / Version:** `ARPCODE` / `com.arpcode.desktop` / `0.1.0`
- **Installer Mode:** NSIS per-user (`installMode: "currentUser"`, `displayLanguageSelector: false`) — least-privilege installation without requiring Administrator elevation.
- **WebView2 Handling:** `downloadBootstrapper` (`silent: true`).
- **Data Separation:** Executable and uninstaller reside in the installation folder; SQLite persistence (`arpcode.sqlite3`) resides in `%LOCALAPPDATA%\com.arpcode.desktop`.

## 2. Installation Lifecycle Test Results (`verify_stage6_release.mjs`)

| Step | Lifecycle Scenario | Result |
|---|---|---|
| 1 | Clean silent NSIS install (`/S /D=<isolated>`) | **Pass** (`arpcode-desktop.exe` & `uninstall.exe` created) |
| 2 | Production executable launch & workspace open | **Pass** ([STAGE_6_PRODUCTION_HOME.png](STAGE_6_PRODUCTION_HOME.png)) |
| 3 | Release provider UI (`FakeProvider` excluded) | **Pass** ([STAGE_6_PRODUCTION_SETTINGS.png](STAGE_6_PRODUCTION_SETTINGS.png)) |
| 4 | Upgrade install over existing installation | **Pass** (re-installed cleanly; active project DB state retained) |
| 5 | Silent uninstall (`uninstall.exe /S`) | **Pass** (`arpcode-desktop.exe` removed; `%LOCALAPPDATA%` user data preserved) |
| 6 | Reinstall & final cleanup uninstall | **Pass** |

## 3. Pending Hardware / OS Interactive Checks

- Interactive GUI Start Menu / Desktop shortcut launch on a fresh non-dev Windows 10/11 VM and failed/mid-install recovery remain for final QA sign-off prior to public distribution.
