# Stage 5 — Performance Benchmark Report

**Date:** 2026-12-30  
**Environment:** Windows host (`x86_64-pc-windows-msvc`), debug desktop binary (`arpcode-desktop.exe`, `27.05 MB`) + Vite production frontend bundle (`dist/`).

## 1. Measured Runtime & IPC Latencies

Measured via live WebView2 CDP harness (`verify_stage5_e2e.mjs`) against a disposable 42-file Git workspace:

| Metric | Measured Result | Notes |
|---|---|---|
| Cold application startup (`spawn` -> composer interactive) | `568 ms` | Includes WebView2 init & SQLite migration check |
| Warm application startup (relaunch) | `550 ms` | Restores workspace & session metadata |
| Idle host process memory (`WorkingSet64`) | `37 MB` | `arpcode-desktop.exe` host process |
| Workspace open (`project_open`) | `185 ms` | Canonicalize + Git status inspection |
| File search (`context_search`, 42 files) | `11 ms` | Respects `.gitignore` + `SensitiveFilePolicy` |
| Content search (`workspace_search_content`, literal) | `62 ms` | Bounded regex/literal scan |
| SQLite session list (`session_list`) | `6 ms` | Indexed `sessions` query |
| Application shutdown (`kill` / cleanup) | `611 ms` | Clean handle & DB teardown |

## 2. Production Bundle & Binary Footprint

Measured from `npm run build` (`vite build`) and `arpcode-desktop.exe`:

| Asset | Size |
|---|---|
| `dist/index.html` | `0.56 kB` (`0.32 kB` gzip) |
| `dist/assets/index-*.css` | `54.74 kB` (`8.24 kB` gzip) |
| `dist/assets/index-*.js` (core app) | `344.24 kB` (`101.01 kB` gzip) |
| `dist/assets/markdown-vendor-*.js` | `350.71 kB` (`106.84 kB` gzip) |
| Lazy modal chunks (`CommandPalette`, `GitDiffDialog`, `SessionHistory`, `CompactionDialog`, `PatchHistoryDialog`, `CommandHistoryDialog`, `FoundationDiagnosticsModal`) | `1.39 kB`–`5.59 kB` each |
| `arpcode-desktop.exe` (debug unstripped w/ embedded `dist/`) | `27.05 MB` |

## 3. Assessment

All measured UI, search, and SQLite latencies are well within interactive desktop thresholds (`< 200 ms` IPC, `< 600 ms` startup). Release-mode stripped binary size and cold-start measurements on clean target hardware should be recorded during Stage 6 (`REL-005` / `REL-006`).
