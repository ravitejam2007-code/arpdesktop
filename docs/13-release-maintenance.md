# 13 — Build, Release and Maintenance

## 1. Build environments

- **Development:** fast rebuild, devtools where needed, fake providers, verbose but redacted diagnostics.
- **Test:** production-like config, fake provider, temporary data dir and fixtures.
- **Release:** production capabilities/CSP, no devtools, signed/packaged artifact where supported, no test keys or fixtures.

Never ship development capabilities, test keys or debug endpoints.

## 2. Versioning

Use semantic versioning for public releases: MAJOR incompatible data/contract change; MINOR backward-compatible feature; PATCH bug/security fix. Keep app version, DB schema version and IPC schema version distinct.

## 3. Packaging

- Build with selected Tauri target.
- Configure product name, bundle ID, icon, publisher and installer metadata.
- Verify app-data path and keychain integration.
- Sign binaries/installers when certificates/platform rules require it.
- Publish checksums.
- Test clean install and upgrade from previous supported version.
- Document whether uninstall preserves sessions.

## 4. Release checklist

### Product
- [ ] P0 requirements pass.
- [ ] Known issues and limitations documented.
- [ ] Screens, shortcuts and first-run reviewed.
- [ ] Provider/model availability guidance reviewed.

### Engineering
- [ ] Clean checkout builds.
- [ ] Format, lint, type-check and tests pass.
- [ ] DB migration/recovery verified.
- [ ] Release capabilities/CSP inspected.
- [ ] No prompt/key leakage in logs.

### Security/privacy
- [ ] Credential leakage scan passes.
- [ ] Workspace/process boundary tests pass.
- [ ] Plan mode mutation tests pass.
- [ ] Threat model updated for changed features.
- [ ] Privacy notice explains provider data transfer and local storage.

### Compatibility
- [ ] Install/launch on each claimed OS.
- [ ] Open project and complete smoke workflow.
- [ ] Resize/high DPI checked.
- [ ] Keychain/path handling checked.

### Communication
- [ ] Version/tag created.
- [ ] Changelog prepared.
- [ ] Installer/checksum published.
- [ ] Recovery/rollback note prepared.

## 5. Update strategy

Use signed update metadata and verified artifacts if automatic updates are added. Never execute unverified update packages. Keep updates user-visible and defer auto-update until signing, rollback and failure recovery are tested. Retain a manual release path.

## 6. Crash and diagnostics

Capture crash metadata only under documented privacy policy. Exclude prompts, repository contents and credentials by default. Diagnostic export is user-triggered and previewable. Use correlation IDs. Verify crash does not corrupt or permanently lock SQLite.

## 7. Maintenance cadence

- Review provider API/model catalogue changes before minor release.
- Review dependency updates regularly and prioritise security advisories.
- Commit lockfiles.
- Test DB migrations against previous-release DB copy.
- Retest path/process controls when tools expand.
- Remove unsupported/retired model IDs from default catalogue.
- Maintain deprecation path for provider/model/config changes.

## 8. Rollback and recovery

Do not delete old DB before migration is confirmed. Keep backup/restore procedures. Avoid automatic data downgrades. Preserve workspace files; app rollback must never revert repository changes.
