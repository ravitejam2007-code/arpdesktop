# ADR-001 — Desktop Shell, Stack, Target OS and Greenfield Scope

- **Status:** Accepted
- **Date:** 2026-12-29
- **Decision owner:** ARPCODE Project Owner

## Context
ARPCODE needs a local-first desktop application that provides a calm, responsive coding workspace inspired by the three ARPCODE reference surfaces (Home, Conversation, Command Palette) while strictly isolating presentation from privileged local operations (filesystem, Git, process execution, OS credential store, and provider HTTPS calls).

The Phase 0 audit confirmed that `C:\Users\ravit\Desktop\ARPCODE` contains no legacy Rust or TUI source code, and the project owner explicitly confirmed greenfield standalone desktop development targeting Windows 10/11 first (with macOS and Linux as future platforms).

## Decision
Build ARPCODE as a standalone greenfield desktop application using:
- **Desktop shell:** Tauri 2
- **Frontend:** React + TypeScript (strict mode) + Vite + centralized CSS design tokens (`npm` package management)
- **Local backend:** Rust (`Cargo` dependency management)
- **Initial operating system:** Windows 10/11 (`x86_64-pc-windows-msvc` + Edge WebView2), with OS-specific boundaries isolated for future macOS and Linux support
- **Legacy TUI/CLI policy:** Do not import, merge, or maintain any legacy ARPCODE TUI or CLI implementation; any legacy inspection remains read-only unless separately authorized

## Alternatives considered
- **Electron + Node/TypeScript backend** — avoids Rust/WebView2 platform compilation, but lacks native Rust memory/type boundaries for workspace/patch/process tooling and carries a larger bundled runtime footprint.
- **Pure Rust GUI (Iced/Slint/egui)** — single-language stack, but slower iteration on rich Markdown, syntax highlighting, accessible focus traps, and CSS token design parity.
- **Dual Desktop + TUI maintenance** — adds multi-surface maintenance overhead without an existing Rust TUI codebase in this repository.

## Consequences

### Positive
- Clean trust boundary between WebView presentation and Rust system privileges.
- Verified Windows host prerequisites already installed (`rustc 1.100.0`, `cargo 1.100.0`, `node v24.24.0`, `npm 11.21.3`, Edge WebView2 `159.0.4402.78`, VS 2022 MSVC `14.44.35207`, Windows SDK `10.0.26100.0`).
- Greenfield architecture avoids legacy adapter debt while following the blueprint in `docs/04-system-architecture.md`.

### Trade-offs
- Requires native MSVC C++ linker (`cl.exe`/`link.exe`) and Windows SDK on build machines; sandboxed shells where COM/`vswhere` lookup fails require standard/Developer environment initialization (`vcvars64.bat`).
- System WebView2 behavior and shortcut interception must be explicitly verified on Windows.

### Security and privacy
- Tauri 2 capabilities and Content Security Policy (CSP) enforce least-privilege access for the desktop window; no raw filesystem, shell, or keychain access is exposed to the WebView.

### Migration and compatibility
- Lockfiles (`package-lock.json`, `Cargo.lock`) will be committed only after explicit user authorization once Stage 3 scaffolding begins.
- Future macOS and Linux support requires dedicated platform testing (keychain, symlinks, process-group termination, packaging) before claiming compatibility.

## Verification
- Phase 0 audit verified toolchain readiness on Windows 10/11.
- Stage 3 Gate C verification: clean Tauri 2 + React/Vite build, launch, restrictive capability/CSP check, and typed IPC round-trip.

## Revisit conditions
- Verified technical blocker in Tauri 2 or Windows WebView2 that prevents meeting accessibility, keyboard shortcut, or streaming responsiveness requirements.
