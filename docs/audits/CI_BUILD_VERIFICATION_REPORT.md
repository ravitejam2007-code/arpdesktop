# Stage 5 — CI & Build Reproducibility Report

**Date:** 2026-12-30  
**Workflow Inspected:** `.github/workflows/ci.yml` (`ARPCODE Desktop CI` on `windows-latest`)

## 1. Clean-Checkout CI Verification

Cloned local `main` (`b70e8e4`) into a fresh temporary directory (`%TEMP%\arpcode-clean-ci`) and executed the exact CI frontend pipeline:

| Step | Command | Result |
|---|---|---|
| Clean install | `npm ci` (`370` packages from `package-lock.json`) | **Pass** (exit `0`) |
| Formatting | `npm run format:check` | **Pass** (exit `0`) |
| Lint | `npm run lint` | **Pass** (exit `0`) |
| Typecheck | `npm run typecheck` | **Pass** (exit `0`) |
| Tests | `npm test` (`11` files, `35` tests) | **Pass** (exit `0`) |
| Production bundle | `npm run build` | **Pass** (exit `0`) |

## 2. Rust & Tauri Verification

Verified in `apps/desktop/src-tauri` using MSVC x64 (`vcvars64.bat`) and `Cargo.lock`:
- `cargo fmt --all -- --check`: **Pass**
- `cargo clippy --offline --all-targets -- -D warnings`: **Pass**
- `cargo test --offline`: **Pass** (`52` passed, `0` failed, `3` host-ignored)
- `cargo test --offline -- --ignored`: **Pass** (`3` passed, `0` failed)
- `npx tauri build --debug --no-bundle -- --offline`: **Pass** (`arpcode-desktop.exe`, `27.05 MB`)

## 3. Conclusion

CI workflow steps in `.github/workflows/ci.yml` are reproducible from a clean checkout without skipping or weakening any check (`continue-on-error` is not used).
