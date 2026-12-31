# ARPCODE Desktop — Windows Installation Guide

## System Requirements

- **OS:** Windows 10 or Windows 11 (`x86_64`)
- **Runtime:** Microsoft Edge WebView2 Runtime (installed automatically via silent bootstrapper if missing)

## Installation (`ARPCODE_0.1.0_x64-setup.exe`)

1. Download `ARPCODE_0.1.0_x64-setup.exe` and verify its SHA-256 checksum:
   ```powershell
   Get-FileHash -Algorithm SHA256 .\ARPCODE_0.1.0_x64-setup.exe
   ```
   Expected (`v0.1.0` Internal Release Candidate): `1C0C156A40713272562A1C987EFDAEF3143D337AF6E2DEA1DBB6FB4E8AAA913D`
   *(Note: The internal RC installer is currently unsigned; Windows SmartScreen may prompt for confirmation.)*
2. Run `ARPCODE_0.1.0_x64-setup.exe`. It installs per-user (`currentUser`, no Administrator privileges required) and creates Start Menu and Uninstall entries.
3. For automated/silent installation:
   ```powershell
   .\ARPCODE_0.1.0_x64-setup.exe /S
   ```

## Data Locations & Uninstallation

- **Application Data (SQLite DB):** `%LOCALAPPDATA%\com.arpcode.desktop\arpcode.sqlite3`
- **API Keys:** Stored natively in Windows Credential Manager (`ARPCODE/provider:<id>`), never in SQLite or install folders.
- **Uninstall:** Use **Windows Settings -> Apps -> ARPCODE -> Uninstall** (or `uninstall.exe /S`). Uninstalling removes the application binary while preserving your local session history and Windows Credential Manager entries.
