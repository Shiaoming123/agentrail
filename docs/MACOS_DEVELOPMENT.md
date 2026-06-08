# macOS Development

AgenTrail is a Tauri desktop app, not a pure web app. The Web UI is loaded by the Tauri shell, but macOS quality depends on the native Apple toolchain.

## Xcode Policy

Use the installed Xcode toolchain for Mac-first development. On this machine, the active developer directory is expected to be:

```bash
/Applications/Xcode.app/Contents/Developer
```

Verify before native work:

```bash
xcode-select -p
xcodebuild -version
npm run tauri -- info
```

## What Xcode Is For

Use Xcode and Apple tooling for:

- macOS app bundle validation.
- signing and notarization setup.
- entitlements and permission review.
- icon and asset catalog checks.
- real desktop behavior checks: window chrome, focus, Spaces, Stage Manager, multi-display behavior, tray/menu-bar behavior, shortcuts, and file opening.
- debugging native crashes or WebView integration issues.
- future Swift/Objective-C native extensions if Tauri plugins are not enough.

Do not move the main product implementation into an Xcode-only app unless there is a clear product or technical reason. The current MVP stack remains:

- Tauri v2 desktop shell.
- Rust local engine.
- React/TypeScript Web UI inside the Tauri window.
- SQLite local storage in a later branch.

## Verification Standard

For macOS-facing branches, localhost preview is not sufficient. A branch that changes desktop behavior must include at least one native-shell check:

```bash
npm run tauri:dev
```

or, when packaging behavior matters:

```bash
npm run tauri:build
```

Record whether the app was checked as a Tauri desktop window, a packaged `.app`, or only as a frontend preview. If only frontend preview was checked, say that desktop behavior remains unverified.

## Near-Term macOS Work

The `codex/tauri-system-shell` branch should own:

- fixed companion-card window behavior.
- borderless or low-chrome window experiment.
- draggable regions.
- tray/menu-bar restore entry.
- global shortcut show/hide.
- window position persistence.
- opener behavior for files, directories, and URLs.
- macOS-specific notes for signing, entitlements, and distribution.

Bootstrap status:

- The main Tauri window is fixed at 380x520 and uses a borderless companion-card shape.
- The app installs a tray/menu-bar entry with show, hide, toggle, and quit actions.
- The app registers `CommandOrControl+Shift+J` to show/hide the card.
- Tray/menu-bar privacy and ingestion pause actions now update Rust shell state instead of acting as placeholders.
- Closing the card hides it instead of exiting the process.
- Window position persistence is enabled for the main card window.
- Follow-ups are stored in local SQLite app config storage after first launch.
- The card can manually add follow-ups, toggle checklist items, and mark selected follow-ups done or archived.
- The card can import minimal `.json` file-drop payloads from the app config `ingest/inbox` directory.
- The card can pause and resume ingestion; import refuses new drops while paused.
- The card can open registered artifact files/directories and registered HTTP(S) URLs through Rust-validated Tauri opener commands.

Still pending:

- Verify menu-bar behavior manually in the packaged `.app`.
- Decide whether always-on-top should be default or user-configurable.
- Add signing, entitlements, and notarization notes after the first packaged build.
