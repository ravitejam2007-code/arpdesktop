# Stage 6 — Release Security Report

**Date:** 2026-12-30  
**Scope:** Release build (`arpcode-desktop.exe`, `ARPCODE_0.1.0_x64-setup.exe`), production hardening, dependency audit, and residual risks.

## 1. Production Build Hardening Verified (`verify_stage6_release.mjs`)

- **`FakeProvider` Excluded in Release:** `#[cfg(not(debug_assertions))]` omits `FakeProvider` from `ProviderManager` adapters, `seed_provider_configs_and_curated_cache`, `list_providers`, and `get_settings` fallback (`Anthropic` default). Verified via `provider_list` IPC in the installed release binary.
- **Test-Only IPC Denied:** `foundation_trigger_roundtrip_event` returns `PermissionDenied` under `#[cfg(not(debug_assertions))]`. Verified in the installed release binary.
- **Dev Diagnostics Disabled:** `Ctrl+Shift+D` (`FoundationDiagnosticsModal`) is gated behind `import.meta.env.DEV`. Verified non-responsive in the installed release binary.
- **Release Optimization & Stripping (`Cargo.toml`):** `lto = "thin"`, `codegen-units = 1`, `strip = "symbols"`, `opt-level = 3`, `panic = "abort"`.
- **CSP & Capabilities:** Restrictive CSP and least-privilege `capabilities/default.json` preserved (`withGlobalTauri: false`).

## 2. Dependency & Supply-Chain Audit

- **`cargo audit`:** `0` vulnerabilities across `470` crates (`1711` advisories).
- **`npm audit --omit=dev`:** `0` production vulnerabilities.
- **`npm audit` (devDependencies):** `5` dev-only advisories (`@vitest/mocker`, `parse5`, `tinypool` via `vitest`/`jsdom`), tracked under `R-022`; not bundled in `dist/` or `arpcode-desktop.exe`.

## 3. Residual Risks & Disclosures

- **Unsigned Binaries:** `arpcode-desktop.exe` and `ARPCODE_0.1.0_x64-setup.exe` are **not digitally signed**; Windows SmartScreen warnings will appear until signed with a valid Authenticode certificate.
- **OS Sandboxing Boundary:** `CommandValidator`, `ProcessEnvironmentPolicy`, and Windows `JobObjectGuard` do not create an OS filesystem or network sandbox; approved build/test tools run under user OS privileges (disclosed pre-approval).
- **TOCTOU & Job Assignment Windows:** Kernel-level external directory swaps during I/O and the microsecond window between `CreateProcessW` and `AssignProcessToJobObject` remain documented residual limitations.
