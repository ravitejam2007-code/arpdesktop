# Stage 6 — Final Release Report

**Date:** 2026-12-30  
**Target:** ARPCODE Desktop `v0.1.0` (`com.arpcode.desktop`) — Internal Release Candidate

## 1. Summary

ARPCODE Desktop `v0.1.0` has been packaged into an optimized, symbol-stripped Windows release executable (`10.58 MB`) and per-user NSIS installer (`3.52 MiB`) with `FakeProvider`, dev diagnostics (`Ctrl+Shift+D`), and test round-trip IPC disabled in release builds.

## 2. Two-Tier Readiness Verdict

- **Internal Release Candidate:** **READY** — Production build, NSIS install/upgrade/uninstall/reinstall lifecycle, core desktop workflows, zero production dependency advisories, and documentation are complete.
- **Public Production Release:** **PENDING** — Blocked until:
  1. Live cloud provider verification (`PROV-005`, `PROV-007` / Gate E) with user-authorized API keys.
  2. Formal Narrator/NVDA screen-reader and hardware multi-DPI (`125%`–`200%`) verification (`REL-004`).
  3. Authenticode code-signing certificate configuration for `ARPCODE_0.1.0_x64-setup.exe`.

## 3. Release Artifacts

- **Executable:** `apps/desktop/src-tauri/target/release/arpcode-desktop.exe` (`11,091,968` bytes / `10.58 MB`, SHA-256 `E171BE6DF5A5B08CBB8EFDDB89B99C53B17B24255D92AEAEB4A4239726E34CB3`)
- **Installer:** `apps/desktop/src-tauri/target/release/bundle/nsis/ARPCODE_0.1.0_x64-setup.exe` (`3,688,741` bytes / `3.52 MiB`, SHA-256 `1C0C156A40713272562A1C987EFDAEF3143D337AF6E2DEA1DBB6FB4E8AAA913D`)
