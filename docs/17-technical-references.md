# 17 — Technical References and Verification Notes

**Reference check:** 25 December 2026. These resources support the proposed baseline; they do not replace repository compatibility checks or exact version pinning.

## Desktop architecture and security

- [Tauri architecture](https://v2.tauri.app/concept/architecture/) — Rust application code and system WebView, with a message-passing bridge.
- [Calling Rust from the frontend](https://v2.tauri.app/develop/calling-rust/) — typed command requests/responses and async commands.
- [Tauri security overview](https://v2.tauri.app/security/) — IPC as a trust boundary.
- [Tauri capabilities](https://v2.tauri.app/security/capabilities/) — permission assignment to windows/WebViews.
- [Tauri permissions](https://v2.tauri.app/security/permissions/) — command permissions and scopes.

## Frontend

- [React](https://react.dev/) — component-based UI.
- [React Hooks reference](https://react.dev/reference/react/hooks) — UI state/event primitives.
- [Vite guide](https://vite.dev/guide/) — frontend tooling/build.
- [Vite TypeScript features](https://vite.dev/guide/features.html) — Vite transpiles TypeScript; add separate `tsc --noEmit` type-check to CI.

## Design principles

- [Samsung One UI overview](https://developer.samsung.com/one-ui/index.html) — focus, natural interaction, visibility and responsive design.
- [Samsung One UI basic layout](https://developer.samsung.com/one-ui/layout/basic.html) — viewing area, interaction area and action grouping.
- [Samsung One UI accessibility and typography](https://developer.samsung.com/one-ui/accessibility/layout-and-typo.html) — scalable text and accessible layout considerations.

The supplied ARPCODE screenshots remain the concrete design reference. Samsung resources are used only for general design principles.

## Data storage

- [SQLite file format and WAL notes](https://www.sqlite.org/fileformat.html) — WAL is a distinct journaling mode with sidecar file/backup implications.

## Versioning note

Before implementation, pin exact Rust, Tauri, React, Vite, TypeScript and crate/package versions. Commit lockfiles. Verify compatibility against current toolchain. Never hard-code a model ID based only on a screenshot.
